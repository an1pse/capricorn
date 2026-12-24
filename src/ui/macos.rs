use crate::catalog::Application;
use crate::config::{Config, FontConfig};
use crate::launcher;
use crate::search;
use objc2::rc::Retained;
use objc2::runtime::{ProtocolObject, Sel};
use objc2::{
    define_class, msg_send, sel, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSBackingStoreType, NSBox, NSBoxType, NSColor, NSControl, NSControlTextEditingDelegate,
    NSFocusRingType, NSFont, NSFontManager, NSFontTraitMask, NSImage, NSImageView, NSLineBreakMode,
    NSPanel, NSResponder, NSScreen, NSTextField, NSTextFieldDelegate, NSTextView,
    NSTextViewDidChangeSelectionNotification, NSTitlePosition, NSView, NSWindowDelegate,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{
    ns_string, NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSPoint, NSRect,
    NSSize, NSString,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::path::Path;

// Used when the menu bar is hidden and so has no height to match.
const DEFAULT_STRIP_HEIGHT: f64 = 30.0;
const BORDER_HEIGHT: f64 = 1.0;
const QUERY_LEFT: f64 = 16.0;
const QUERY_AREA_WIDTH: f64 = 150.0;
const ITEM_PADDING: f64 = 14.0;
const APP_ICON_SIZE: f64 = 22.0;
const ICON_TEXT_GAP: f64 = 8.0;

define_class!(
    // SAFETY:
    // - NSPanel has no subclassing requirements.
    // - This subclass adds no instance variables.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    struct KeyablePanel;

    unsafe impl NSObjectProtocol for KeyablePanel {}

    impl KeyablePanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }
    }
);

struct MatchItem {
    icon: Retained<NSImageView>,
    name: Retained<NSTextField>,
}

struct LauncherIvars {
    panel: OnceCell<Retained<KeyablePanel>>,
    query_field: OnceCell<Retained<NSTextField>>,
    placeholder: OnceCell<Retained<NSTextField>>,
    match_row: OnceCell<Retained<NSView>>,
    highlight: OnceCell<Retained<NSBox>>,
    match_items: OnceCell<Vec<MatchItem>>,
    applications: Vec<Application>,
    icon_cache: RefCell<HashMap<std::path::PathBuf, Retained<NSImage>>>,
    matching_indices: RefCell<Vec<usize>>,
    selected_index: Cell<usize>,
    quitting: Cell<bool>,
    config: Config,
}

define_class!(
    // SAFETY:
    // - NSObject has no subclassing requirements.
    // - The delegate is retained for the full AppKit event-loop lifetime.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = LauncherIvars]
    struct LauncherDelegate;

    unsafe impl NSObjectProtocol for LauncherDelegate {}

    unsafe impl NSApplicationDelegate for LauncherDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn application_did_finish_launching(&self, _notification: &NSNotification) {
            self.create_panel();
        }

        #[unsafe(method(applicationDidResignActive:))]
        fn application_did_resign_active(&self, _notification: &NSNotification) {
            self.quit();
        }
    }

    unsafe impl NSWindowDelegate for LauncherDelegate {
        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _notification: &NSNotification) {
            self.quit();
        }
    }

    unsafe impl NSControlTextEditingDelegate for LauncherDelegate {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, _notification: &NSNotification) {
            self.update_suggestions();
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        unsafe fn control_text_view_do_command_by_selector(
            &self,
            _control: &NSControl,
            text_view: &NSTextView,
            command_selector: Sel,
        ) -> bool {
            if command_selector == sel!(moveDown:) || command_selector == sel!(moveUp:) {
                let direction = if command_selector == sel!(moveDown:) {
                    1
                } else {
                    -1
                };
                self.move_selection(direction);
                true
            } else if command_selector == sel!(moveRight:) || command_selector == sel!(moveLeft:) {
                let direction = if command_selector == sel!(moveRight:) {
                    1
                } else {
                    -1
                };
                let cursor = text_view.selectedRange();
                let cursor_at_end =
                    cursor.length == 0 && cursor.location == text_view.string().length();
                let selects = arrow_moves_selection(
                    direction,
                    cursor_at_end,
                    self.ivars().selected_index.get(),
                );
                if selects {
                    self.move_selection(direction);
                }
                selects
            } else if command_selector == sel!(insertNewline:) {
                self.launch_selected();
                true
            } else if command_selector == sel!(cancelOperation:) {
                self.quit();
                true
            } else {
                false
            }
        }
    }

    unsafe impl NSTextFieldDelegate for LauncherDelegate {}

    impl LauncherDelegate {
        // Composing an accent or a character moves the cursor without reporting a text change.
        #[unsafe(method(cursorDidMove:))]
        fn cursor_did_move(&self, _notification: &NSNotification) {
            if let (Some(field), Some(placeholder)) = (
                self.ivars().query_field.get(),
                self.ivars().placeholder.get(),
            ) {
                placeholder.setHidden(!field.stringValue().is_empty());
            }
        }
    }
);

