#![windows_subsystem = "windows"]
#![allow(non_snake_case, clippy::missing_safety_doc, clashing_extern_declarations)]

mod gfx;
mod i18n;
mod kbd_ui;
mod kworker;
mod logi;
mod profiles;
mod razer;
mod toast;
mod uninstall;
mod win;
mod worker;

use gfx::{Canvas, Font, CENTER, FAR, NEAR};
use i18n::{pct, tr, tx, Tr};
use kworker::{KCmd, KEvent, WM_KDEV};
use std::ptr::{null, null_mut};
use win::*;
use worker::{Cmd, Event, WM_DEV};

const APP_NAME: &str = "LightGear";
const WM_TRAY: u32 = 0x8000 + 1;
const WM_TRAY_K: u32 = 0x8000 + 4;
/// Fixed identities so Windows remembers each icon separately (pin / hide one or the other).
const TRAY_GUIDS: [GUID; 2] = [
    GUID { d1: 0x6c3a_1f52, d2: 0x8e1d, d3: 0x4b7a, d4: [0x9f, 0x2e, 0x41, 0x7d, 0x53, 0xa0, 0x11, 0x01] },
    GUID { d1: 0x6c3a_1f52, d2: 0x8e1d, d3: 0x4b7a, d4: [0x9f, 0x2e, 0x41, 0x7d, 0x53, 0xa0, 0x11, 0x02] },
];
const NIF_GUID: u32 = 0x20;
const T_POLL: usize = 1;
const T_APPLY: usize = 2;
const T_STAGE: usize = 3;
const T_QUIT: usize = 4;
const POLL_MS: u32 = 60_000;

const DPI_MIN: u16 = 100;
const DPI_MAX: u16 = 6400;
const DPI_STEP: u16 = 50;
const PRESETS: [u16; 5] = [400, 800, 1200, 1600, 3200];
const POLL_RATES: [u16; 3] = [125, 500, 1000];
const IDLE_MIN: [u16; 5] = [1, 2, 5, 10, 15];

// Glyphs (Segoe Fluent Icons)
const G_MOUSE: &str = "\u{E962}";
const G_KEYBOARD: &str = "\u{E765}";
const G_CHEV_UP: &str = "\u{E70E}";
const G_CHEV_DOWN: &str = "\u{E70D}";
const G_BATTERY_UNKNOWN: &str = "\u{E996}";

// ---------------------------------------------------------------- layout (logical px)
pub(crate) const W: f32 = 360.0;
pub(crate) const PADX: f32 = 24.0;
const HEADER_H: f32 = 56.0;
const H_COLLAPSED: f32 = HEADER_H;
const H_EXPANDED: f32 = 360.0;
const SLIDER_CY: f32 = 74.0;
const SL_X0: f32 = PADX;
const SL_X1: f32 = W - PADX - 52.0;
const PRESET_Y: f32 = 100.0;
const PRESET_H: f32 = 32.0;
const SETTING_Y0: f32 = 144.0; // polling / sleep rows
const SETTING_H: f32 = 32.0;
const SETTING_GAP: f32 = 8.0;
const SETTING_X0: f32 = PADX + 116.0;
const SETTING_LABELS: [Tr; 2] = [("Polling (Hz)", "Fréquence (Hz)"), ("Sleep (min)", "Veille (min)")];
const TOGGLE_Y0: f32 = SETTING_Y0 + 2.0 * SETTING_H + SETTING_GAP + 12.0;
const TOGGLE_H: f32 = 40.0;
const CHEVRON: (f32, f32, f32) = (W - 12.0 - 32.0, (HEADER_H - 32.0) / 2.0, 32.0);
const TOGGLE_LABELS: [Tr; 3] = [
    ("Lock the DPI button", "Bloquer le bouton DPI"),
    ("Battery % as tray icon", "Pourcentage coloré dans la barre"),
    ("Start with Windows", "Lancer au démarrage"),
];

// ---------------------------------------------------------------- theme (WinUI 3 color tokens)

struct Theme {
    light: bool,
    accent: u32,
    accent_hover: u32,
    accent_press: u32,
    on_accent: u32,
    text1: u32,
    text2: u32,
    text3: u32,
    fill: u32,
    fill_hover: u32,
    fill_press: u32,
    stroke: u32,
    strong: u32,
    thumb: u32,
    toggle_off: u32,
    subtle_hover: u32,
    subtle_press: u32,
    solid_bg: u32,
}

fn reg_dword(key: &str, val: &str) -> Option<u32> {
    let mut d = 0u32;
    let mut n = 4u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(val).as_ptr(), 0x10, null_mut(), &mut d as *mut u32 as _, &mut n)
    };
    (r == 0).then_some(d)
}

fn system_light() -> bool {
    reg_dword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "SystemUsesLightTheme").unwrap_or(0) == 1
}

/// [Light3, Light2, Light1, Accent, Dark1, Dark2, Dark3, -] as ARGB.
fn accent_palette() -> [u32; 8] {
    let mut b = [0u8; 32];
    let mut n = 32u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent").as_ptr(),
            wide("AccentPalette").as_ptr(),
            0x08,
            null_mut(),
            b.as_mut_ptr() as _,
            &mut n,
        )
    };
    let mut p = [0xFF99_EBFF, 0xFF4C_C2FF, 0xFF00_91F8, 0xFF00_78D4, 0xFF00_67C0, 0xFF00_3E92, 0xFF00_1A68, 0xFF00_0000];
    if r == 0 && n >= 32 {
        for (i, c) in p.iter_mut().enumerate() {
            let o = i * 4;
            *c = 0xFF00_0000 | (b[o] as u32) << 16 | (b[o + 1] as u32) << 8 | b[o + 2] as u32;
        }
    }
    p
}

fn with_alpha(c: u32, a: u32) -> u32 {
    (a << 24) | (c & 0x00FF_FFFF)
}

impl Theme {
    fn load() -> Theme {
        Theme::load_for(system_light())
    }

    fn load_for(light: bool) -> Theme {
        let pal = accent_palette();
        let accent = if light { pal[4] } else { pal[1] };
        let (accent_hover, accent_press) = (with_alpha(accent, 0xE6), with_alpha(accent, 0xCC));
        let lum = 0.2126 * ((accent >> 16) & 0xFF) as f32 + 0.7152 * ((accent >> 8) & 0xFF) as f32 + 0.0722 * (accent & 0xFF) as f32;
        let on_accent = if lum > 140.0 { 0xFF00_0000 } else { 0xFFFF_FFFF };
        if light {
            Theme {
                light,
                accent,
                accent_hover,
                accent_press,
                on_accent,
                text1: 0xE400_0000,
                text2: 0x9E00_0000,
                text3: 0x7200_0000,
                fill: 0xB3FF_FFFF,
                fill_hover: 0x80F9_F9F9,
                fill_press: 0x4DF9_F9F9,
                stroke: 0x1A00_0000,
                strong: 0x7200_0000,
                thumb: 0xFFFF_FFFF,
                toggle_off: 0x0600_0000,
                subtle_hover: 0x0900_0000,
                subtle_press: 0x0600_0000,
                solid_bg: 0xFFEE_EEEE,
            }
        } else {
            Theme {
                light,
                accent,
                accent_hover,
                accent_press,
                on_accent,
                text1: 0xFFFF_FFFF,
                text2: 0xC5FF_FFFF,
                text3: 0x87FF_FFFF,
                fill: 0x0FFF_FFFF,
                fill_hover: 0x15FF_FFFF,
                fill_press: 0x08FF_FFFF,
                stroke: 0x14FF_FFFF,
                strong: 0x8BFF_FFFF,
                thumb: 0xFF45_4545,
                toggle_off: 0x1900_0000,
                subtle_hover: 0x0FFF_FFFF,
                subtle_press: 0x0AFF_FFFF,
                solid_bg: 0xFF2C_2C2C,
            }
        }
    }
}

// ---------------------------------------------------------------- animation

#[derive(Clone, Copy)]
struct Anim {
    cur: f32,
    target: f32,
}
impl Anim {
    fn new(v: f32) -> Anim {
        Anim { cur: v, target: v }
    }
    /// Exponential ease towards the target; `k` is the fraction covered this frame.
    fn step(&mut self, k: f32) -> bool {
        let d = self.target - self.cur;
        if d.abs() < 0.02 {
            self.cur = self.target;
            false
        } else {
            self.cur += d * k;
            true
        }
    }
}

/// Which device the flyout shows (one tray icon each).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum View {
    Mouse,
    Kbd,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Hit {
    None,
    KProfile,
    KKind(usize),
    KColor(usize),
    KSpeed(usize),
    Slider,
    Preset(usize),
    Toggle(usize),
    Poll(usize),
    Idle(usize),
    Chevron,
}

struct Fonts {
    icon_small: Font,
    icon_large: Font,
    caption: Font,
    body: Font,
    strong: Font,
}

