//! Keyboard lighting profiles, switched automatically by the foreground application
//! (like G HUB's per-game profiles). Profile 0 is the fallback ("Desktop"), used when nothing matches.

use crate::i18n::Tr;
use crate::logi::Effect;
use crate::win::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Off,
    Fixed,
    Cycle,
    Wave,
}
pub const KINDS: [Kind; 4] = [Kind::Off, Kind::Fixed, Kind::Cycle, Kind::Wave];
pub const KIND_LABELS: [Tr; 4] = [("Off", "Éteint"), ("Static", "Fixe"), ("Cycle", "Cycle"), ("Wave", "Vague")];

/// Speed presets: full period of the animation in ms.
pub const SPEEDS: [u16; 3] = [10_000, 5_000, 2_000];
pub const SPEED_LABELS: [Tr; 3] = [("Slow", "Lente"), ("Normal", "Normale"), ("Fast", "Rapide")];

pub const SWATCHES: [u32; 8] = [0xFFFFFF, 0xFF0000, 0xFF5A00, 0xFFC800, 0x00FF30, 0x00E5FF, 0x0040FF, 0x9000FF];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub kind: Kind,
    pub color: u32,
    pub speed: u16,
}

impl Look {
    pub fn effect(&self) -> Effect {
        match self.kind {
            Kind::Off => Effect::Off,
            Kind::Fixed => Effect::Fixed(self.color),
            Kind::Cycle => Effect::Cycle(self.speed),
            Kind::Wave => Effect::Wave(self.speed),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub name: String,
    /// Lower-case fragment of the program's full path ("" for Bureau).
    pub rule: String,
    pub look: Look,
}

const WHITE: Look = Look { kind: Kind::Fixed, color: 0xFFFFFF, speed: 5_000 };

/// First run: only the fallback profile. Per-app profiles are added from the flyout
/// ("New profile for “…”") while the program is in the foreground.
pub fn defaults() -> Vec<Profile> {
    vec![Profile { name: crate::i18n::tx("Desktop", "Bureau").into(), rule: String::new(), look: WHITE }]
}

/// Profile for a program path (lower-case), 0 = the fallback profile.
pub fn matching(profiles: &[Profile], path: &str) -> usize {
    profiles.iter().enumerate().skip(1).find(|(_, p)| !p.rule.is_empty() && path.contains(&p.rule)).map(|(i, _)| i).unwrap_or(0)
}

pub fn to_line(p: &Profile) -> String {
    let k = match p.look.kind {
        Kind::Off => "off",
        Kind::Fixed => "fixed",
        Kind::Cycle => "cycle",
        Kind::Wave => "wave",
    };
    format!("profile={}|{}|{}|{:06x}|{}", p.name.replace('|', " "), p.rule, k, p.look.color, p.look.speed)
}

pub fn from_line(v: &str) -> Option<Profile> {
    let f: Vec<&str> = v.split('|').collect();
    if f.len() != 5 {
        return None;
    }
    let kind = match f[2] {
        "off" => Kind::Off,
        "fixed" => Kind::Fixed,
        "cycle" => Kind::Cycle,
        "wave" => Kind::Wave,
        _ => return None,
    };
    Some(Profile {
        name: f[0].into(),
        rule: f[1].to_lowercase(),
        look: Look { kind, color: u32::from_str_radix(f[3], 16).ok()? & 0xFF_FFFF, speed: f[4].parse().ok()? },
    })
}

#[link(name = "user32")]
extern "system" {
    fn GetWindowThreadProcessId(h: H, pid: *mut u32) -> u32;
    fn SetWinEventHook(
        min: u32,
        max: u32,
        m: H,
        f: unsafe extern "system" fn(H, u32, H, i32, i32, u32, u32),
        pid: u32,
        tid: u32,
        flags: u32,
    ) -> H;
    fn GetForegroundWindow() -> H;
    fn GetClassNameW(h: H, buf: *mut u16, n: i32) -> i32;
}

/// Shell surfaces that take the focus for a moment (taskbar, tray overflow, Alt+Tab,
/// Start/Search): they must not switch the keyboard to the fallback profile.
const TRANSIENT_CLASSES: [&str; 9] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "Windows.UI.Core.CoreWindow",
    "TaskListThumbnailWnd",
];

fn class_of(hwnd: H) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
    fn QueryFullProcessImageNameW(h: H, flags: u32, buf: *mut u16, n: *mut u32) -> i32;
    #[link_name = "CloseHandle"]
    fn close_handle(h: H) -> i32;
    fn GetCurrentProcessId() -> u32;
}

/// Full path (lower-case) of the program owning `hwnd`; None for our own windows and for
/// transient shell surfaces.
pub fn window_program(hwnd: H) -> Option<String> {
    if TRANSIENT_CLASSES.contains(&class_of(hwnd).as_str()) {
        return None;
    }
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if h == 0 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
        close_handle(h);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..n as usize]).to_lowercase())
    }
}

pub fn foreground_program() -> Option<String> {
    window_program(unsafe { GetForegroundWindow() })
}

/// Calls `f` with the new foreground window each time it changes (event-driven, no polling).
pub fn watch_foreground(f: unsafe extern "system" fn(H, u32, H, i32, i32, u32, u32)) {
    const EVENT_SYSTEM_FOREGROUND: u32 = 3;
    unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, f, 0, 0, 0) };
}

/// "c:\games\cyberpunk 2077\bin\x64\cyberpunk2077.exe" → ("Cyberpunk2077", "\cyberpunk2077.exe")
pub fn program_profile(path: &str) -> (String, String) {
    let file = path.rsplit('\\').next().unwrap_or(path);
    let rule = format!("\\{}", file);
    let stem = file.strip_suffix(".exe").unwrap_or(file);
    let stem = stem.split("-win64").next().unwrap_or(stem);
    let mut name: String = stem.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    name.extend(stem.chars().skip(1));
    (name, rule)
}