impl LauncherDelegate {
    fn new(
        mtm: MainThreadMarker,
        config: Config,
        applications: Vec<Application>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(LauncherIvars {
            panel: OnceCell::new(),
            query_field: OnceCell::new(),
            placeholder: OnceCell::new(),
            match_row: OnceCell::new(),
            highlight: OnceCell::new(),
            match_items: OnceCell::new(),
            applications,
            icon_cache: RefCell::new(HashMap::new()),
            matching_indices: RefCell::new(Vec::new()),
            selected_index: Cell::new(0),
            quitting: Cell::new(false),
            config,
        });

        // SAFETY: NSObject's init method is called with the allocated delegate.
        unsafe { msg_send![super(this), init] }
    }

    fn create_panel(&self) {
        let mtm = self.mtm();
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        // The usable part of the screen leaves out the menu bar and the Dock.
        let Some(screen) = NSScreen::mainScreen(mtm) else {
            eprintln!("Could not find a screen for the launcher.");
            self.quit();
            return;
        };
        let usable = screen.visibleFrame();
        let width = usable.size.width;
        let full = screen.frame();
        let usable_top = usable.origin.y + usable.size.height;
        let height = strip_height(full.origin.y + full.size.height - usable_top);
        let frame = NSRect::new(
            NSPoint::new(usable.origin.x, usable_top - height),
            NSSize::new(width, height),
        );

        let theme = &self.ivars().config.theme;
        let font = configured_font(mtm, &self.ivars().config.font);
        // SAFETY: KeyablePanel inherits NSPanel's designated initializer and is
        // allocated on the AppKit main thread.
        let panel: Retained<KeyablePanel> = unsafe {
            msg_send![
                KeyablePanel::alloc(mtm),
                initWithContentRect: frame,
                styleMask: NSWindowStyleMask::Borderless,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        let panel_window = panel.as_super();

        // SAFETY: The panel is retained by this delegate until the app exits.
        unsafe { panel_window.setReleasedWhenClosed(false) };
        panel_window.setDelegate(Some(ProtocolObject::from_ref(self)));
        panel_window.setFloatingPanel(true);
        panel_window.setHasShadow(true);
        panel_window.setBackgroundColor(Some(&color(&theme.background)));
        panel_window.setTitle(ns_string!("Capricorn"));

        let query_field = NSTextField::textFieldWithString(ns_string!(""), mtm);
        query_field.setBezeled(false);
        query_field.setBordered(false);
        query_field.setDrawsBackground(false);
        query_field.setFocusRingType(NSFocusRingType::None);
        query_field.setTextColor(Some(&color(&theme.foreground)));
        query_field.setFont(Some(&font));
        query_field.setAccessibilityLabel(Some(ns_string!("Search applications")));
        if let Some(cell) = query_field.cell() {
            cell.setUsesSingleLineMode(true);
            cell.setScrollable(true);
        }
        query_field.sizeToFit();
        center_vertically(
            &query_field,
            height,
            QUERY_LEFT,
            QUERY_AREA_WIDTH - QUERY_LEFT,
        );

        // A field's own placeholder sits too high in fonts with tall lines.
        let placeholder = text_label(mtm, &font);
        placeholder.setStringValue(ns_string!("Search applications…"));
        placeholder.setTextColor(Some(&color(&theme.muted)));
        placeholder.sizeToFit();
        center_vertically(
            &placeholder,
            height,
            QUERY_LEFT,
            placeholder.frame().size.width,
        );

        let content_view = panel_window
            .contentView()
            .expect("panel should have a content view");
        let border = solid_box(mtm, &color(&theme.border));
        border.setFrame(rect(0.0, 0.0, width, BORDER_HEIGHT));
        let match_row = NSView::initWithFrame(
            NSView::alloc(mtm),
            rect(
                QUERY_AREA_WIDTH,
                0.0,
                (width - QUERY_AREA_WIDTH).max(0.0),
                height,
            ),
        );
        match_row.setClipsToBounds(true);
        let highlight = solid_box(mtm, &color(&theme.selection_background));
        highlight.setHidden(true);
        match_row.addSubview(&highlight);
        content_view.addSubview(&border);
        content_view.addSubview(&match_row);
        content_view.addSubview(&placeholder);
        content_view.addSubview(&query_field);

        let item_count = self
            .ivars()
            .config
            .search
            .max_results
            .min(self.ivars().applications.len())
            .max(1);
        let mut items = Vec::with_capacity(item_count);
        for _ in 0..item_count {
            let icon = NSImageView::initWithFrame(NSImageView::alloc(mtm), NSRect::ZERO);
            let name = text_label(mtm, &font);
            icon.setHidden(true);
            name.setHidden(true);
            match_row.addSubview(&icon);
            match_row.addSubview(&name);
            items.push(MatchItem { icon, name });
        }

        // SAFETY: AppKit stores this delegate weakly; run() retains it for the event loop.
        unsafe {
            query_field.setDelegate(Some(ProtocolObject::from_ref(self)));
        }

        self.ivars().query_field.set(query_field).ok();
        self.ivars().placeholder.set(placeholder).ok();
        self.ivars().match_row.set(match_row).ok();
        self.ivars().highlight.set(highlight).ok();
        self.ivars().match_items.set(items).ok();

        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        panel_window.makeKeyAndOrderFront(None);
        let first_responder = self
            .ivars()
            .query_field
            .get()
            .map(|field| &**field as &NSResponder);
        if !panel_window.makeFirstResponder(first_responder) {
            eprintln!("The search field did not become the panel's first responder.");
        }
        // SAFETY: The method takes a notification, and run() retains this delegate for the
        // event loop.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(cursorDidMove:),
                Some(NSTextViewDidChangeSelectionNotification),
                None,
            );
        }
        self.ivars().panel.set(panel).ok();
    }

