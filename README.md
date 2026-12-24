# Capricorn

<div align="center">
    <img src="assets/capdemo.gif" alt="Gameplay of cavedive" />
</div>

## Rationale
After using macOS' spotlight after a while, I grew tired on waiting for it to search the application I want to launch.
For example, I have to wait for more or less half a second for it to search. I want something that can look up stuff as fast as
Linux's launch tools (e.g. rofi, dmenu).

## Features

- Searches installed `.app` bundles with case-insensitive, typo-tolerant matching.
- Shows application icons and lets you move between matches with Left/Right or
  Ctrl+P/Ctrl+N. Left on the first match moves back into the typed text.
- Enter launches the highlighted app; Escape or losing focus closes the launcher.
- Shows everything on one plain line under the menu bar, like dmenu.
- Supports TOML configuration, with SF Pro as the default font.

## Installation and Usage

Requires macOS and the Xcode Command Line Tools.

Install instructions:

Clone this repository and cd into it and run the following to install:
```sh
cargo install --path . --root "$HOME/.local"
```
Make sure that the .local/bin folder is in your system PATH. After install, you can run the program in your terminal by:
```sh
capricorn
```
Or add a keyboard shortcut in your window manager (e.g. aerospace) to launch.

Copy the sample configuration from the repository root to:

```sh
mkdir -p ~/.config/capricorn
cp config.example.toml ~/.config/capricorn/config.toml
```

If your file has the old Gruvbox colors, delete its `[theme]` section and set
`bold = false` under `[font]` to get the new look. The `[window]` section no longer does
anything.

Capricorn reads `~/.config/capricorn/config.toml` first. If it is absent, it
it still reads existing configuration from `~/Library/Application Support/Capricorn/`.

## Credits

Capricorn is a native macOS launcher written in Rust with AppKit, inspired by
[dmenu](https://tools.suckless.org/dmenu/).