pub(crate) struct App {
    hwnd: H,
    /// Channel to the device thread (None in offscreen dump/bench modes).
    dev_tx: Option<std::sync::mpsc::Sender<Cmd>>,
    /// A handle to the receiver is open.
    connected: bool,
    /// DPI writes sent but not yet acknowledged: device reads must not override the slider.
    dpi_inflight: u32,
    name: String,
    battery: Option<u8>,
    charging: bool,
    online: bool,
    dpi: u16,
    /// Read from the mouse's on-board settings (None = unknown / offline).
    poll: Option<u16>,
    idle: Option<u16>,
    locked: bool,
    icon_percent: bool,
    autostart: bool,
    saved_stages: Vec<(u16, u16)>,
    pending: bool,
    hide_tick: u32,
    /// How many of LOW_LEVELS have already been announced for the current battery.
    low_level: usize,
    scale: f32,
    theme: Theme,
    fonts: Fonts,
    icon: H,
    taskbar_msg: u32,
    backdrop: bool,
    // interaction
    hover: Hit,
    pressed: Hit,
    tracking: bool,
    thumb_r: Anim,
    knob_t: [Anim; 3],
    knob_w: [Anim; 3],
    knob_h: [Anim; 3],
    anim_running: bool,
    // show animation
    show_start: std::time::Instant,
    last_frame: std::time::Instant,
    show_t: f32,
    anchor: (i32, i32),
    grow_up: bool,
    slide: (i32, i32),
    expanded: bool,
    h_anim: Anim,
    toast: toast::Toast,
    view: View,
    // keyboard
    kdev_tx: Option<std::sync::mpsc::Sender<KCmd>>,
    kname: String,
    kbattery: Option<u8>,
    kcharging: bool,
    /// Receiver open and keyboard identified at least once this session.
    kconnected: bool,
    /// The keyboard itself answered on the last refresh.
    konline: bool,
    /// A keyboard was found once: show its tray icon even while it is switched off.
    kseen: bool,
    kicon_on: bool,
    kicon: H,
    kexpanded: bool,
    kauto: bool,
    kpower: bool,
    klow_level: usize,
    profiles: Vec<profiles::Profile>,
    /// Profile of the foreground program (or chosen by hand when automatic switching is off).
    kactive: usize,
    /// Profile the panel is editing.
    kedit: usize,
    /// Profile currently on the keyboard.
    kshown: usize,
    /// Last foreground program that is not ours nor the desktop.
    last_app: Option<String>,
}

static mut APP: *mut App = null_mut();
fn app() -> &'static mut App {
    unsafe { &mut *APP }
}

// ---------------------------------------------------------------- config

/// `%APPDATA%\LightGear\config.txt`
fn config_path() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    std::path::Path::new(&base).join(APP_NAME).join("config.txt")
}

/// Returns false on first run (no config yet).
fn load_config(a: &mut App) -> bool {
    let Ok(s) = std::fs::read_to_string(config_path()) else { return false };
    let mut profs = Vec::new();
    for line in s.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k.trim() {
            "kexpanded" => a.kexpanded = v.trim() == "1",
            "kauto" => a.kauto = v.trim() == "1",
            "kpower" => a.kpower = v.trim() == "1",
            "kicon" => a.kicon_on = v.trim() == "1",
            "kseen" => a.kseen = v.trim() == "1",
            "profile" => profs.extend(profiles::from_line(v)),

            "locked" => a.locked = v.trim() == "1",
            "expanded" => a.expanded = v.trim() == "1",
            "icon" => a.icon_percent = v.trim() == "percent",
            "stages" => {
                a.saved_stages = v
                    .split(',')
                    .filter_map(|p| {
                        let (x, y) = p.trim().split_once('x')?;
                        Some((x.parse().ok()?, y.parse().ok()?))
                    })
                    .collect()
            }
            _ => {}
        }
    }
    if !profs.is_empty() {
        a.profiles = profs;
    }
    true
}

pub(crate) fn save_config(a: &App) {
    if uninstall::done() {
        return;
    }
    let p = config_path();
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let stages: Vec<String> = a.saved_stages.iter().map(|(x, y)| format!("{x}x{y}")).collect();
    let _ = std::fs::write(
        p,
        format!(
            "locked={}\nexpanded={}\nicon={}\nstages={}\nkexpanded={}\nkauto={}\nkpower={}\nkicon={}\nkseen={}\n{}\n",
            a.locked as u8,
            a.expanded as u8,
            if a.icon_percent { "percent" } else { "glyph" },
            stages.join(","),
            a.kexpanded as u8,
            a.kauto as u8,
            a.kpower as u8,
            a.kicon_on as u8,
            a.kseen as u8,
            a.profiles.iter().map(profiles::to_line).collect::<Vec<_>>().join("\n"),
        ),
    );
}

// ---------------------------------------------------------------- autostart

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

fn autostart_enabled() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(APP_NAME).as_ptr(), 2, null_mut(), null_mut(), null_mut()) == 0 }
}

fn set_autostart(on: bool) {
    unsafe {
        if on {
            let mut buf = [0u16; 1024];
            let n = GetModuleFileNameW(0, buf.as_mut_ptr(), buf.len() as u32) as usize;
            let val = wide(&format!("\"{}\"", String::from_utf16_lossy(&buf[..n])));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(RUN_KEY).as_ptr(),
                wide(APP_NAME).as_ptr(),
                1,
                val.as_ptr() as _,
                (val.len() * 2) as u32,
            );
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(APP_NAME).as_ptr());
        }
    }
}

// ---------------------------------------------------------------- device logic

fn device_name(pid: u16) -> &'static str {
    match pid {
        0x00B8 | 0x00B9 => "Viper V3 HyperSpeed",
        _ => tx("Razer mouse", "Souris Razer"),
    }
}

impl App {
    fn send(&self, c: Cmd) {
        if let Some(tx) = &self.dev_tx {
            let _ = tx.send(c);
        }
    }

    /// Ask the device thread for fresh values; the UI keeps showing the last known ones.
    fn refresh(&mut self) {
        self.refresh_with(false);
    }

    fn refresh_with(&mut self, reconnect: bool) {
        self.send(Cmd::Refresh { locked: self.locked, saved: self.saved_stages.clone(), reconnect });
    }

    fn on_event(&mut self, ev: Event) {
        match ev {
            Event::Status(st) => {
                self.connected = st.pid.is_some();
                if let Some(pid) = st.pid {
                    self.name = device_name(pid).into();
                }
                self.online = st.battery.is_some();
                if let Some(b) = st.battery {
                    self.battery = Some(b);
                    self.charging = st.charging;
                    if let Some(d) = st.dpi {
                        if self.dpi_inflight == 0 && !self.pending && self.pressed != Hit::Slider {
                            self.dpi = d;
                        }
                    }
                }
                self.poll = if self.online { st.poll } else { None };
                self.idle = if self.online { st.idle } else { None };
                self.check_low_battery();
            }
            Event::Stages(st) => {
                self.saved_stages = st;
                save_config(self);
            }
            Event::DpiDone(ok) => {
                self.dpi_inflight = self.dpi_inflight.saturating_sub(1);
                if ok {
                    self.online = true;
                    if self.locked {
                        unsafe { SetTimer(self.hwnd, T_STAGE, 600, null()) };
                    }
                }
            }
            Event::Poll(hz) => self.poll = Some(hz),
            Event::Idle(secs) => self.idle = Some(secs),
            Event::Lost { gone } => {
                self.online = false;
                self.connected &= !gone;
                self.poll = None;
                self.idle = None;
            }
        }
        self.update_tray();
        self.redraw();
    }

    fn set_poll(&mut self, hz: u16) {
        self.poll = Some(hz); // optimistic; reverted to "unknown" if the write fails
        self.send(Cmd::SetPoll(hz));
        self.redraw();
    }

    fn set_idle(&mut self, minutes: u16) {
        self.idle = Some(minutes * 60);
        self.send(Cmd::SetIdle(minutes * 60));
        self.redraw();
    }

    /// One alert per threshold crossed (20, 10, 5 %), re-armed once a fresh battery reads
    /// above 25 %. Drawn by the app (always on top): Windows toasts are hidden by Do Not Disturb.
    fn check_low_battery(&mut self) {
        let Some(b) = self.battery else { return };
        if let Some(level) = low_level_crossed(&mut self.low_level, b, self.charging, self.online) {
            let (title, tail, color) = match level {
                1 => (tx("Low battery", "Batterie faible"), tx("Keep a spare battery at hand.", "Pense à prévoir une pile."), C_ORANGE),
                2 => (
                    tx("Very low battery", "Batterie très faible"),
                    tx("Change the battery soon.", "Pense à changer la pile bientôt."),
                    C_RED,
                ),
                _ => (tx("Battery almost empty", "Pile presque vide"), tx("Change the battery now.", "Change la pile maintenant."), C_RED),
            };
            let name = self.name.clone();
            self.toast_show(View::Mouse, &name, title, tail, b, color, level >= LOW_LEVELS.len());
        }
    }

    fn request_dpi(&mut self, v: u16) {
        let v = v.clamp(DPI_MIN, DPI_MAX);
        if v == self.dpi && !self.pending {
            return;
        }
        self.dpi = v;
        self.pending = true;
        unsafe { SetTimer(self.hwnd, T_APPLY, 40, null()) };
        self.redraw();
    }

    fn apply_dpi(&mut self) {
        unsafe { KillTimer(self.hwnd, T_APPLY) };
        if !self.pending {
            return;
        }
        self.pending = false;
        if self.dev_tx.is_some() {
            self.dpi_inflight += 1;
            self.send(Cmd::SetDpi(self.dpi));
        }
        self.update_tray();
    }