    fn application_icon(&self, path: &Path) -> Retained<NSImage> {
        if let Some(icon) = self.ivars().icon_cache.borrow().get(path) {
            return icon.clone();
        }

        let full_path = path.to_string_lossy().into_owned();
        let icon = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(&full_path));
        self.ivars()
            .icon_cache
            .borrow_mut()
            .insert(path.to_path_buf(), icon.clone());
        icon
    }

    fn update_suggestions(&self) {
        let Some(query_field) = self.ivars().query_field.get() else {
            return;
        };
        let query = query_field.stringValue().to_string();
        let matches = search::rank(
            &query,
            &self.ivars().applications,
            self.ivars().config.search.max_results,
        );

        *self.ivars().matching_indices.borrow_mut() = matches;
        self.ivars().selected_index.set(0);
        self.render_matches(&query);
    }

    fn render_matches(&self, query: &str) {
        let (Some(match_row), Some(highlight), Some(items)) = (
            self.ivars().match_row.get(),
            self.ivars().highlight.get(),
            self.ivars().match_items.get(),
        ) else {
            return;
        };

        let theme = &self.ivars().config.theme;
        let matches = self.ivars().matching_indices.borrow();
        let selected_index = self.ivars().selected_index.get();
        let query_is_empty = query.trim().is_empty();
        let NSSize {
            width: available,
            height,
        } = match_row.frame().size;

        let mut widths = Vec::with_capacity(matches.len());
        for (index, item) in items.iter().enumerate() {
            let application = matches
                .get(index)
                .and_then(|index| self.ivars().applications.get(*index));
            let no_match_text = index == 0 && matches.is_empty() && !query_is_empty;
            item.icon.setHidden(application.is_none());
            item.name.setHidden(application.is_none() && !no_match_text);

            if let Some(application) = application {
                let image = self.application_icon(&application.path);
                item.icon.setImage(Some(&image));
                item.name
                    .setStringValue(&NSString::from_str(&application.name));
                item.name
                    .setTextColor(Some(&color(if index == selected_index {
                        &theme.selection_foreground
                    } else {
                        &theme.muted
                    })));
                item.name.sizeToFit();
                widths.push(item_width(item.name.frame().size.width, available));
            } else if no_match_text {
                item.name
                    .setStringValue(ns_string!("No matching applications"));
                item.name.setTextColor(Some(&color(&theme.muted)));
                item.name.sizeToFit();
                center_vertically(
                    &item.name,
                    height,
                    ITEM_PADDING,
                    item.name.frame().size.width,
                );
            }
        }

        highlight.setHidden(widths.is_empty());
        let selected_right = widths.iter().take(selected_index + 1).sum();
        let mut left = -row_offset(selected_right, available);
        for (index, (item, width)) in items.iter().zip(widths).enumerate() {
            if index == selected_index {
                highlight.setFrame(rect(left, 0.0, width, height));
            }
            item.icon.setFrame(rect(
                left + ITEM_PADDING,
                (height - APP_ICON_SIZE) / 2.0,
                APP_ICON_SIZE,
                APP_ICON_SIZE,
            ));
            center_vertically(
                &item.name,
                height,
                left + ITEM_PADDING + APP_ICON_SIZE + ICON_TEXT_GAP,
                width - item_width(0.0, f64::MAX),
            );
            left += width;
        }
    }

    fn move_selection(&self, direction: isize) {
        let length = self.ivars().matching_indices.borrow().len();
        if length == 0 {
            return;
        }

        let current = self.ivars().selected_index.get() as isize;
        let next = (current + direction).clamp(0, length as isize - 1) as usize;
        self.ivars().selected_index.set(next);

        let query = self
            .ivars()
            .query_field
            .get()
            .map(|field| field.stringValue().to_string())
            .unwrap_or_default();
        self.render_matches(&query);
    }

    fn launch_selected(&self) {
        let selected = self.ivars().selected_index.get();
        let application = {
            let matches = self.ivars().matching_indices.borrow();
            matches
                .get(selected)
                .and_then(|index| self.ivars().applications.get(*index))
                .cloned()
        };

        if let Some(application) = application {
            match launcher::launch_application(&application) {
                Ok(()) => self.quit(),
                Err(error) => {
                    eprintln!("Could not open {}: {error}", application.name);
                }
            }
        }
    }

    fn quit(&self) {
        if self.ivars().quitting.replace(true) {
            return;
        }
        NSApplication::sharedApplication(self.mtm()).terminate(None);
    }
}

