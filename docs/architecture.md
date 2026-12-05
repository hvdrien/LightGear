# Architecture

LightGear is a single Win32 process with no dependencies beyond the Windows SDK libraries (user32, gdi32, gdiplus, dwmapi, hid, setupapi, comdlg32, advapi32…).

## Threads

```
            ┌──────────────────────────── UI thread ────────────────────────────┐
            │ hidden window · 2 tray icons · flyout · menus · toast · config     │
            │ GetMessage (idle) / DwmFlush-paced loop (only while animating)     │
            └──────▲───────────────────────────────▲─────────────────────────────┘
       PostMessage │ WM_DEV (Event)    PostMessage │ WM_KDEV (KEvent)
                   │                               │
   mpsc Cmd ┌──────┴──────┐           mpsc KCmd ┌──┴────────────┐   KCmd::Activity  ┌────────────────┐
  ─────────►│ mouse worker│          ──────────►│ keyboard worker│◄─────────────────│ activity       │
            │ (worker.rs) │                     │ (kworker.rs)   │                  │ listener       │
            └──────┬──────┘                     └──────┬─────────┘                  │ (blocking read)│
                   │ feature reports                   │ HID++ long reports          └───────┬────────┘
                   ▼                                   ▼                                     ▼
             Razer dongle                       LIGHTSPEED receiver  ◄──────────────────────┘
```

- **UI thread** (`main.rs`). Owns every window. It never talks to a device directly: a wireless command takes about 7 ms, and much longer when the device is asleep.
- **Mouse worker** (`worker.rs`). Owns the Razer handle. It executes `Cmd`s (refresh, set DPI, set polling rate…) and posts back `Event`s.
- **Keyboard worker** (`kworker.rs`). Owns the HID++ handle. It keeps the requested effect applied, reclaiming software control after the keyboard has been switched off and on, and it runs the power-saving state machine (`Active → Idle → Sleeping`).
- **Activity listener**. A second handle on the same HID collection, blocked in an overlapped `ReadFile` until the keyboard reports activity or inactivity.

The workers wake up only on a command, on a device report, or when a fade-out is due. The UI asks for a refresh once a minute (`POLL_MS`) and each time the flyout opens.

## Modules

| File | Role |
|---|---|
| `main.rs` | App state, window procedure, tray icons, mouse view of the flyout, menus, config, autostart, developer flags |
| `kbd_ui.rs` | Keyboard view of the flyout and keyboard context menu |
| `gfx.rs` | GDI+ canvas: anti-aliased shapes, text, premultiplied 32-bit buffers for layered windows and icons |
| `toast.rs` | Low-battery alert: a topmost, non-activating, acrylic window, animated in and out |
| `win.rs` | Hand-written Win32 declarations shared by the modules |
| `razer.rs` | Razer protocol: device discovery, feature-report transport, commands |
| `worker.rs` | Mouse thread |
| `logi.rs` | Logitech HID++ 2.0: discovery behind a receiver, feature table, commands, notifications |
| `kworker.rs` | Keyboard thread and power saving |
| `profiles.rs` | Lighting profiles, foreground-program detection (`SetWinEventHook`) |
| `i18n.rs` | Interface language (English, or French when Windows is), picked once at start-up |
| `uninstall.rs` | *Uninstall…* menu item: start-up entry, settings, shortcut and install folder |
| `../build.rs` | Writes the Windows resources (icon, version information, manifest) as a `.res` file for the linker, without a resource compiler |

## Rendering

The flyout and the toast are layered windows (`UpdateLayeredWindow`) drawn into a premultiplied BGRA buffer with GDI+. A DWM acrylic backdrop sits behind them. The flyout follows the Windows theme (`SystemUsesLightTheme`, the taskbar's setting) and accent palette (`Explorer\Accent\AccentPalette`), and updates live when they change, and every size is a logical pixel multiplied by the system DPI scale.

While an animation runs (open/close slide, toggle knobs, toast), the message loop drains the queue, draws one frame and waits for the next DWM composition (`DwmFlush`). Otherwise it blocks in `GetMessage`.

Tray icons are rendered at the system small-icon size: a Segoe Fluent glyph with a battery gauge, or the battery percentage in colour.

## Tray icons

Each icon has a fixed GUID (`NIF_GUID`), so Windows remembers its pinned or hidden state separately. Each icon also has its own callback message, so a click knows which device it is about: `WM_TRAY` for the mouse, `WM_TRAY_K` for the keyboard. Icons are added again when Explorer restarts (`TaskbarCreated`).

## Profiles

`SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` calls back on every foreground change, with no polling. LightGear then gets the program path with `QueryFullProcessImageNameW`. A profile matches when its rule, a lower-case fragment of the path, is contained in that path. Transient shell surfaces (taskbar, tray overflow, Alt+Tab, Start) are ignored, so clicking the tray icon doesn't switch the keyboard to *Bureau*.

## Configuration

`%APPDATA%\LightGear\config.txt` is a plain `key=value` file, rewritten on every change:

```
locked=0                 # DPI button lock
expanded=1               # mouse flyout expanded
icon=glyph               # glyph | percent
stages=400x400,800x800   # on-board DPI stages saved before locking
kexpanded=1
kauto=1                  # automatic profiles
kpower=1                 # power saving
kicon=1                  # show keyboard icon
kseen=1                  # a keyboard has been seen once
profile=Bureau||fixed|ffffff|5000
profile=Valorant|\riot games\valorant\|cycle|ffffff|5000
```

Profile lines are `name|rule|off,fixed,cycle,wave|rrggbb|period in ms`. The first profile is the fallback.