    fn apply_locked_stage(&mut self) {
        unsafe { KillTimer(self.hwnd, T_STAGE) };
        if self.locked {
            self.send(Cmd::LockStage(self.dpi));
        }
    }

    fn set_locked(&mut self, on: bool) {
        self.locked = on;
        self.send(Cmd::SetLocked { on, dpi: self.dpi, saved: self.saved_stages.clone() });
        save_config(self);
    }

    fn toggle(&mut self, i: usize) {
        if self.view == View::Kbd {
            self.k_toggle(i);
            self.sync_anim_targets();
            self.redraw();
            return;
        }
        match i {
            0 => self.set_locked(!self.locked),
            1 => {
                self.icon_percent = !self.icon_percent;
                save_config(self);
                self.update_tray();
            }
            _ => {
                self.autostart = !self.autostart;
                set_autostart(self.autostart);
            }
        }
        self.sync_anim_targets();
        self.redraw();
    }

    fn toggle_state(&self, i: usize) -> bool {
        if self.view == View::Kbd {
            return self.k_toggle_state(i);
        }
        [self.locked, self.icon_percent, self.autostart][i]
    }

    // ------------------------------------------------------------ tray

    fn nid(&self) -> NOTIFYICONDATAW {
        self.nid_for(1)
    }

    /// Tray icon 1 = mouse, 2 = keyboard.
    fn nid_for(&self, id: u32) -> NOTIFYICONDATAW {
        let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = self.hwnd;
        n.uID = id;
        n.uFlags = NIF_GUID;
        n.guidItem = TRAY_GUIDS[(id as usize - 1).min(1)];
        n
    }

    /// Add icon `id`, replacing a stale one left by a previous instance.
    fn tray_add_one(&self, id: u32) {
        let mut n = self.nid_for(id);
        unsafe { Shell_NotifyIconW(NIM_DELETE, &n) };
        n.uFlags |= NIF_MESSAGE | NIF_TIP | if id == 1 { NIF_ICON } else { 0 };
        n.uCallbackMessage = if id == 1 { WM_TRAY } else { WM_TRAY_K };
        n.hIcon = if id == 1 { self.icon } else { 0 };
        unsafe { Shell_NotifyIconW(NIM_ADD, &n) };
    }

    fn tray_add(&mut self) {
        self.tray_add_one(1);
        if self.kicon_on && self.kseen {
            self.tray_add_one(2);
        }
        self.update_tray();
    }

    /// Add or remove the keyboard icon after a settings change.
    pub(crate) fn tray_sync_icons(&mut self) {
        unsafe {
            let n = self.nid_for(2);
            Shell_NotifyIconW(NIM_DELETE, &n);
        }
        if self.kicon_on && self.kseen {
            self.tray_add_one(2);
        }
        self.update_tray();
    }

    fn update_kbd_tray(&mut self) {
        if !(self.kicon_on && self.kseen) {
            return;
        }
        let n = unsafe { GetSystemMetrics(SM_CXSMICON) };
        let new_icon = if self.icon_percent {
            let (text, color) = match (self.kbattery, self.konline) {
                (None, _) => ("–".to_string(), C_OFF),
                (Some(b), false) => (b.to_string(), C_OFF),
                (Some(b), true) => (b.to_string(), battery_color(b, self.kcharging)),
            };
            make_icon(n, &render_percent_icon(n, &text, color))
        } else {
            let low = matches!(self.kbattery, Some(b) if b <= 15 && !self.kcharging);
            make_icon(n, &render_glyph_icon(n, G_KEYBOARD, self.theme.light, !self.konline, low))
        };
        let mut nd = self.nid_for(2);
        nd.uFlags |= NIF_ICON | NIF_TIP;
        nd.hIcon = new_icon;
        let tip =
            format!("{}\n{}\nProfil : {}", self.kname, self.kstatus_line(), self.profiles[self.kshown.min(self.profiles.len() - 1)].name);
        copy_wstr(&mut nd.szTip, &tip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nd);
            if self.kicon != 0 {
                DestroyIcon(self.kicon);
            }
        }
        self.kicon = new_icon;
    }

    fn kstatus_line(&self) -> String {
        match (self.kbattery, self.konline, self.kconnected) {
            (_, _, false) => tx("Keyboard not found", "Clavier introuvable").to_string(),
            (Some(b), true, _) => battery_line(b, if self.kcharging { tx(" (charging)", " (en charge)") } else { "" }),
            (Some(b), false, _) => battery_line(b, tx(" (off)", " (éteint)")),
            (None, _, _) => tx("Off", "Éteint").to_string(),
        }
    }

    fn update_tray(&mut self) {
        let n = unsafe { GetSystemMetrics(SM_CXSMICON) };
        let new_icon = if self.icon_percent {
            let (text, color) = match (self.battery, self.online) {
                (None, _) => ("–".to_string(), C_OFF),
                (Some(b), false) => (b.to_string(), C_OFF),
                (Some(b), true) => (b.to_string(), battery_color(b, self.charging)),
            };
            make_icon(n, &render_percent_icon(n, &text, color))
        } else {
            let low = matches!(self.battery, Some(b) if b <= 15 && !self.charging);
            make_icon(n, &render_glyph_icon(n, G_MOUSE, self.theme.light, !self.online, low))
        };
        let mut nd = self.nid();
        nd.uFlags |= NIF_ICON | NIF_TIP;
        nd.hIcon = new_icon;
        let tip = format!("{}\n{}\n{}{}", self.name, self.status_line(), tx("DPI: ", "DPI : "), self.dpi);
        copy_wstr(&mut nd.szTip, &tip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nd);
            if self.icon != 0 {
                DestroyIcon(self.icon);
            }
        }
        self.icon = new_icon;
        self.update_kbd_tray();
    }

    fn status_line(&self) -> String {
        match (self.battery, self.online, self.connected) {
            (_, _, false) => tx("Mouse not found", "Souris introuvable").to_string(),
            (Some(b), true, _) => battery_line(b, if self.charging { tx(" (charging)", " (en charge)") } else { "" }),
            (Some(b), false, _) => battery_line(b, tx(" (asleep)", " (veille)")),
            (None, _, _) => tx("Asleep", "En veille").to_string(),
        }
    }

    fn redraw(&self) {
        unsafe { InvalidateRect(self.hwnd, null(), 0) };
    }

    fn px(&self, v: f32) -> i32 {
        (v * self.scale).round() as i32
    }

    // ------------------------------------------------------------ animation

    fn sync_anim_targets(&mut self) {
        self.thumb_r.target = match (self.pressed, self.hover) {
            (Hit::Slider, _) => 5.0,
            (_, Hit::Slider) => 7.0,
            _ => 6.0,
        };
        for i in 0..3 {
            self.knob_t[i].target = if self.toggle_state(i) { 1.0 } else { 0.0 };
            let (w, h) = match (self.pressed, self.hover) {
                (Hit::Toggle(j), _) if j == i => (17.0, 14.0),
                (_, Hit::Toggle(j)) if j == i => (14.0, 14.0),
                _ => (12.0, 12.0),
            };
            self.knob_w[i].target = w;
            self.knob_h[i].target = h;
        }
        self.kick_anim();
    }

    /// Frames are driven by the message loop, one per display refresh (see `main`).
    fn kick_anim(&mut self) {
        if !self.anim_running {
            self.anim_running = true;
            self.last_frame = std::time::Instant::now();
        }
    }

    /// Position/size the flyout from its taskbar anchor, current height and entrance slide.
    fn place(&self) {
        let k = (1.0 - self.show_t).powi(3);
        let (w, h) = (self.px(W), self.px(self.h_anim.cur));
        let x = self.anchor.0 + (self.slide.0 as f32 * k) as i32;
        let y = if self.grow_up { self.anchor.1 - h } else { self.anchor.1 } + (self.slide.1 as f32 * k) as i32;
        unsafe { SetWindowPos(self.hwnd, 0, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    fn is_expanded(&self) -> bool {
        if self.view == View::Kbd {
            self.kexpanded
        } else {
            self.expanded
        }
    }

    fn h_expanded(&self) -> f32 {
        if self.view == View::Kbd {
            kbd_ui::H_K_EXPANDED
        } else {
            H_EXPANDED
        }
    }

    fn toggle_expanded(&mut self) {
        if self.view == View::Kbd {
            self.kexpanded = !self.kexpanded;
        } else {
            self.expanded = !self.expanded;
        }
        self.h_anim.target = if self.is_expanded() { self.h_expanded() } else { H_COLLAPSED };
        save_config(self);
        self.kick_anim();
    }

    fn anim_tick(&mut self) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;
        // Same easing as the original 38 %-per-64 Hz-frame curve, at any frame rate.
        let k = 1.0 - 0.62f32.powf(dt / 0.015625);
        let mut busy = self.thumb_r.step(k);
        for i in 0..3 {
            busy |= self.knob_t[i].step(k);
            busy |= self.knob_w[i].step(k);
            busy |= self.knob_h[i].step(k);
        }
        let resizing = self.h_anim.step(k);
        busy |= resizing;
        let sliding = self.show_t < 1.0;
        if sliding {
            self.show_t = (now.duration_since(self.show_start).as_secs_f32() / 0.22).min(1.0);
            busy |= self.show_t < 1.0;
        }
        if sliding || resizing {
            self.place();
        }
        self.redraw();
        self.anim_running = busy;
    }
}

// ---------------------------------------------------------------- tray icons

const fn argb(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}
const C_ACCENT: u32 = argb(68, 214, 44);
pub(crate) const C_ORANGE: u32 = argb(255, 170, 0);
pub(crate) const C_RED: u32 = argb(240, 70, 60);
const C_CHARGE: u32 = argb(80, 180, 255);
const C_OFF: u32 = argb(140, 140, 140);

fn battery_color(b: u8, charging: bool) -> u32 {
    if charging {
        C_CHARGE
    } else if b <= 15 {
        C_RED
    } else if b <= 35 {
        C_ORANGE
    } else {
        C_ACCENT
    }
}

/// Grayscale coverage mask of `text` drawn with GDI (white on black) in a `size`² buffer.
fn gdi_text_mask(size: i32, rect: RECT, text: &str, face: &str, height: i32, width: i32, weight: i32) -> Vec<u8> {
    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = 40;
        bmi.bmiHeader.biWidth = size;
        bmi.bmiHeader.biHeight = -size;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(0);
        let mut bits: *mut std::ffi::c_void = null_mut();
        let dib = CreateDIBSection(dc, &bmi, 0, &mut bits, 0, 0);
        let old = SelectObject(dc, dib);
        let font = CreateFontW(-height, width, 0, 0, weight, 0, 0, 0, 1, 0, 0, 4, 0, wide(face).as_ptr());
        let oldf = SelectObject(dc, font);
        SetTextColor(dc, 0xFFFFFF);
        SetBkMode(dc, 1);
        let mut r = rect;
        let t = wide(text);
        DrawTextW(dc, t.as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP);
        GdiFlush();
        let px = std::slice::from_raw_parts(bits as *const u32, (size * size) as usize);
        let out = px.iter().map(|p| ((p >> 8) & 0xFF) as u8).collect();
        SelectObject(dc, oldf);
        DeleteObject(font);
        SelectObject(dc, old);
        DeleteObject(dib);
        DeleteDC(dc);
        out
    }
}

