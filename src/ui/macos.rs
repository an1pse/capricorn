use crate::catalog::Application;
use crate::config::{Config, FontConfig};
use crate::launcher;
use crate::search;
use objc2::rc::Retained;
use objc2::runtime::{ProtocolObject, Sel};
use objc2::{
    define_class, msg_send, sel, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::NSWindowDelegate;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType,
    NSBezierPath, NSColor, NSControl, NSControlTextEditingDelegate, NSFont, NSFontManager,
    NSFontTraitMask, NSImage, NSImageView, NSPanel, NSResponder, NSTextField, NSTextFieldDelegate,
    NSTextView, NSView, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{
    ns_string, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::path::Path;

const HORIZONTAL_INSET: f64 = 28.0;
const TOP_INSET: f64 = 14.0;
const SEARCH_HEIGHT: f64 = 42.0;
const SEARCH_TEXT_HEIGHT: f64 = 24.0;
const IDLE_PANEL_HEIGHT: f64 = TOP_INSET * 2.0 + SEARCH_HEIGHT;
const RESULTS_GAP: f64 = 12.0;
const ROW_HEIGHT: f64 = 32.0;
const ROW_CONTENT_HEIGHT: f64 = 30.0;
const SUGGESTION_TEXT_HEIGHT: f64 = 24.0;
const SUGGESTION_TEXT_LEFT_PADDING: f64 = 12.0;
const PANEL_CORNER_RADIUS: f64 = 12.0;
const APP_ICON_SIZE: f64 = 22.0;
const APP_ICON_LEFT_PADDING: f64 = 10.0;
const APP_ICON_TEXT_GAP: f64 = 10.0;
const SEARCH_ICON_SIZE: f64 = 16.0;
const SEARCH_ICON_LEFT_PADDING: f64 = 12.0;
const SEARCH_ICON_TEXT_GAP: f64 = 9.0;
const ROW_CORNER_RADIUS: f64 = 5.0;
const SEARCH_CORNER_RADIUS: f64 = 9.0;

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

struct RoundedRectStyle {
    fill: Retained<NSColor>,
    border: Retained<NSColor>,
    radius: f64,
    line_width: f64,
}

struct RoundedRectIvars {
    style: RefCell<RoundedRectStyle>,
}

define_class!(
    // SAFETY:
    // - NSView is designed for subclassing and this view only draws a rounded rectangle.
    // - AppKit creates and draws the view on the main thread.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RoundedRectIvars]
    struct RoundedRectView;

    unsafe impl NSObjectProtocol for RoundedRectView {}

    impl RoundedRectView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty_rect: NSRect) {
            let bounds = self.bounds();
            let inset = 0.5;
            let style = self.ivars().style.borrow();
            let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                NSRect::new(
                    NSPoint::new(inset, inset),
                    NSSize::new(
                        bounds.size.width - inset * 2.0,
                        bounds.size.height - inset * 2.0,
                    ),
                ),
                style.radius,
                style.radius,
            );

            style.fill.setFill();
            path.fill();
            if style.line_width > 0.0 {
                style.border.setStroke();
                path.setLineWidth(style.line_width);
                path.stroke();
            }
        }
    }
);

impl RoundedRectView {
    fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        fill: Retained<NSColor>,
        border: Retained<NSColor>,
        radius: f64,
        line_width: f64,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RoundedRectIvars {
            style: RefCell::new(RoundedRectStyle {
                fill,
                border,
                radius,
                line_width,
            }),
        });

        // SAFETY: NSView's designated frame initializer is called on the main thread.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    fn set_style(&self, fill: Retained<NSColor>, border: Retained<NSColor>, line_width: f64) {
        let mut style = self.ivars().style.borrow_mut();
        style.fill = fill;
        style.border = border;
        style.line_width = line_width;
        drop(style);
        self.setNeedsDisplay(true);
    }
}

struct SuggestionRow {
    background: Retained<RoundedRectView>,
    icon: Retained<NSImageView>,
    name: Retained<NSTextField>,
}

