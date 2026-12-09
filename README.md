# Capricorn

## Rationale
After using macOS' spotlight after a while, I grew tired on waiting for it to search the application I want to launch.
For example, I have to wait for more or less half a second for it to search. I want something that can look up stuff as fast as
Linux's launch tools (e.g. rofi, dmenu).

## Features:

The scope of this program is really small that it covers only these things:
- Application Search
- Navigation with Up & Down arrow keys, or Ctrl+P and Ctrl+N

## Installation and Usage

Requires macOS and the Xcode Command Line Tools.

Install instructions:

Clone this repository and cd into it and run the following to install:
```sh
$> cargo install --path . --root "$HOME/.local"
```
Make sure that the .local/bin folder is in your system PATH. After install, you can run the program in your terminal by:
```sh
$> capricorn
```
Or add a keyboard shortcut in your window manager (e.g. aerospace) to launch.

Capricorn reads configuration from:

There is a sample config file in this repository and you may copy that to this path:
```sh
$> cd ~/Library/Application Support/Capricorn/config.toml
```

## Credits
The implementation of this software was inspired by [dmenu](https://tools.suckless.org/dmenu/).