/// Monochrome mouse glyph, white on dark taskbar / black on light, like system tray icons.
fn render_glyph_icon(n: i32, glyph: &str, light: bool, dim: bool, low: bool) -> Vec<u32> {
    // Draw with a margin, then center the actual ink so every icon size is crisp and centered.
    let big = n * 3;
    let m = gdi_text_mask(big, RECT { left: n, top: n, right: 2 * n, bottom: 2 * n }, glyph, "Segoe Fluent Icons", n, 0, 400);
    let (mut x0, mut y0, mut x1, mut y1) = (big, big, -1, -1);
    for y in 0..big {
        for x in 0..big {
            if m[(y * big + x) as usize] > 8 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    let rgb = if light { 0x1A_1A1A } else { 0xFF_FFFF };
    let k = if dim { 0.5 } else { 1.0 };
    let mut buf = vec![0u32; (n * n) as usize];
    if x1 >= 0 {
        let ox = (x0 + x1 + 1 - n) / 2;
        let oy = (y0 + y1 + 1 - n) / 2;
        for y in 0..n {
            for x in 0..n {
                let (sx, sy) = (x + ox, y + oy);
                if sx >= 0 && sy >= 0 && sx < big && sy < big {
                    let a = (m[(sy * big + sx) as usize] as f32 * k) as u32;
                    buf[(y * n + x) as usize] = (a << 24) | rgb;
                }
            }
        }
    }
    if low {
        unsafe {
            let mut c = Canvas::new(buf.as_mut_ptr() as *mut u8, n, n, false, 1.0);
            let nf = n as f32;
            let r = nf * 0.2;
            let (cx, cy) = (nf * 0.72, nf - r - nf * 0.06);
            c.clear_circle(cx, cy, r + nf * 0.09);
            c.fill_circle(cx, cy, r, if light { 0xFFC4_2B1C } else { 0xFFFF_6B5E });
        }
    }
    buf
}

/// Colored battery percentage (condensed bold digits).
fn render_percent_icon(n: i32, text: &str, color: u32) -> Vec<u32> {
    let (em, wd) = if text.chars().count() <= 2 { (1.08, 0.44) } else { (0.92, 0.29) };
    let m = gdi_text_mask(
        n,
        RECT { left: -4, top: 0, right: n + 4, bottom: n },
        text,
        "Segoe UI",
        (n as f32 * em).round() as i32,
        (n as f32 * wd).round() as i32,
        700,
    );
    m.iter().map(|&a| ((a as u32) << 24) | (color & 0x00FF_FFFF)).collect()
}

fn make_icon(n: i32, pixels: &[u32]) -> H {
    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = 40;
        bmi.bmiHeader.biWidth = n;
        bmi.bmiHeader.biHeight = -n;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits: *mut std::ffi::c_void = null_mut();
        let color_bmp = CreateDIBSection(0, &bmi, 0, &mut bits, 0, 0);
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, pixels.len());
        let mask_bits = vec![0u8; (((n + 15) / 16) * 2 * n) as usize];
        let mask = CreateBitmap(n, n, 1, 1, mask_bits.as_ptr() as _);
        let ii = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color_bmp };
        let icon = CreateIconIndirect(&ii);
        DeleteObject(mask);
        DeleteObject(color_bmp);
        icon
    }
}

// ---------------------------------------------------------------- flyout drawing

fn thumb_x(dpi: u16) -> f32 {
    let t = (dpi - DPI_MIN) as f32 / (DPI_MAX - DPI_MIN) as f32;
    SL_X0 + 10.0 + t * (SL_X1 - SL_X0 - 20.0)
}

fn dpi_from_x(lx: f32) -> u16 {
    let t = ((lx - SL_X0 - 10.0) / (SL_X1 - SL_X0 - 20.0)).clamp(0.0, 1.0);
    let steps = ((DPI_MAX - DPI_MIN) / DPI_STEP) as f32;
    DPI_MIN + (t * steps).round() as u16 * DPI_STEP
}

fn preset_rect(i: usize) -> (f32, f32, f32, f32) {
    let gap = 6.0;
    let n = PRESETS.len() as f32;
    let w = (W - 2.0 * PADX - gap * (n - 1.0)) / n;
    (PADX + i as f32 * (w + gap), PRESET_Y, w, PRESET_H)
}

/// Button `i` of `n` in settings row `row` (0 = polling, 1 = sleep), right of the row label.
fn setting_rect(row: usize, i: usize, n: usize) -> (f32, f32, f32, f32) {
    let gap = 6.0;
    let w = (W - PADX - SETTING_X0 - gap * (n as f32 - 1.0)) / n as f32;
    let y = SETTING_Y0 + row as f32 * (SETTING_H + SETTING_GAP);
    (SETTING_X0 + i as f32 * (w + gap), y, w, SETTING_H)
}

/// WinUI-style button; `sel` draws it as the accent (checked) state.
pub(crate) fn draw_button(a: &App, c: &mut Canvas, r: (f32, f32, f32, f32), label: &str, sel: bool, me: Hit, enabled: bool) {
    let t = &a.theme;
    let (x, y, w, h) = r;
    let hov = enabled && a.hover == me;
    let prs = hov && a.pressed == me;
    let (bg, fg) = if sel {
        (
            if prs {
                t.accent_press
            } else if hov {
                t.accent_hover
            } else {
                t.accent
            },
            t.on_accent,
        )
    } else if !enabled {
        (t.fill, t.text3)
    } else {
        (
            if prs {
                t.fill_press
            } else if hov {
                t.fill_hover
            } else {
                t.fill
            },
            if prs { t.text2 } else { t.text1 },
        )
    };
    c.fill_round(x, y, w, h, 4.0, bg);
    if !sel {
        c.stroke_round(x, y, w, h, 4.0, 1.0, t.stroke);
    }
    c.text(label, x, y, w, h, &a.fonts.body, fg, CENTER);
}

fn toggle_row_y(i: usize) -> f32 {
    TOGGLE_Y0 + i as f32 * TOGGLE_H
}

fn hit_test(a: &App, lx: f32, ly: f32) -> Hit {
    if ly < 0.0 || !(0.0..W).contains(&lx) || ly >= a.h_anim.cur {
        return Hit::None;
    }
    let (cx, cy, cs) = CHEVRON;
    if lx >= cx && lx < cx + cs && ly >= cy && ly < cy + cs {
        return Hit::Chevron;
    }
    if ly < HEADER_H || !a.is_expanded() {
        return Hit::None;
    }
    if a.view == View::Kbd {
        return kbd_ui::hit_test(a, lx, ly);
    }
    if (SLIDER_CY - 16.0..=SLIDER_CY + 16.0).contains(&ly) && (SL_X0 - 4.0..=SL_X1 + 4.0).contains(&lx) {
        return Hit::Slider;
    }
    for i in 0..PRESETS.len() {
        let (x, y, w, h) = preset_rect(i);
        if lx >= x && lx < x + w && ly >= y && ly < y + h {
            return Hit::Preset(i);
        }
    }
    for (row, n, known) in [(0, POLL_RATES.len(), a.poll.is_some()), (1, IDLE_MIN.len(), a.idle.is_some())] {
        if !known {
            continue;
        }
        for i in 0..n {
            let (x, y, w, h) = setting_rect(row, i, n);
            if lx >= x && lx < x + w && ly >= y && ly < y + h {
                return if row == 0 { Hit::Poll(i) } else { Hit::Idle(i) };
            }
        }
    }
    for i in 0..3 {
        let y = toggle_row_y(i);
        if ly >= y && ly < y + TOGGLE_H && (PADX - 8.0..W - PADX + 8.0).contains(&lx) {
            return Hit::Toggle(i);
        }
    }
    Hit::None
}