struct LauncherIvars {
    panel: OnceCell<Retained<KeyablePanel>>,
    backdrop: OnceCell<Retained<RoundedRectView>>,
    search_background: OnceCell<Retained<RoundedRectView>>,
    search_icon: OnceCell<Retained<NSImageView>>,
    query_field: OnceCell<Retained<NSTextField>>,
    suggestion_rows: OnceCell<Vec<SuggestionRow>>,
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
            _text_view: &NSTextView,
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
);

impl LauncherDelegate {
    fn new(
        mtm: MainThreadMarker,
        config: Config,
        applications: Vec<Application>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(LauncherIvars {
            panel: OnceCell::new(),
            backdrop: OnceCell::new(),
            search_background: OnceCell::new(),
            search_icon: OnceCell::new(),
            query_field: OnceCell::new(),
            suggestion_rows: OnceCell::new(),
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

        let width = self.ivars().config.window.width;
        let font = configured_font(mtm, &self.ivars().config.font);
        let border = color(&self.ivars().config.theme.border);
        // SAFETY: KeyablePanel inherits NSPanel's designated initializer and is
        // allocated on the AppKit main thread.
        let panel: Retained<KeyablePanel> = unsafe {
            msg_send![
                KeyablePanel::alloc(mtm),
                initWithContentRect: NSRect::new(
                    NSPoint::new(0.0, 0.0),
                    NSSize::new(width, IDLE_PANEL_HEIGHT)
                ),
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
        panel_window.setOpaque(false);
        panel_window.setBackgroundColor(Some(&NSColor::clearColor()));
        panel_window.setTitle(ns_string!("Capricorn"));

        let search_background = RoundedRectView::new(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(width - HORIZONTAL_INSET * 2.0, SEARCH_HEIGHT),
            ),
            color(&self.ivars().config.theme.input_background),
            border.clone(),
            SEARCH_CORNER_RADIUS,
            1.0,
        );
        let search_icon = NSImageView::initWithFrame(
            NSImageView::alloc(mtm),
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(SEARCH_ICON_SIZE, SEARCH_ICON_SIZE),
            ),
        );
        let magnifying_glass = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            ns_string!("magnifyingglass"),
            Some(ns_string!("Search")),
        );
        search_icon.setImage(magnifying_glass.as_deref());
        search_icon.setContentTintColor(Some(&color(&self.ivars().config.theme.accent)));

        let query_field = NSTextField::textFieldWithString(ns_string!(""), mtm);
        query_field.setBezeled(false);
        query_field.setBordered(false);
        query_field.setDrawsBackground(false);
        query_field.setBackgroundColor(Some(&color(&self.ivars().config.theme.input_background)));
        query_field.setTextColor(Some(&color(&self.ivars().config.theme.foreground)));
        query_field.setFont(Some(&font));
        query_field.setPlaceholderString(Some(ns_string!("Search applications…")));

        let content_view = panel_window
            .contentView()
            .expect("panel should have a content view");
        let backdrop = RoundedRectView::new(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(width, IDLE_PANEL_HEIGHT),
            ),
            color(&self.ivars().config.theme.background),
            border.clone(),
            PANEL_CORNER_RADIUS,
            1.0,
        );
        content_view.addSubview(&backdrop);
        content_view.addSubview(&search_background);
        content_view.addSubview(&search_icon);
        content_view.addSubview(&query_field);

        let mut rows = Vec::with_capacity(self.row_capacity());
        for _ in 0..self.row_capacity() {
            let background = RoundedRectView::new(
                mtm,
                NSRect::new(
                    NSPoint::new(0.0, 0.0),
                    NSSize::new(width - HORIZONTAL_INSET * 2.0, ROW_CONTENT_HEIGHT),
                ),
                NSColor::clearColor(),
                NSColor::clearColor(),
                ROW_CORNER_RADIUS,
                0.0,
            );
            let icon = NSImageView::initWithFrame(
                NSImageView::alloc(mtm),
                NSRect::new(
                    NSPoint::new(0.0, 0.0),
                    NSSize::new(APP_ICON_SIZE, APP_ICON_SIZE),
                ),
            );
            let name = text_label(mtm, "", &font);
            name.setTextColor(Some(&color(&self.ivars().config.theme.foreground)));
            background.setHidden(true);
            icon.setHidden(true);
            name.setHidden(true);

            content_view.addSubview(&background);
            content_view.addSubview(&icon);
            content_view.addSubview(&name);
            rows.push(SuggestionRow {
                background,
                icon,
                name,
            });
        }

        // SAFETY: AppKit stores this delegate weakly; run() retains it for the event loop.
        unsafe {
            query_field.setDelegate(Some(ProtocolObject::from_ref(self)));
        }

        self.ivars().backdrop.set(backdrop).ok();
        self.ivars().search_background.set(search_background).ok();
        self.ivars().search_icon.set(search_icon).ok();
        self.ivars().query_field.set(query_field).ok();
        self.ivars().suggestion_rows.set(rows).ok();

        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        panel_window.center();
        panel_window.makeKeyAndOrderFront(None);
        self.layout_search_box(IDLE_PANEL_HEIGHT);
        let first_responder = self
            .ivars()
            .query_field
            .get()
            .map(|field| &**field as &NSResponder);
        if !panel_window.makeFirstResponder(first_responder) {
            eprintln!("The search field did not become the panel's first responder.");
        }
        self.ivars().panel.set(panel).ok();
    }

