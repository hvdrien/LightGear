# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-05

### Changed
- New application icon, with every size from 16 to 256 px so it stays sharp in Explorer and the Start menu.

## [0.1.0] - 2026-12-05

First public version.

### Mouse (Razer)
- Battery and charging state in the tray icon (glyph or coloured percentage).
- DPI slider and presets, polling rate, sleep delay, optional DPI button lock.

### Keyboard (Logitech)
- Battery (from voltage) and charging state.
- Lighting effects: off, fixed colour, colour cycle, wave, with 3 speeds.
- Per-application lighting profiles that follow the foreground program.
- Host-side power saving: dim after inactivity, fade out, restore on the next key.
- Lighting control is given back to the keyboard on exit.

### General
- One process with two independent tray icons and a native Windows 11 flyout.
- Always-on-top low-battery alerts (20 / 10 / 5 %) that still show in Do Not Disturb.
- Start with Windows.
- *Uninstall…* in the tray menus: removes the start-up entry, the settings and the installed program.
- Interface in English, or in French when Windows is.
- Application icon, version information and manifest embedded in the executable.

[Unreleased]: ../../compare/v0.1.1...HEAD
[0.1.1]: ../../compare/v0.1.0...v0.1.1
[0.1.0]: ../../releases/tag/v0.1.0