fn draw(a: &App, c: &mut Canvas) {
    let t = &a.theme;
    let f = &a.fonts;

    // Header: "Name · 35 %" · expand chevron (always visible)
    let (cx, cy0, cs) = CHEVRON;
    if a.hover == Hit::Chevron {
        c.fill_round(cx, cy0, cs, cs, 4.0, if a.pressed == Hit::Chevron { t.subtle_press } else { t.subtle_hover });
    }
    c.text(if a.is_expanded() { G_CHEV_DOWN } else { G_CHEV_UP }, cx, cy0, cs, cs, &f.icon_small, t.text1, CENTER);
    let (name, battery, present, online, charging) = if a.view == View::Kbd {
        (&a.kname, a.kbattery, a.kconnected || a.konline, a.konline, a.kcharging)
    } else {
        (&a.name, a.battery, a.connected || a.online, a.online, a.charging)
    };
    let nw = c.measure(name, &f.strong).min(cx - PADX - 110.0);
    c.text(name, PADX, 0.0, nw + 1.0, HEADER_H, &f.strong, t.text1, NEAR);
    let x = PADX + nw;
    // Typographic measuring drops spaces, so the dot gets a fixed centred slot.
    let dw = 18.0;
    c.text("·", x, 0.0, dw, HEADER_H, &f.body, t.text3, CENTER);
    match (present, battery) {
        // Dimmed when the device is asleep / switched off / out of range.
        (true, Some(b)) => {
            let txt = pct(b);
            c.text(&txt, x + dw, 0.0, 60.0, HEADER_H, &f.body, if online { t.text2 } else { t.text3 }, NEAR);
            if charging {
                let tw = c.measure(&txt, &f.body);
                c.text(tx("· charging", "· en charge"), x + dw + tw + 6.0, 0.0, 90.0, HEADER_H, &f.body, t.text3, NEAR);
            }
        }
        // Not found (or no reading yet): crossed-out battery instead of text.
        _ => c.text(G_BATTERY_UNKNOWN, x + dw, 0.0, 18.0, HEADER_H, &f.icon_small, t.text3, CENTER),
    }
    if !a.is_expanded() && a.h_anim.cur <= H_COLLAPSED + 0.5 {
        return;
    }
    if a.view == View::Kbd {
        kbd_ui::draw(a, c);
        for i in 0..2 {
            draw_toggle(a, c, kbd_ui::toggle_y(i), tr(kbd_ui::K_TOGGLE_LABELS[i]), i);
        }
        return;
    }

    // Slider row (like the Quick Settings volume slider)
    let cy = SLIDER_CY;
    c.fill_round(SL_X0, cy - 2.0, SL_X1 - SL_X0, 4.0, 2.0, t.strong);
    let tx = thumb_x(a.dpi);
    c.fill_round(SL_X0, cy - 2.0, tx - SL_X0, 4.0, 2.0, t.accent);
    c.fill_circle(tx, cy, 10.0, t.thumb);
    c.stroke_circle(tx, cy, 10.0, 1.0, t.stroke);
    c.fill_circle(tx, cy, a.thumb_r.cur, t.accent);
    c.text(&a.dpi.to_string(), SL_X1 + 4.0, cy - 12.0, W - PADX - SL_X1 - 4.0, 24.0, &f.body, t.text1, FAR);

    // Preset buttons
    for (i, p) in PRESETS.iter().enumerate() {
        draw_button(a, c, preset_rect(i), &p.to_string(), *p == a.dpi, Hit::Preset(i), true);
    }

    // Polling rate / sleep delay rows (stored on the mouse; greyed while it is unreachable)
    for row in 0..2 {
        let y = SETTING_Y0 + row as f32 * (SETTING_H + SETTING_GAP);
        let known = if row == 0 { a.poll.is_some() } else { a.idle.is_some() };
        c.text(tr(SETTING_LABELS[row]), PADX, y, SETTING_X0 - PADX, SETTING_H, &f.body, if known { t.text1 } else { t.text3 }, NEAR);
        if row == 0 {
            for (i, r) in POLL_RATES.iter().enumerate() {
                let rect = setting_rect(0, i, POLL_RATES.len());
                draw_button(a, c, rect, &r.to_string(), a.poll == Some(*r), Hit::Poll(i), known);
            }
        } else {
            for (i, m) in IDLE_MIN.iter().enumerate() {
                let rect = setting_rect(1, i, IDLE_MIN.len());
                draw_button(a, c, rect, &m.to_string(), a.idle == Some(m * 60), Hit::Idle(i), known);
            }
        }
    }

    // Toggle rows (WinUI ToggleSwitch)
    for i in 0..3 {
        draw_toggle(a, c, toggle_row_y(i), tr(TOGGLE_LABELS[i]), i);
    }
}

fn draw_toggle(a: &App, c: &mut Canvas, y: f32, label: &str, i: usize) {
    let t = &a.theme;
    {
        let mid = y + TOGGLE_H / 2.0;
        let hov = a.hover == Hit::Toggle(i);
        let on = a.toggle_state(i);
        c.text(label, PADX, y, 260.0, TOGGLE_H, &a.fonts.body, t.text1, NEAR);
        let (sx, sy) = (W - PADX - 40.0, mid - 10.0);
        if on {
            c.fill_round(sx, sy, 40.0, 20.0, 10.0, if hov { t.accent_hover } else { t.accent });
        } else {
            c.fill_round(sx, sy, 40.0, 20.0, 10.0, if hov { t.fill_hover } else { t.toggle_off });
            c.stroke_round(sx, sy, 40.0, 20.0, 10.0, 1.0, t.strong);
        }
        let k = a.knob_t[i].cur;
        let (kw, kh) = (a.knob_w[i].cur, a.knob_h[i].cur);
        let kx = sx + 10.0 + k * 20.0;
        let left = (kx - kw / 2.0).clamp(sx + 3.0, sx + 37.0 - kw);
        let kc = if on { t.on_accent } else { t.text2 };
        c.fill_round(left, mid - kh / 2.0, kw, kh, kh / 2.0, kc);
    }
}

/// Renders the flyout into a premultiplied BGRA buffer.
fn render(a: &App, solid: bool) -> (i32, i32, Vec<u32>) {
    let (w, h) = (a.px(W), a.px(a.h_anim.cur));
    let mut buf = vec![0u32; (w * h) as usize];
    unsafe {
        let mut c = Canvas::new(buf.as_mut_ptr() as *mut u8, w, h, true, a.scale);
        c.clear(if solid { a.theme.solid_bg } else { 0 });
        c.alpha = 1.0 - (1.0 - a.show_t).powi(2);
        draw(a, &mut c);
    }
    (w, h, buf)
}

unsafe fn paint(a: &App, hdc: H) {
    let (w, h, buf) = render(a, !a.backdrop);
    blit(hdc, w, h, &buf);
}

/// Copy a premultiplied BGRA buffer to a window DC.
unsafe fn blit(hdc: H, w: i32, h: i32, buf: &[u32]) {
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = 40;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    let dc = CreateCompatibleDC(hdc);
    let mut bits: *mut std::ffi::c_void = null_mut();
    let dib = CreateDIBSection(dc, &bmi, 0, &mut bits, 0, 0);
    std::ptr::copy_nonoverlapping(buf.as_ptr(), bits as *mut u32, buf.len());
    let ob = SelectObject(dc, dib);
    BitBlt(hdc, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    SelectObject(dc, ob);
    DeleteObject(dib);
    DeleteDC(dc);
}

// ---------------------------------------------------------------- window behaviour

/// Dark/light frame, rounded corners and acrylic backdrop; false if acrylic is unavailable.
fn apply_backdrop(hwnd: H, light: bool) -> bool {
    unsafe {
        let dark: u32 = (!light) as u32;
        DwmSetWindowAttribute(hwnd, 20, &dark as *const u32 as _, 4);
        let round: u32 = 2;
        DwmSetWindowAttribute(hwnd, 33, &round as *const u32 as _, 4);
        let m = MARGINS { l: -1, r: -1, t: -1, b: -1 };
        DwmExtendFrameIntoClientArea(hwnd, &m);
        let acrylic: u32 = 3; // DWMSBT_TRANSIENTWINDOW
        DwmSetWindowAttribute(hwnd, 38, &acrylic as *const u32 as _, 4) == 0
    }
}

fn apply_window_theme(a: &mut App) {
    a.backdrop = apply_backdrop(a.hwnd, a.theme.light);
    a.toast_apply_theme();
}

fn reload_theme(a: &mut App) {
    a.theme = Theme::load();
    apply_window_theme(a);
    a.update_tray();
    a.redraw();
}

fn show_popup(a: &mut App) {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, 2);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let wa = mi.rcWork;
        let (w, m) = (a.px(W), a.px(12.0));
        // Anchor next to the taskbar, sliding in from its side, like system flyouts.
        let (x, grow_up, ay, slide) = if pt.x < wa.left {
            (wa.left + m, true, wa.bottom - m, (-m * 2, 0))
        } else if pt.x >= wa.right {
            (wa.right - w - m, true, wa.bottom - m, (m * 2, 0))
        } else if pt.y < wa.top {
            (wa.right - w - m, false, wa.top + m, (0, -m * 2))
        } else {
            (wa.right - w - m, true, wa.bottom - m, (0, m * 2))
        };
        a.anchor = (x, ay);
        a.grow_up = grow_up;
        a.slide = slide;
        a.h_anim = Anim::new(if a.is_expanded() { a.h_expanded() } else { H_COLLAPSED });
        a.hover = Hit::None;
        a.pressed = Hit::None;
        a.autostart = autostart_enabled();
        a.refresh();
        a.kbd_send(KCmd::Refresh);
        if a.view == View::Kbd {
            a.kedit = a.kactive;
        }
        a.show_t = 0.0;
        a.show_start = std::time::Instant::now();
        for i in 0..3 {
            a.knob_t[i] = Anim::new(if a.toggle_state(i) { 1.0 } else { 0.0 });
        }
        a.place();
        SetWindowPos(a.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        SetForegroundWindow(a.hwnd);
        a.sync_anim_targets();
    }
}