    fn row_capacity(&self) -> usize {
        self.max_visible_rows()
            .min(self.ivars().config.search.max_results.max(1))
    }

    fn max_visible_rows(&self) -> usize {
        let configured_height = self.ivars().config.window.height;
        let available_height = configured_height - IDLE_PANEL_HEIGHT - RESULTS_GAP;
        (available_height / ROW_HEIGHT).floor().max(1.0) as usize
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
        self.render_suggestions(&query);
    }

    fn render_suggestions(&self, query: &str) {
        let Some(panel) = self.ivars().panel.get() else {
            return;
        };
        let Some(rows) = self.ivars().suggestion_rows.get() else {
            return;
        };

        let matches = self.ivars().matching_indices.borrow();
        let query_is_empty = query.trim().is_empty();
        let has_matches = !matches.is_empty();
        let visible_count = if query_is_empty {
            0
        } else if has_matches {
            matches.len().min(rows.len())
        } else {
            1
        };
        let start = if has_matches {
            self.ivars()
                .selected_index
                .get()
                .saturating_add(1)
                .saturating_sub(visible_count)
        } else {
            0
        };
        let panel_height = if visible_count == 0 {
            IDLE_PANEL_HEIGHT
        } else {
            IDLE_PANEL_HEIGHT + RESULTS_GAP + visible_count as f64 * ROW_HEIGHT
        };

        self.resize_panel(panel, panel_height);
        self.layout_search_box(panel_height);

        let row_width = self.ivars().config.window.width - HORIZONTAL_INSET * 2.0;
        for (visible_position, row) in rows.iter().enumerate() {
            if visible_position >= visible_count {
                row.background.setHidden(true);
                row.icon.setHidden(true);
                row.name.setHidden(true);
                continue;
            }

            let no_matches = !query_is_empty && !has_matches;
            let match_index = start + visible_position;
            let application = if no_matches {
                None
            } else {
                matches
                    .get(match_index)
                    .and_then(|index| self.ivars().applications.get(*index))
            };
            let selected = has_matches && match_index == self.ivars().selected_index.get();
            let item_y = panel_height
                - TOP_INSET
                - SEARCH_HEIGHT
                - RESULTS_GAP
                - (visible_position + 1) as f64 * ROW_HEIGHT
                + (ROW_HEIGHT - ROW_CONTENT_HEIGHT) / 2.0;
            let text_y = item_y + (ROW_CONTENT_HEIGHT - SUGGESTION_TEXT_HEIGHT) / 2.0;
            let item_x = HORIZONTAL_INSET;
            let name_foreground = if selected {
                &self.ivars().config.theme.selection_foreground
            } else if no_matches {
                &self.ivars().config.theme.muted
            } else {
                &self.ivars().config.theme.foreground
            };

            row.background.setHidden(false);
            row.background.setFrame(NSRect::new(
                NSPoint::new(item_x, item_y),
                NSSize::new(row_width, ROW_CONTENT_HEIGHT),
            ));
            row.background.set_style(
                if selected {
                    color(&self.ivars().config.theme.selection_background)
                } else {
                    NSColor::clearColor()
                },
                NSColor::clearColor(),
                0.0,
            );

            row.icon.setFrame(NSRect::new(
                NSPoint::new(
                    item_x + APP_ICON_LEFT_PADDING,
                    item_y + (ROW_CONTENT_HEIGHT - APP_ICON_SIZE) / 2.0,
                ),
                NSSize::new(APP_ICON_SIZE, APP_ICON_SIZE),
            ));
            if let Some(application) = application {
                let image = self.application_icon(&application.path);
                row.icon.setImage(Some(&image));
                row.icon.setHidden(false);
            } else {
                row.icon.setHidden(true);
            }

            let name_left_padding = if application.is_some() {
                APP_ICON_LEFT_PADDING + APP_ICON_SIZE + APP_ICON_TEXT_GAP
            } else {
                SUGGESTION_TEXT_LEFT_PADDING
            };
            row.name.setHidden(false);
            row.name.setFrame(NSRect::new(
                NSPoint::new(item_x + name_left_padding, text_y),
                NSSize::new(
                    row_width - name_left_padding - SUGGESTION_TEXT_LEFT_PADDING,
                    SUGGESTION_TEXT_HEIGHT,
                ),
            ));
            row.name.setDrawsBackground(false);
            row.name.setTextColor(Some(&color(name_foreground)));

            let name = application
                .map(|application| application.name.clone())
                .unwrap_or_else(|| "No matching applications".to_owned());
            row.name.setStringValue(&NSString::from_str(&name));
        }
    }

