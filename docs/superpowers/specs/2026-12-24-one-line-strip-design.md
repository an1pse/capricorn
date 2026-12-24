# One-line strip: design

## Why

Capricorn exists to be as quick as rofi and dmenu. Its window should look like
it belongs with them: one plain line, no decoration, nothing that grows.

## What it looks like

```
 menu bar
┌──────────────────────────────────────────────────────────────────────┐
│ s          █ [icon] Safari █  [icon] Shortcuts   [icon] Steam   ...    │
└──────────────────────────────────────────────────────────────────────┘
```

- One solid strip, as tall as the menu bar and directly under it (30 points when
  the menu bar is hidden). It spans the
  screen's usable width, so it does not cover a Dock on the side.
- It opens on the screen that has keyboard focus.
- Square corners, a one-point line along the bottom, and the normal Mac shadow.
- Typed text sits on the left in a 150-point space. Longer text scrolls there.
- Matches run left to right, each with a 22-point icon and its name.
- The selected match is a light block with dark text, the full strip height.
- Nothing typed: only "Search applications…". No match: "No matching
  applications" in the quiet text color, with no highlight.
- The strip never changes size, and nothing animates.

## How it behaves

- Left/Right move the selection while the text cursor is at the end of the typed
  text. Left on the first match, or either key inside the text, moves the text
  cursor. Ctrl+P/Ctrl+N and Up/Down also move the selection.
- Enter opens the app; Escape or losing focus closes the strip.
- When matches do not fit, the row scrolls just enough to show all of the
  selected one.
- Search, ranking, app discovery and launching do not change.

## Settings

Defaults are neutral and always dark:

| Setting | Default | Used for |
|---|---|---|
| `background` | `#1c1c1c` | Strip |
| `foreground` | `#f3f3f3` | Typed text |
| `muted` | `#a3a3a3` | Other matches, placeholder, "no match" |
| `border` | `#333333` | Bottom line |
| `selection_background` | `#f3f3f3` | Selected match |
| `selection_foreground` | `#1c1c1c` | Its name |

- `bold` now defaults to `false`. Font family, size and `max_results` stay.
- Removed because nothing uses them: the `[window]` section, `accent` and
  `input_background`. Files that still contain them load normally.
- The conversion of old yellow defaults to orange goes too. Colors in an
  existing file are used as written.
- The README tells people with the old colors to delete their `[theme]` section
  to get the new ones.

## Approaches

1. **Rework the published window code (chosen).** Keep its focus, keyboard and
   launch handling, and replace the box and vertical rows with the strip.
2. Strip down the unpublished Liquid Glass version. Rejected: most of it would
   be deleted, and its history should stay unpublished.
3. Keep both a list and a strip behind a setting. Rejected: two layouts to
   maintain, and nobody asked for the choice.

## Not included

Light mode, glass, animation, mouse selection, and a setting for the strip's
position or height.

## Files and checks

- Change `src/ui/macos.rs`, `src/config.rs`, `config.example.toml`, `README.md`
  and `Cargo.toml` (the AppKit screen feature).
- Add `.superpowers/` to `.gitignore`; it holds local mock-ups.
- Unit tests cover the scrolling calculation, the new defaults, and old files
  with removed settings.
- Run the app and check typing, selection past the edge, no match, launching,
  Escape and losing focus. Check a side Dock and a second screen if available.
