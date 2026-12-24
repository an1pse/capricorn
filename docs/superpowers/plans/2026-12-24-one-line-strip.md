# One-line strip Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the boxed launcher window with one plain strip under the menu bar.

**Architecture:** Keep the existing delegate, keyboard handling, search and launching. The panel itself draws the strip color; `NSBox` views draw the highlight and bottom line, so the custom drawing class goes away. Matches sit in a clipping view beside the text field and are moved left when the selected one would not fit.

**Tech Stack:** Rust 2021, objc2 0.6, objc2-app-kit 0.3 (existing dependencies only)

**Spec:** `docs/superpowers/specs/2026-12-24-one-line-strip-design.md`

## Global Constraints

- Strip 38 points tall; typing area 150; icons 22; bottom line 1.
- Colors: `#1c1c1c`, `#f3f3f3`, `#a3a3a3`, border `#333333`, selection `#f3f3f3` with `#1c1c1c` text.
- No glass, animation, rounded corners, mouse selection or new dependencies.
- Search, discovery and launching code do not change.

## Review Focus

- An app name wider than the row: shortened with an ellipsis, never pushed out of view.
- Text longer than the typing area: scrolls inside it and never runs under the matches.
- Settings files written for the old version: load, with their remaining colors as written.
- `max_results` of 0 or a huge number: no crash, and no more item views than apps.
- The largest allowed font (24): text still fits the 38-point strip.

## Task 1: Settings

**Files:** Modify `src/config.rs`, `config.example.toml`, `README.md`, `.gitignore`

**Interfaces:** Produces `Config { applications, search, font, theme }` and `ThemeConfig { background, foreground, border, muted, selection_background, selection_foreground }`, all `String`.

- [ ] **Step 1: Write failing tests** in `src/config.rs`: `default_theme_is_neutral` asserts the six colors above and `!font.bold`; `files_with_removed_settings_still_load` parses `[window] width = 900.0` with `accent`, `input_background` and `selection_background = "#d79921"`, and asserts the last is unchanged. Update the existing tests to the remaining fields and delete the three migration tests.
- [ ] **Step 2:** Run `cargo test config`. Expected: the new tests fail.
- [ ] **Step 3:** Remove `WindowConfig`, `accent`, `input_background` and `migrate_legacy_defaults`; set the new defaults in the code and the example file. Update the README feature line and add the note about deleting an old `[theme]` section. Ignore `/.superpowers`.
- [ ] **Step 4:** Tests can compile only with Task 2, so run them there and commit both together.

## Task 2: Strip

**Files:** Modify `src/ui/macos.rs`, `Cargo.toml` (add `NSBox`, `NSCell`, `NSScreen` and whatever they require; drop features no longer used)

**Interfaces:** Consumes Task 1's `Config`. Produces private `fn item_width(name_width: f64, available: f64) -> f64` and `fn row_offset(selected_right: f64, available: f64) -> f64`.

- [ ] **Step 1: Write failing tests** in `src/ui/macos.rs`:
  - `item_is_as_wide_as_its_contents`: `item_width(50.0, 600.0) == 108.0` (14 + 22 + 8 + 50 + 14)
  - `long_names_are_limited_to_the_row`: `item_width(900.0, 600.0) == 600.0`
  - `row_stays_put_while_selection_fits`: `row_offset(600.0, 600.0) == 0.0`
  - `row_moves_just_enough_to_show_selection`: `row_offset(640.0, 600.0) == 40.0`
- [ ] **Step 2:** Run `cargo test ui`. Expected: compile failure, functions missing.
- [ ] **Step 3:** Implement both functions, then place the panel at the top of `NSScreen::mainScreen`'s `visibleFrame`, and lay out the text field, clipping view, highlight, icons and names. Single-line names truncate at the tail. Create `max_results` item views, limited to the number of apps and at least one. The text field takes the full width while empty and 150 points otherwise.
- [ ] **Step 4:** Run `cargo fmt --check`, `cargo clippy`, `cargo test`. Expected: all pass with no new warnings.
- [ ] **Step 5:** Run the app. Check empty, `s`, selection past the edge, long text, no match, launch, Escape, losing focus, and font size 24.
- [ ] **Step 6:** Commit Tasks 1 and 2.

## Task 3: Independent review

- [ ] Review the branch for spec compliance, correctness and AppKit behavior; confirm each finding before fixing it; rerun Task 2's checks.