fn hide_popup(a: &mut App) {
    unsafe {
        if IsWindowVisible(a.hwnd) != 0 {
            ShowWindow(a.hwnd, 0);
            a.hide_tick = GetTickCount();
        }
        if a.pressed != Hit::None {
            ReleaseCapture();
        }
    }
    a.pressed = Hit::None;
    a.hover = Hit::None;
    a.apply_dpi();
    a.kbd_popup_closed();
}

const ID_LOCK: usize = 10;
const ID_AUTOSTART: usize = 11;
const ID_REFRESH: usize = 12;
const ID_UNINSTALL: usize = 16;
/// Low-battery notification thresholds (%), most lenient first.
const LOW_LEVELS: [u8; 3] = [20, 10, 5];
const LOW_REARM: u8 = 25;

/// Newly crossed low-battery level (1..=3), updating `seen`.
pub(crate) fn low_level_crossed(seen: &mut usize, b: u8, charging: bool, online: bool) -> Option<usize> {
    if charging || b > LOW_REARM {
        *seen = 0;
        return None;
    }
    let level = LOW_LEVELS.iter().filter(|&&t| b <= t).count();
    (online && level > *seen).then(|| {
        *seen = level;
        level
    })
}

/// Alert texts for a rechargeable device.
pub(crate) fn low_texts(level: usize) -> (&'static str, &'static str, u32) {
    match level {
        1 => (tx("Low battery", "Batterie faible"), tx("Remember to charge it.", "Pense à le recharger."), C_ORANGE),
        2 => (tx("Very low battery", "Batterie très faible"), tx("Charge it soon.", "Pense à le recharger bientôt."), C_RED),
        _ => (tx("Battery almost empty", "Batterie presque vide"), tx("Charge it now.", "Pense à le recharger maintenant."), C_RED),
    }
}

/// "Battery: 35% (charging)".
fn battery_line(b: u8, tail: &str) -> String {
    format!("{}{}{}", tx("Battery: ", "Batterie : "), pct(b), tail)
}
const ID_QUIT: usize = 13;
const ID_ICON: usize = 14;
const ID_KICON: usize = 15;
const ID_PRESET: usize = 100;
const ID_POLL: usize = 200;
const ID_IDLE: usize = 300;

/// Submenu of radio items; `cur` is the index to bullet, if known.
unsafe fn radio_submenu(parent: H, title: &str, base: usize, labels: &[String], cur: Option<usize>, enabled: bool) {
    let sub = CreatePopupMenu();
    for (i, l) in labels.iter().enumerate() {
        AppendMenuW(sub, if enabled { 0 } else { MF_GRAYED }, base + i, wide(l).as_ptr());
    }
    if let Some(c) = cur {
        CheckMenuRadioItem(sub, base as u32, (base + labels.len() - 1) as u32, (base + c) as u32, 0);
    }
    AppendMenuW(parent, MF_POPUP | if enabled { 0 } else { MF_GRAYED }, sub as usize, wide(title).as_ptr());
}

/// Native Win32 menu (dark/light handled by Windows once the app opts in).
fn show_menu(hwnd: H, at: Option<POINT>, full: bool) {
    let a = app();
    unsafe {
        let m = CreatePopupMenu();
        if full {
            AppendMenuW(m, MF_GRAYED, 0, wide(&format!("{} — {}", a.name, a.status_line())).as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            for (i, p) in PRESETS.iter().enumerate() {
                let f = if *p == a.dpi { MF_CHECKED } else { 0 };
                AppendMenuW(m, f, ID_PRESET + i, wide(&format!("{} DPI", p)).as_ptr());
            }
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            // Last values read from the mouse (refreshed on open / every minute).
            let (poll, idle) = if a.online { (a.poll, a.idle) } else { (None, None) };
            let on = poll.is_some();
            let labels: Vec<String> = POLL_RATES.iter().map(|r| format!("{} Hz", r)).collect();
            radio_submenu(
                m,
                tx("Polling rate", "Fréquence d'interrogation"),
                ID_POLL,
                &labels,
                poll.and_then(|p| POLL_RATES.iter().position(|&r| r == p)),
                on,
            );
            let labels: Vec<String> = IDLE_MIN.iter().map(|n| format!("{} min", n)).collect();
            let cur = idle.map(|s| IDLE_MIN.iter().enumerate().min_by_key(|(_, &n)| (n as i32 * 60 - s as i32).abs()).unwrap().0);
            radio_submenu(m, tx("Sleep after", "Mise en veille après"), ID_IDLE, &labels, cur, idle.is_some());
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            AppendMenuW(m, if a.locked { MF_CHECKED } else { 0 }, ID_LOCK, wide(tr(TOGGLE_LABELS[0])).as_ptr());
            AppendMenuW(m, if a.icon_percent { MF_CHECKED } else { 0 }, ID_ICON, wide(tr(TOGGLE_LABELS[1])).as_ptr());
            if a.kseen {
                AppendMenuW(m, if a.kicon_on { MF_CHECKED } else { 0 }, ID_KICON, wide(tx("Keyboard icon", "Icône du clavier")).as_ptr());
            }
            AppendMenuW(m, if autostart_enabled() { MF_CHECKED } else { 0 }, ID_AUTOSTART, wide(tr(TOGGLE_LABELS[2])).as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, null());
        }
        AppendMenuW(m, 0, ID_REFRESH, wide(tx("Refresh", "Actualiser")).as_ptr());
        AppendMenuW(m, 0, ID_UNINSTALL, wide(tx("Uninstall…", "Désinstaller…")).as_ptr());
        AppendMenuW(m, 0, ID_QUIT, wide(tx("Quit", "Quitter")).as_ptr());
        let pt = at.unwrap_or_else(|| {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            p
        });
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null()) as usize;
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(m);
        let a = app();
        match cmd {
            ID_LOCK => {
                a.view = View::Mouse;
                a.toggle(0)
            }
            ID_ICON => {
                a.view = View::Mouse;
                a.toggle(1)
            }
            ID_KICON => {
                a.kicon_on = !a.kicon_on;
                save_config(a);
                a.tray_sync_icons();
            }
            ID_AUTOSTART => {
                a.view = View::Mouse;
                a.autostart = autostart_enabled();
                a.toggle(2);
            }
            ID_REFRESH => {
                a.refresh_with(true);
                a.kbd_send(KCmd::Refresh);
            }
            ID_UNINSTALL => uninstall::run(hwnd),
            ID_QUIT => {
                DestroyWindow(hwnd);
            }
            c if (ID_POLL..ID_POLL + POLL_RATES.len()).contains(&c) => a.set_poll(POLL_RATES[c - ID_POLL]),
            c if (ID_IDLE..ID_IDLE + IDLE_MIN.len()).contains(&c) => a.set_idle(IDLE_MIN[c - ID_IDLE]),
            c if (ID_PRESET..ID_PRESET + PRESETS.len()).contains(&c) => {
                a.request_dpi(PRESETS[c - ID_PRESET]);
                a.apply_dpi();
            }
            _ => {}
        }
    }
}

/// Opt into dark context menus when Windows is in dark mode (uxtheme SetPreferredAppMode).
fn enable_dark_menus() {
    unsafe {
        let ux = LoadLibraryW(wide("uxtheme.dll").as_ptr());
        if ux == 0 {
            return;
        }
        let set_mode = GetProcAddress(ux, 135);
        let flush = GetProcAddress(ux, 136);
        if !set_mode.is_null() {
            let f: extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
            f(1); // AllowDark: follow system
        }
        if !flush.is_null() {
            let f: extern "system" fn() = std::mem::transmute(flush);
            f();
        }
    }
}

unsafe extern "system" fn on_foreground_event(_hook: H, _ev: u32, hwnd: H, _obj: i32, _child: i32, _thread: u32, _time: u32) {
    if APP.is_null() {
        return;
    }
    let p = profiles::window_program(hwnd);
    app().on_foreground(p);
    app().update_tray();
}