pub fn run(config: Config, applications: Vec<Application>) -> Result<(), String> {
    let mtm = MainThreadMarker::new().expect("AppKit must start on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let delegate = LauncherDelegate::new(mtm, config, applications);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
    Ok(())
}

/// Left and Right edit the typed text unless the cursor is at its end. Left on the first
/// match goes back into the text.
fn arrow_moves_selection(direction: isize, cursor_at_end: bool, selected_index: usize) -> bool {
    cursor_at_end && (direction > 0 || selected_index > 0)
}

/// As tall as the menu bar, unless the menu bar is hidden.
fn strip_height(menu_bar_height: f64) -> f64 {
    if menu_bar_height < APP_ICON_SIZE {
        DEFAULT_STRIP_HEIGHT
    } else {
        menu_bar_height
    }
}

/// The width of one match, limited to the row so that a long name is shortened.
fn item_width(name_width: f64, available: f64) -> f64 {
    (ITEM_PADDING * 2.0 + APP_ICON_SIZE + ICON_TEXT_GAP + name_width).min(available)
}

/// How far the matches move left so that the selected one is fully visible.
fn row_offset(selected_right: f64, available: f64) -> f64 {
    (selected_right - available).max(0.0)
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

fn solid_box(mtm: MainThreadMarker, fill: &NSColor) -> Retained<NSBox> {
    let view = NSBox::initWithFrame(NSBox::alloc(mtm), NSRect::ZERO);
    view.setBoxType(NSBoxType::Custom);
    view.setTitlePosition(NSTitlePosition::NoTitle);
    view.setBorderWidth(0.0);
    view.setFillColor(fill);
    view
}

fn text_label(mtm: MainThreadMarker, font: &NSFont) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(ns_string!(""), mtm);
    label.setFont(Some(font));
    label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    label
}

fn center_vertically(view: &NSView, strip_height: f64, x: f64, width: f64) {
    let height = view.frame().size.height;
    view.setFrame(rect(x, (strip_height - height) / 2.0, width, height));
}

fn configured_font(mtm: MainThreadMarker, config: &FontConfig) -> Retained<NSFont> {
    // Apple recommends the system-font API for SF Pro so the native system face
    // is selected without depending on a private font name.
    let size = if config.size.is_finite() {
        config.size.clamp(10.0, 24.0)
    } else {
        15.0
    };
    let base_font = if config.family.trim().eq_ignore_ascii_case("SF Pro")
        || config.family.trim().eq_ignore_ascii_case("system")
    {
        NSFont::systemFontOfSize(size)
    } else {
        NSFont::fontWithName_size(&NSString::from_str(config.family.trim()), size)
            .unwrap_or_else(|| NSFont::systemFontOfSize(size))
    };

    let manager = NSFontManager::sharedFontManager(mtm);
    if config.bold {
        manager.convertFont_toHaveTrait(&base_font, NSFontTraitMask::BoldFontMask)
    } else {
        manager.convertFont_toNotHaveTrait(&base_font, NSFontTraitMask::BoldFontMask)
    }
}

fn color(hex: &str) -> Retained<NSColor> {
    let digits = hex.trim_start_matches('#');
    let parsed = u32::from_str_radix(digits, 16).unwrap_or(0x282828);
    let red = ((parsed >> 16) & 0xff) as f64 / 255.0;
    let green = ((parsed >> 8) & 0xff) as f64 / 255.0;
    let blue = (parsed & 0xff) as f64 / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_the_selection_when_the_cursor_is_at_the_end() {
        assert!(arrow_moves_selection(1, true, 0));
        assert!(arrow_moves_selection(-1, true, 1));
    }

    #[test]
    fn left_on_the_first_match_moves_the_text_cursor() {
        assert!(!arrow_moves_selection(-1, true, 0));
    }

    #[test]
    fn arrows_move_the_text_cursor_inside_the_text() {
        assert!(!arrow_moves_selection(1, false, 2));
        assert!(!arrow_moves_selection(-1, false, 2));
    }

    #[test]
    fn strip_matches_the_menu_bar_height() {
        assert_eq!(strip_height(37.0), 37.0);
    }

    #[test]
    fn strip_keeps_a_usable_height_when_the_menu_bar_is_hidden() {
        assert_eq!(strip_height(0.0), DEFAULT_STRIP_HEIGHT);
    }

    #[test]
    fn item_is_as_wide_as_its_contents() {
        assert_eq!(item_width(50.0, 600.0), 108.0);
    }

    #[test]
    fn long_names_are_limited_to_the_row() {
        assert_eq!(item_width(900.0, 600.0), 600.0);
    }

    #[test]
    fn row_stays_put_while_selection_fits() {
        assert_eq!(row_offset(600.0, 600.0), 0.0);
    }

    #[test]
    fn row_moves_just_enough_to_show_selection() {
        assert_eq!(row_offset(640.0, 600.0), 40.0);
    }
}
