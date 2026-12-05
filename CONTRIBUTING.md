# Contributing

Thanks for your interest! LightGear aims to stay **small, fast and dependency-free**. Please keep these goals in mind:

- **No third-party crates.** Windows APIs are declared by hand in `src/win.rs` (or next to the module that uses them).
- **No polling loops, nothing busy in the background.** The UI thread blocks in `GetMessage`, device threads block on channels or overlapped HID reads, and the devices are refreshed once a minute.
- **The device is the source of truth.** Read effect lists, DPI stages and the like from the device instead of hard-coding them.
- **Look native.** Use Segoe UI Variable / Segoe Fluent Icons, the system accent colour, light and dark themes.

## Building and checking

```powershell
cargo build --release
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
```

CI runs the same three commands on every push and pull request.

## Developer flags

The release executable has a few hidden switches that are handy when working on the UI:

| Command | What it does |
|---|---|
| `lightgear --dump-popup out.bmp [light\|dark]` | Renders the mouse flyout offscreen, with fake data |
| `lightgear --dump-popup out.bmp dark collapsed` | Same, collapsed |
| `lightgear --dump-popup out.bmp dark kbd <profile> [profile\|swatch\|kind]` | Renders the keyboard flyout, optionally with a hovered control |
| `lightgear --dump-icons out.bmp` | Enlarged preview of the tray icons on dark and light taskbars |
| `lightgear --dump-bench out.txt` | Timings of the hot paths (rendering, HID commands) |
| `lightgear --test-notif <percent> [kbd]` | Shows the low-battery alert for that level, then quits after 20 s |

Set `LIGHTGEAR_LANG=en` or `fr` to force the interface language. `docs/images/flyout-*.png` are made with `--dump-popup` in English.

## Hardware probe tools

`examples/` contains small command-line tools used to work out the protocols. They are not part of the app:

| Tool | Writes to the device? | Purpose |
|---|---|---|
| `cargo run --release --example logi_probe` | no | Lists each Logitech HID++ device behind a receiver: feature table, name, battery |
| `cargo run --release --example razer_ledprobe` | no | Which lighting / power commands a Razer mouse answers |
| `cargo run --release --example razer_probe [write]` | only with `write`, and restores | Reads (and round-trips) polling rate and sleep delay |
| `cargo run --release --example logi_test [steps…]` | yes | Keyboard lighting experiments: `red`, `cycle`, `wave`, `claim`, `release`, `power150`, `listen60`, … |

Quit LightGear (and any vendor software) before running them, since only one program should drive a device at a time.

## Adding a device

1. Run the read-only probe for your device (`logi_probe` or `razer_ledprobe`) and attach its output to a [device report](../../issues/new/choose).
2. Razer: if the mouse answers on a different transaction id, add it to the list in `razer::find_device`. Give it a display name in `device_name` (`src/main.rs`).
3. Logitech: `logi::find_keyboard` picks the first device with `RGB_EFFECTS` (0x8071) and `BATTERY_VOLTAGE` (0x1001). Zones and effects are read from the device. Check that the parameter layouts in `Keyboard::set_effect` hold for your model.

The protocol notes in [`docs/`](docs/) describe everything the app relies on.

## Pull requests

- Keep each pull request focused, and describe how you tested it (which device, which connection).
- User-facing text exists in English and French: wrap every new string in `tx("English", "Français")` (see `src/i18n.rs`). Keep it short and in the same tone. Other languages are welcome.
- By contributing, you agree that your contribution is licensed under the project's [GPL-3.0-or-later](LICENSE) licence.

Please follow the [code of conduct](CODE_OF_CONDUCT.md). Security problems go through private reporting, see [SECURITY.md](SECURITY.md).