fn lparam_xy(a: &App, lp: isize) -> (f32, f32) {
    let x = (lp & 0xFFFF) as i16 as f32;
    let y = ((lp >> 16) & 0xFFFF) as i16 as f32;
    (x / a.scale, y / a.scale)
}

unsafe extern "system" fn wndproc(hwnd: H, msg: u32, wp: usize, lp: isize) -> isize {
    if APP.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let a = app();
    match msg {
        WM_TRAY | WM_TRAY_K => {
            let _ = wp;
            let view = if msg == WM_TRAY_K { View::Kbd } else { View::Mouse };
            match lp as u32 {
                WM_LBUTTONUP => {
                    let visible = IsWindowVisible(hwnd) != 0;
                    if visible {
                        let same = a.view == view;
                        hide_popup(a);
                        if !same {
                            a.view = view;
                            show_popup(a);
                        }
                    } else if GetTickCount().wrapping_sub(a.hide_tick) > 300 || a.view != view {
                        a.view = view;
                        show_popup(a);
                    }
                }
                WM_RBUTTONUP => {
                    hide_popup(a);
                    if view == View::Kbd {
                        a.show_kbd_menu();
                    } else {
                        show_menu(hwnd, None, true);
                    }
                }
                _ => {}
            }
            0
        }
        WM_KDEV => {
            a.on_kevent(*Box::from_raw(lp as *mut KEvent));
            0
        }
        WM_DEV => {
            a.on_event(*Box::from_raw(lp as *mut Event));
            0
        }
        WM_TIMER => {
            match wp {
                T_POLL => {
                    a.refresh();
                    a.kbd_send(KCmd::Refresh);
                }
                T_APPLY => a.apply_dpi(),
                T_STAGE => a.apply_locked_stage(),
                T_QUIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_ACTIVATE => {
            if wp & 0xFFFF == 0 {
                hide_popup(a);
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            paint(a, dc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let (x, y) = lparam_xy(a, lp);
            if !a.tracking {
                let mut t = TRACKMOUSEEVENT { cbSize: 24, dwFlags: 2, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                a.tracking = true;
            }
            if a.pressed == Hit::Slider {
                a.request_dpi(dpi_from_x(x));
            }
            let h = if a.pressed == Hit::Slider { Hit::Slider } else { hit_test(a, x, y) };
            if h != a.hover {
                a.hover = h;
                a.sync_anim_targets();
                a.redraw();
            }
            0
        }
        WM_MOUSELEAVE => {
            a.tracking = false;
            if a.pressed == Hit::None {
                a.hover = Hit::None;
                a.sync_anim_targets();
                a.redraw();
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(a, lp);
            let h = hit_test(a, x, y);
            a.pressed = h;
            a.hover = h;
            if h != Hit::None {
                SetCapture(hwnd);
            }
            if h == Hit::Slider {
                a.request_dpi(dpi_from_x(x));
            }
            a.sync_anim_targets();
            a.redraw();
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_xy(a, lp);
            let p = a.pressed;
            a.pressed = Hit::None;
            ReleaseCapture();
            let h = hit_test(a, x, y);
            match p {
                Hit::Slider => a.apply_dpi(),
                Hit::Preset(i) if h == p => {
                    a.request_dpi(PRESETS[i]);
                    a.apply_dpi();
                }
                Hit::Toggle(i) if h == p => a.toggle(i),
                Hit::Poll(i) if h == p => a.set_poll(POLL_RATES[i]),
                Hit::Idle(i) if h == p => a.set_idle(IDLE_MIN[i]),
                Hit::Chevron if h == p => a.toggle_expanded(),
                Hit::KProfile if h == p => a.show_profile_menu(),
                Hit::KKind(i) if h == p => a.k_set_kind(i),
                Hit::KColor(i) if h == p => a.k_set_color(i),
                Hit::KSpeed(i) if h == p => a.k_set_speed(i),
                _ => {}
            }
            let a = app();
            a.hover = h;
            a.sync_anim_targets();
            a.redraw();
            0
        }
        WM_KEYDOWN => {
            match wp {
                0x1B => hide_popup(a),
                0x0D | 0x20 => a.toggle_expanded(),
                0x25..=0x28 if a.view == View::Kbd => {}
                0x25 | 0x28 => a.request_dpi(a.dpi.saturating_sub(DPI_STEP).max(DPI_MIN)),
                0x26 | 0x27 => a.request_dpi(a.dpi.saturating_add(DPI_STEP)),
                _ => {}
            }
            0
        }
        WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            reload_theme(a);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_DESTROY => {
            // Hand the lighting back to the keyboard's on-board effect.
            if let Some(tx) = &a.kdev_tx {
                let (ack, done) = std::sync::mpsc::channel();
                if tx.send(KCmd::Release(ack)).is_ok() {
                    let _ = done.recv_timeout(std::time::Duration::from_millis(800));
                }
            }
            let n = a.nid();
            Shell_NotifyIconW(NIM_DELETE, &n);
            let n = a.nid_for(2);
            Shell_NotifyIconW(NIM_DELETE, &n);
            PostQuitMessage(0);
            0
        }
        m if m == a.taskbar_msg => {
            a.tray_add();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---------------------------------------------------------------- debug dumps

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThread() -> isize;
    fn GetThreadTimes(t: isize, c: *mut u64, e: *mut u64, k: *mut u64, u: *mut u64) -> i32;
}

/// (wall ms, thread CPU ms) spent in `f`, averaged over `n` runs.
fn time<R>(n: u32, mut f: impl FnMut() -> R) -> (f64, f64) {
    let cpu = || unsafe {
        let (mut c, mut e, mut k, mut u) = (0, 0, 0, 0);
        GetThreadTimes(GetCurrentThread(), &mut c, &mut e, &mut k, &mut u);
        (k + u) as f64 / 10_000.0
    };
    let (w0, c0) = (std::time::Instant::now(), cpu());
    for _ in 0..n {
        std::hint::black_box(f());
    }
    (w0.elapsed().as_secs_f64() * 1000.0 / n as f64, (cpu() - c0) / n as f64)
}

/// `lightgear --dump-bench x`: timings of the hot paths.
fn bench(a: &mut App) {
    let mut out = String::new();
    let mut line = |name: &str, (w, c): (f64, f64)| {
        out.push_str(&format!(
            "{:<28} {:>8.2} ms  cpu {:>7.2} ms
",
            name, w, c
        ))
    };
    line("Theme::load", time(10, Theme::load));
    line(
        "Font x4",
        time(5, || {
            let s = a.scale;
            (
                Font::new(&["Segoe UI Variable Text", "Segoe UI"], 14.0 * s),
                Font::new(&["Segoe UI Variable Text Semibold", "Segoe UI Semibold", "Segoe UI"], 14.0 * s),
                Font::new(&["Segoe Fluent Icons", "Segoe MDL2 Assets"], 12.0 * s),
            )
        }),
    );
    let n = unsafe { GetSystemMetrics(SM_CXSMICON) };
    line("tray glyph icon", time(10, || make_icon(n, &render_glyph_icon(n, G_MOUSE, false, false, false))));
    line("tray percent icon", time(10, || make_icon(n, &render_percent_icon(n, "35", C_ACCENT))));
    line("razer::enumerate", time(3, razer::enumerate));
    line("razer::find_device", time(3, razer::find_device));
    a.battery = Some(35);
    a.online = true;
    a.poll = Some(1000);
    a.idle = Some(300);
    line("render flyout (expanded)", time(30, || render(a, true)));
    a.expanded = false;
    a.h_anim = Anim::new(H_COLLAPSED);
    line("render flyout (collapsed)", time(30, || render(a, true)));
    if let Ok(d) = razer::find_device() {
        line("cmd battery", time(10, || d.battery()));
        line("cmd charging", time(10, || d.charging()));
        line("cmd dpi", time(10, || d.dpi()));
        line("cmd poll_rate", time(10, || d.poll_rate()));
        line("cmd idle_time", time(10, || d.idle_time()));
        line("cmd dpi_stages", time(10, || d.dpi_stages()));
    }
    let _ = std::fs::write(std::env::args().nth(2).unwrap(), out);
}

fn write_bmp(path: &str, w: i32, h: i32, img: &[u32]) {
    let mut f = Vec::new();
    f.extend_from_slice(b"BM");
    f.extend_from_slice(&((54 + img.len() * 4) as u32).to_le_bytes());
    f.extend_from_slice(&[0; 4]);
    f.extend_from_slice(&54u32.to_le_bytes());
    f.extend_from_slice(&40u32.to_le_bytes());
    f.extend_from_slice(&w.to_le_bytes());
    f.extend_from_slice(&(-h).to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&32u16.to_le_bytes());
    f.extend_from_slice(&[0; 24]);
    for p in img {
        f.extend_from_slice(&(p | 0xFF00_0000).to_le_bytes());
    }
    let _ = std::fs::write(path, f);
}

/// `lightgear --dump-icons out.bmp`: enlarged preview of tray icons on dark & light taskbars.
fn dump_icons(path: &str) {
    let sizes = [16, 20, 24, 32];
    let zoom = 6;
    let cell = 34 * zoom;
    let samples = 7;
    let (w, h) = (cell * samples, cell * sizes.len() as i32 * 2);
    let mut img = vec![0u32; (w * h) as usize];
    for (row, &n) in sizes.iter().enumerate() {
        for (bi, bg) in [0x1C1C1Cu32, 0xEEEEEE].iter().enumerate() {
            let light = bi == 1;
            let icons: Vec<Vec<u32>> = vec![
                render_glyph_icon(n, G_MOUSE, light, false, false),
                render_glyph_icon(n, G_MOUSE, light, false, true),
                render_glyph_icon(n, G_MOUSE, light, true, false),
                render_percent_icon(n, "35", C_ORANGE),
                render_percent_icon(n, "87", C_ACCENT),
                render_percent_icon(n, "100", C_ACCENT),
                render_percent_icon(n, "–", C_OFF),
            ];
            let y0 = (row as i32 * 2 + bi as i32) * cell;
            for (col, px) in icons.iter().enumerate() {
                let x0 = col as i32 * cell;
                for y in 0..cell {
                    for x in 0..cell {
                        let (ix, iy) = (x / zoom, y / zoom);
                        let mut v = *bg;
                        if ix < n && iy < n {
                            let p = px[(iy * n + ix) as usize];
                            let a = p >> 24;
                            v = (0..3).fold(0, |acc, k| {
                                let s = (p >> (k * 8)) & 0xFF;
                                let d = (bg >> (k * 8)) & 0xFF;
                                acc | ((s * a + d * (255 - a)) / 255) << (k * 8)
                            });
                        }
                        img[((y0 + y) * w + x0 + x) as usize] = v;
                    }
                }
            }
        }
    }
    write_bmp(path, w, h, &img);
}

// ---------------------------------------------------------------- main

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dump = args.len() > 2 && args[1].starts_with("--dump");
    unsafe {
        i18n::init();
        gfx::startup();
        if dump && args[1] == "--dump-icons" {
            dump_icons(&args[2]);
            return;
        }
        CreateMutexW(null(), 1, wide("Local\\LightGear-single-instance").as_ptr());
        // `--test-notif <percent>`: show the low-battery notification for that level, then quit.
        let test_notif = args.get(1).is_some_and(|a| a == "--test-notif");
        if GetLastError() == 183 && !dump && !test_notif {
            return; // already running
        }
        SetProcessDpiAwarenessContext(-2); // system aware
        enable_dark_menus();
        let scale = GetDpiForSystem() as f32 / 96.0;
        let hinst = GetModuleHandleW(null());
        let cls = wide("LightGearWnd");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: wndproc,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: 0,
            hCursor: LoadCursorW(0, 32512),
            hbrBackground: 0,
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: 0,
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            cls.as_ptr(),
            wide(APP_NAME).as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            0,
            0,
            hinst,
            null_mut(),
        );
        let px = |v: f32| v * scale;
        let mut a = Box::new(App {
            hwnd,
            dev_tx: None,
            connected: false,
            dpi_inflight: 0,
            name: tx("Razer mouse", "Souris Razer").into(),
            battery: None,
            charging: false,
            online: false,
            dpi: 800,
            poll: None,
            idle: None,
            locked: false,
            icon_percent: false,
            autostart: autostart_enabled(),
            saved_stages: Vec::new(),
            pending: false,
            hide_tick: 0,
            low_level: 0,
            scale,
            theme: Theme::load(),
            fonts: Fonts {
                body: Font::new(&["Segoe UI Variable Text", "Segoe UI"], px(14.0)),
                strong: Font::new(&["Segoe UI Variable Text Semibold", "Segoe UI Semibold", "Segoe UI"], px(14.0)),
                icon_small: Font::new(&["Segoe Fluent Icons", "Segoe MDL2 Assets"], px(12.0)),
                icon_large: Font::new(&["Segoe Fluent Icons", "Segoe MDL2 Assets"], px(28.0)),
                caption: Font::new(&["Segoe UI Variable Text", "Segoe UI"], px(12.0)),
            },
            toast: toast::Toast::create(hinst),
            view: View::Mouse,
            kdev_tx: None,
            kname: tx("Keyboard", "Clavier").into(),
            kbattery: None,
            kcharging: false,
            kconnected: false,
            konline: false,
            kseen: false,
            kicon_on: true,
            kicon: 0,
            kexpanded: true,
            kauto: true,
            kpower: true,
            klow_level: 0,
            profiles: profiles::defaults(),
            kactive: 0,
            kedit: 0,
            kshown: 0,
            last_app: None,
            icon: 0,
            taskbar_msg: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            backdrop: false,
            hover: Hit::None,
            pressed: Hit::None,
            tracking: false,
            thumb_r: Anim::new(6.0),
            knob_t: [Anim::new(0.0); 3],
            knob_w: [Anim::new(12.0); 3],
            knob_h: [Anim::new(12.0); 3],
            anim_running: false,
            show_start: std::time::Instant::now(),
            last_frame: std::time::Instant::now(),
            show_t: 1.0,
            anchor: (0, 0),
            grow_up: true,
            slide: (0, 0),
            expanded: true,
            h_anim: Anim::new(H_EXPANDED),
        });
        let configured = load_config(&mut a);
        if !configured && !dump {
            // First run: start with Windows by default (it's a tray utility).
            set_autostart(true);
            a.autostart = true;
            save_config(&a);
        }

        if dump && args[1] == "--dump-bench" {
            bench(&mut a);
            return;
        }
        if dump {
            // `--dump-popup out.bmp [light|dark] [hover|collapsed|kbd <profile> [profile|swatch|kind]]`:
            // render the flyout offscreen (expanded unless asked otherwise, whatever the config says).
            if let Some(mode) = args.get(3) {
                a.theme = Theme::load_for(mode == "light");
            }
            a.expanded = true;
            a.kexpanded = true;
            a.battery = Some(35);
            a.online = true;
            a.name = "Viper V3 HyperSpeed".into();
            a.connected = true;
            a.poll = Some(1000);
            a.idle = Some(300);
            if args.get(4).map(|s| s.as_str()) == Some("kbd") {
                a.view = View::Kbd;
                a.kname = "G915 TKL".into();
                a.kbattery = Some(49);
                a.konline = true;
                a.kconnected = true;
                a.kedit = args.get(5).and_then(|v| v.parse().ok()).unwrap_or(0).min(a.profiles.len() - 1);
                // Fallback profile under its default name, so renders don't depend on the config's language.
                a.profiles[0].name = profiles::defaults()[0].name.clone();
                if let Some(h) = args.get(6) {
                    a.hover = match h.as_str() {
                        "profile" => Hit::KProfile,
                        "swatch" => Hit::KColor(3),
                        _ => Hit::KKind(2),
                    };
                }
            }
            if args.get(4).map(|s| s.as_str()) == Some("collapsed") {
                a.expanded = false;
                a.hover = Hit::Chevron;
            }
            a.h_anim = Anim::new(if a.is_expanded() { a.h_expanded() } else { H_COLLAPSED });
            if args.get(4).map(|s| s.as_str()) == Some("hover") {
                a.hover = Hit::Idle(1);
                a.thumb_r = Anim::new(7.0);
                a.knob_w[1] = Anim::new(14.0);
                a.knob_h[1] = Anim::new(14.0);
            }
            for i in 0..3 {
                a.knob_t[i] = Anim::new(if a.toggle_state(i) { 1.0 } else { 0.0 });
            }
            let (w, h, buf) = render(&a, true);
            write_bmp(&args[2], w, h, &buf);
            return;
        }

        APP = Box::into_raw(a);
        let a = app();
        apply_window_theme(a);
        if test_notif {
            a.tray_add();
            a.online = true;
            a.connected = true;
            a.name = device_name(0x00B8).into();
            if args.get(3).map(|s| s.as_str()) == Some("kbd") {
                a.kname = "G915 TKL".into();
                a.konline = true;
                a.kbattery = args.get(2).and_then(|v| v.parse().ok()).or(Some(18));
                a.check_low_battery_kbd();
            } else {
                a.battery = args.get(2).and_then(|v| v.parse().ok()).or(Some(18));
                a.check_low_battery();
            }
            SetTimer(hwnd, T_QUIT, 20_000, null());
        } else {
            a.dev_tx = Some(worker::spawn(hwnd));
            a.kdev_tx = Some(kworker::spawn(hwnd, a.kpower));
            profiles::watch_foreground(on_foreground_event);
            let fg = profiles::foreground_program();
            a.on_foreground(fg);
            a.kshow(a.kactive);
            a.tray_add();
            a.refresh();
            a.kbd_send(KCmd::Refresh);
        }
        SetTimer(hwnd, T_POLL, POLL_MS, null());

        // Idle: block in GetMessage (0 % CPU). Animating: drain messages, draw one frame,
        // then wait for the next composition so frames match the display (e.g. 165 Hz).
        let mut msg: MSG = std::mem::zeroed();
        let busy = |a: &App| a.anim_running || a.toast.animating();
        loop {
            if busy(app()) {
                while PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        return;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let a = app();
                if a.anim_running {
                    a.anim_tick();
                    UpdateWindow(a.hwnd);
                }
                if a.toast.animating() {
                    a.toast_tick();
                }
                if busy(a) {
                    DwmFlush();
                }
            } else {
                if GetMessageW(&mut msg, 0, 0, 0) <= 0 {
                    return;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
