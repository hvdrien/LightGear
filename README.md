![LightGear](docs/images/header.png)

**A tiny, native Windows 11 tray app for your gaming mouse and keyboard, with no vendor suite needed.**

LightGear replaces Razer Synapse and Logitech G HUB for everyday use: battery, DPI, polling rate, sleep timer, keyboard lighting and per-game lighting profiles. It is one 350 KB executable that uses about 3 MB of RAM and no CPU at idle. It installs no services, has no account and makes no network connections.

![LightGear flyouts: mouse (left) and keyboard (right)](docs/images/flyout-dark.png)

[Version française](README.fr.md)

> **Status:** early (0.x). Tested on one Razer mouse and one Logitech keyboard (see [Supported hardware](#supported-hardware)). The interface is in English, or in French when Windows is.

## Features

**Mouse (Razer)**
- Battery level and charging state, shown in the tray icon (glyph or coloured percentage).
- DPI slider (100–6400, 50 steps) with one-click presets.
- Polling rate (125 / 500 / 1000 Hz) and sleep delay.
- Optional *DPI button lock*: the on-board stages collapse to the current DPI, so the button under the wheel can't change it by accident.

**Keyboard (Logitech)**
- Battery level (from the battery voltage) and charging state.
- Lighting effects: off, fixed colour (8 swatches + the Windows colour picker), colour cycle and wave, with 3 speeds.
- **Per-app profiles**, like G HUB: the lighting follows the foreground program, with *Desktop* as the fallback. A profile can be created for the current game in one click.
- **Power saving**, as G HUB did it: the backlight dims after 1 minute without typing, fades out 4 minutes later and comes back on the next key press.
- Gives lighting control back to the keyboard's on-board effect when LightGear exits.

**Both**
- One process, **two tray icons**: pin or hide each one separately.
- A native-looking flyout (acrylic, light/dark theme, accent colour, high-DPI) and dark context menus.
- **Low-battery alerts at 20, 10 and 5 %**, drawn by the app itself and always on top. They still show while *Do Not Disturb* is on, which Windows notifications do not.
- Start with Windows (on by default, can be switched off in the menu).

## Supported hardware

| Device | Connection | Status |
|---|---|---|
| Razer Viper V3 HyperSpeed | HyperSpeed dongle | Tested |
| Logitech G915 TKL | LIGHTSPEED receiver | Tested |

Device detection is generic: any Razer mouse that speaks the standard Razer protocol, and any Logitech HID++ 2.0 keyboard with the `RGB_EFFECTS` (0x8071) feature, *should* work, possibly with missing features. If you own another model, please [open a device report](../../issues/new/choose): the output of the probe tools (see [CONTRIBUTING.md](CONTRIBUTING.md)) is all that is needed.

## Install

1. Quit Razer Synapse / Logitech G HUB, and preferably uninstall them. Both apps take over the devices and would fight LightGear.
2. Download `lightgear.exe` from the [latest release](../../releases/latest).
3. Put it in a folder of your own, for example `%LOCALAPPDATA%\Programs\LightGear\`, and run it.

LightGear adds itself to *Start with Windows* on first run. Its settings live in `%APPDATA%\LightGear\config.txt`.

**Uninstall:** right-click either tray icon → *Uninstall…*. This removes the start-up entry, the settings and, if the executable is in `%LOCALAPPDATA%\Programs\LightGear\`, the program itself; the keyboard returns to its built-in lighting.

> **Windows SmartScreen.** The executable is not code-signed yet, so the first launch may show *Windows protected your PC*. Click *More info* → *Run anyway*. Each release lists the SHA-256 of the file so you can check it (`Get-FileHash lightgear.exe`).

## What you give up compared with the vendor apps

- **Firmware updates.** Reinstall the vendor app temporarily when one is needed.
- Advanced lighting: per-key colours, breathing / ripple, screen- and audio-reactive effects, game integrations (Chroma, LIGHTSYNC).
- Macros and key or button remapping.
- Sensor calibration and lift-off distance (Razer).

Function-key shortcuts, game mode and the devices' on-board memory keep working without any software.

## Build from source

Requirements: Windows 10/11, the [Rust toolchain](https://rustup.rs) (MSVC). There are **no third-party crates**: everything is plain Win32 / GDI+ / HID.

```powershell
cargo build --release
# -> target\release\lightgear.exe
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the developer flags (offscreen renders, notification test) and the hardware probe tools, and [docs/](docs/) for the architecture and the protocol notes.

## Acknowledgements

LightGear talks to the devices using protocol knowledge published by other open-source projects:

- [OpenRazer](https://github.com/openrazer/openrazer): Razer report layout and command set.
- [Solaar](https://github.com/pwr-Solaar/Solaar): Logitech HID++ 2.0 and the battery voltage curve.
- [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB): Logitech lighting effect parameters.

Razer, Logitech, G HUB, Synapse and the product names are trademarks of their owners. LightGear is an independent project, not affiliated with or endorsed by them.

## License

[GPL-3.0-or-later](LICENSE). Copyright © 2026 the LightGear contributors.