    fn resize_panel(&self, panel: &Retained<KeyablePanel>, height: f64) {
        let window = panel.as_super();
        let current = window.frame();
        let top = current.origin.y + current.size.height;
        let frame = NSRect::new(
            NSPoint::new(current.origin.x, top - height),
            NSSize::new(current.size.width, height),
        );
        window.setFrame_display_animate(frame, true, false);
        if let Some(backdrop) = self.ivars().backdrop.get() {
            backdrop.setFrame(NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(current.size.width, height),
            ));
            backdrop.setNeedsDisplay(true);
        }
    }

    fn layout_search_box(&self, panel_height: f64) {
        let left = HORIZONTAL_INSET;
        let top = panel_height - TOP_INSET - SEARCH_HEIGHT;
        let total_width = self.ivars().config.window.width - HORIZONTAL_INSET * 2.0;
        if let Some(background) = self.ivars().search_background.get() {
            background.setFrame(NSRect::new(
                NSPoint::new(left, top),
                NSSize::new(total_width, SEARCH_HEIGHT),
            ));
        }
        if let Some(icon) = self.ivars().search_icon.get() {
            icon.setFrame(NSRect::new(
                NSPoint::new(
                    left + SEARCH_ICON_LEFT_PADDING,
                    top + (SEARCH_HEIGHT - SEARCH_ICON_SIZE) / 2.0,
                ),
                NSSize::new(SEARCH_ICON_SIZE, SEARCH_ICON_SIZE),
            ));
        }
        if let Some(query_field) = self.ivars().query_field.get() {
            let query_x = left + SEARCH_ICON_LEFT_PADDING + SEARCH_ICON_SIZE + SEARCH_ICON_TEXT_GAP;
            let query_width = total_width
                - SEARCH_ICON_LEFT_PADDING
                - SEARCH_ICON_SIZE
                - SEARCH_ICON_TEXT_GAP
                - SEARCH_ICON_LEFT_PADDING;
            query_field.setFrame(NSRect::new(
                NSPoint::new(query_x, top + (SEARCH_HEIGHT - SEARCH_TEXT_HEIGHT) / 2.0),
                NSSize::new(query_width, SEARCH_TEXT_HEIGHT),
            ));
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
        self.render_suggestions(&query);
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

fn text_label(mtm: MainThreadMarker, initial_text: &str, font: &NSFont) -> Retained<NSTextField> {
    let field = NSTextField::wrappingLabelWithString(&NSString::from_str(initial_text), mtm);
    field.setBezeled(false);
    field.setBordered(false);
    field.setEditable(false);
    field.setSelectable(false);
    field.setDrawsBackground(false);
    field.setFont(Some(font));
    field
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
