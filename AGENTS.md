# Repository Guidelines

## Project Structure

Capricorn is a Rust macOS application launcher. Core files live in `src/`: `catalog.rs` discovers `.app` bundles, `search.rs` ranks matches, `launcher.rs` opens the selected bundle, and `config.rs` loads TOML settings. `ui/mod.rs` selects the platform implementation; `ui/macos.rs` contains the AppKit window and interaction code. `config.example.toml` documents user settings. There is no separate assets or tests directory currently.

## Build and Development Commands

- `cargo fmt` formats Rust files; use `cargo fmt --check` to check formatting without changes.
- `cargo check` compiles the project without launching the UI.
- `cargo run` builds and opens the launcher; the interactive UI requires macOS.
- `cargo test` runs Rust unit and integration tests. No test files exist yet.

## Style and Design

Use standard `rustfmt` formatting and four-space indentation. Name modules, functions, and variables with `snake_case`; use `PascalCase` for types. Prefer small, direct changes and existing dependencies. Keep AppKit feature flags required by the APIs in `src/ui/macos.rs`, and preserve the `.app` bundle validation in `launcher.rs`. Avoid adding command-line program execution: Capricorn is limited to installed application bundles.

## Testing

Add unit tests beside the logic they cover with `#[cfg(test)]`; use a top-level `tests/` directory only for integration behavior. Give tests descriptive behavior-based names, such as `ranks_case_insensitive_names`. Run `cargo test` after adding tests. For UI or launch changes, also run `cargo run` on macOS and check search, keyboard selection, focus dismissal, and app launching.

## Commits and Pull Requests

Write commit subjects in the imperative mood, capitalize the first word, keep them to about 50 characters, and omit the trailing period (for example, `Fix app bundle ordering`). Separate an optional body with a blank line, wrap it around 72 characters, and explain why the change is needed or any trade-offs. Add issue references in a footer when relevant. Pull requests should explain the behavior change, list verification commands and results, and include a screenshot for visible UI changes. Update `config.example.toml` when configuration fields or defaults change.

## Configuration

Use `config.example.toml` as the reference for `~/.config/capricorn/config.toml`. Existing files under `~/Library/Application Support/Capricorn/` and the former `MacOS Launcher` folder remain fallback sources when the new file is absent. Do not commit personal configuration or build output; `/target` is ignored.
