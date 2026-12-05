//! Keyboard side of the flyout: profile picker, effect, colour / speed, options; and the
//! profile logic (which profile is shown on the keyboard, which one the panel edits).

use crate::gfx::{Canvas, CENTER, NEAR};
use crate::i18n::{tr, tx, Tr};
use crate::kworker::{KCmd, KEvent};
use crate::profiles::{self, Kind, Profile, KINDS, KIND_LABELS, SPEEDS, SPEED_LABELS, SWATCHES};
use crate::win::*;
use crate::{draw_button, save_config, App, Hit, View, PADX, W};
use std::ptr::{null, null_mut};

pub const H_K_EXPANDED: f32 = 296.0;
const PROFILE_Y: f32 = 64.0;
const ROW_H: f32 = 32.0;
const KIND_Y: f32 = 108.0;
const DETAIL_Y: f32 = 152.0;
pub const K_TOGGLE_Y0: f32 = 204.0;
pub const K_TOGGLE_LABELS: [Tr; 2] = [("Automatic profiles", "Profils automatiques"), ("Power saving", "Économie d'énergie")];
const LABEL_W: f32 = 116.0;
const G_CHEV_DOWN: &str = "\u{E70D}";
const G_ADD: &str = "\u{E710}";

const ID_PROF: usize = 500;
const ID_TPROF: usize = 600;
const ID_TKIND: usize = 700;
const ID_TAUTO: usize = 480;
const ID_TPOWER: usize = 481;
const ID_TSTART: usize = 482;
const ID_TREFRESH: usize = 483;
const ID_TQUIT: usize = 484;
const ID_TUNINST: usize = 485;
const ID_PROF_NEW: usize = 490;
const ID_PROF_DEL: usize = 491;

fn profile_rect() -> (f32, f32, f32, f32) {
    (PADX + LABEL_W, PROFILE_Y, W - 2.0 * PADX - LABEL_W, ROW_H)
}

fn kind_rect(i: usize) -> (f32, f32, f32, f32) {
    let gap = 6.0;
    let w = (W - 2.0 * PADX - 3.0 * gap) / 4.0;
    (PADX + i as f32 * (w + gap), KIND_Y, w, ROW_H)
}

/// Centre of swatch `i` (8 = custom colour).
fn swatch_center(i: usize) -> (f32, f32) {
    let step = (W - 2.0 * PADX) / 9.0;
    (PADX + step * (i as f32 + 0.5), DETAIL_Y + ROW_H / 2.0)
}

fn speed_rect(i: usize) -> (f32, f32, f32, f32) {
    let gap = 6.0;
    let x0 = PADX + LABEL_W;
    let w = (W - PADX - x0 - 2.0 * gap) / 3.0;
    (x0 + i as f32 * (w + gap), DETAIL_Y, w, ROW_H)
}

pub fn toggle_y(i: usize) -> f32 {
    K_TOGGLE_Y0 + i as f32 * 40.0
}

fn inside(r: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

pub fn hit_test(a: &App, x: f32, y: f32) -> Hit {
    if inside(profile_rect(), x, y) {
        return Hit::KProfile;
    }
    for i in 0..4 {
        if inside(kind_rect(i), x, y) {
            return Hit::KKind(i);
        }
    }
    match a.kedit_look().kind {
        Kind::Fixed => {
            for i in 0..9 {
                let (cx, cy) = swatch_center(i);
                if (x - cx).abs() <= 15.0 && (y - cy).abs() <= 15.0 {
                    return Hit::KColor(i);
                }
            }
        }
        Kind::Cycle | Kind::Wave => {
            for i in 0..3 {
                if inside(speed_rect(i), x, y) {
                    return Hit::KSpeed(i);
                }
            }
        }
        Kind::Off => {}
    }
    for i in 0..2 {
        let ty = toggle_y(i);
        if y >= ty && y < ty + 40.0 && (PADX - 8.0..W - PADX + 8.0).contains(&x) {
            return Hit::Toggle(i);
        }
    }
    Hit::None
}

pub fn draw(a: &App, c: &mut Canvas) {
    let t = &a.theme;
    let f = &a.fonts;
    let look = a.kedit_look();

    // Profile picker (WinUI ComboBox look)
    c.text(tx("Profile", "Profil"), PADX, PROFILE_Y, LABEL_W, ROW_H, &f.body, t.text1, NEAR);
    let r = profile_rect();
    let hov = a.hover == Hit::KProfile;
    c.fill_round(
        r.0,
        r.1,
        r.2,
        r.3,
        4.0,
        if hov && a.pressed == Hit::KProfile {
            t.fill_press
        } else if hov {
            t.fill_hover
        } else {
            t.fill
        },
    );
    c.stroke_round(r.0, r.1, r.2, r.3, 4.0, 1.0, t.stroke);
    let p = &a.profiles[a.kedit];
    let auto = a.kauto && a.kedit == a.kactive && a.kedit != 0;
    c.text(&p.name, r.0 + 11.0, r.1, r.2 - 40.0, r.3, &f.body, t.text1, NEAR);
    if auto {
        let nw = c.measure(&p.name, &f.body).min(r.2 - 90.0);
        c.text(tx("· active", "· actif"), r.0 + 11.0 + nw + 4.0, r.1, 50.0, r.3, &f.body, t.text3, NEAR);
    }
    c.text(G_CHEV_DOWN, r.0 + r.2 - 32.0, r.1, 24.0, r.3, &f.icon_small, t.text2, CENTER);

    // Effect
    for i in 0..4 {
        draw_button(a, c, kind_rect(i), tr(KIND_LABELS[i]), KINDS[i] == look.kind, Hit::KKind(i), true);
    }

    // Colour swatches or speed
    match look.kind {
        Kind::Fixed => {
            let custom = !SWATCHES.contains(&look.color);
            for i in 0..9 {
                let (cx, cy) = swatch_center(i);
                let col = if i < 8 { SWATCHES[i] } else { look.color };
                let sel = if i < 8 { SWATCHES[i] == look.color } else { custom };
                let hov = a.hover == Hit::KColor(i);
                if sel {
                    c.stroke_circle(cx, cy, 14.0, 2.0, t.text1);
                } else if hov {
                    c.stroke_circle(cx, cy, 14.0, 1.0, t.strong);
                }
                if i < 8 || custom {
                    c.fill_circle(cx, cy, 10.5, 0xFF00_0000 | col);
                    c.stroke_circle(cx, cy, 10.5, 1.0, t.stroke);
                } else {
                    c.stroke_circle(cx, cy, 10.5, 1.0, t.strong);
                    c.text(G_ADD, cx - 10.0, cy - 10.0, 20.0, 20.0, &f.icon_small, t.text2, CENTER);
                }
            }
        }
        Kind::Cycle | Kind::Wave => {
            c.text(tx("Speed", "Vitesse"), PADX, DETAIL_Y, LABEL_W, ROW_H, &f.body, t.text1, NEAR);
            for i in 0..3 {
                draw_button(a, c, speed_rect(i), tr(SPEED_LABELS[i]), SPEEDS[i] == look.speed, Hit::KSpeed(i), true);
            }
        }
        Kind::Off => {
            c.text(
                tx("Lighting off for this profile", "Éclairage éteint pour ce profil"),
                PADX,
                DETAIL_Y,
                W - 2.0 * PADX,
                ROW_H,
                &f.body,
                t.text3,
                NEAR,
            );
        }
    }
}

impl App {
    pub fn kbd_send(&self, c: KCmd) {
        if let Some(tx) = &self.kdev_tx {
            let _ = tx.send(c);
        }
    }

    pub fn kedit_look(&self) -> profiles::Look {
        self.profiles[self.kedit].look
    }

    /// Put profile `i` on the keyboard.
    pub fn kshow(&mut self, i: usize) {
        self.kshown = i;
        self.kbd_send(KCmd::Apply(self.profiles[i].look.effect()));
    }

    pub fn on_kevent(&mut self, e: KEvent) {
        match e {
            KEvent::Status { name, battery } => {
                self.kname = name;
                self.kconnected = true;
                self.konline = battery.is_some();
                if let Some((b, ch)) = battery {
                    self.kbattery = Some(b);
                    self.kcharging = ch;
                }
                if !self.kseen {
                    self.kseen = true;
                    save_config(self);
                    self.tray_sync_icons();
                }
                self.check_low_battery_kbd();
            }
            KEvent::Lost => {
                self.kconnected = false;
                self.konline = false;
            }
        }
        self.update_tray();
        self.redraw();
    }

    pub fn check_low_battery_kbd(&mut self) {
        let Some(b) = self.kbattery else { return };
        if let Some(level) = crate::low_level_crossed(&mut self.klow_level, b, self.kcharging, self.konline) {
            let (title, tail, color) = crate::low_texts(level);
            let name = self.kname.clone();
            self.toast_show(View::Kbd, &name, title, tail, b, color, level >= 3);
        }
    }

    /// The foreground window changed (None = one of ours or unknown).
    pub fn on_foreground(&mut self, path: Option<String>) {
        let Some(path) = path else { return };
        // The desktop / taskbar count as the fallback profile but are not a program to make a profile for.
        let shell = path.ends_with("\\explorer.exe");
        self.last_app = if shell { None } else { Some(path.clone()) };
        if !self.kauto {
            return;
        }
        let m = profiles::matching(&self.profiles, &path);
        if m != self.kactive {
            self.kactive = m;
            let editing = unsafe { IsWindowVisible(self.hwnd) } != 0 && self.view == View::Kbd;
            if !editing {
                self.kedit = m;
                self.kshow(m);
            }
        } else if self.kshown != m && unsafe { IsWindowVisible(self.hwnd) } == 0 {
            self.kshow(m);
        }
    }

    /// Flyout closed: the keyboard goes back to the profile of the foreground program.
    pub fn kbd_popup_closed(&mut self) {
        if self.kshown != self.kactive {
            self.kshow(self.kactive);
        }
        self.kedit = self.kactive;
    }

    fn kedit_changed(&mut self) {
        save_config(self);
        self.kshow(self.kedit);
        self.redraw();
    }

    pub fn k_set_kind(&mut self, i: usize) {
        self.profiles[self.kedit].look.kind = KINDS[i];
        self.kedit_changed();
    }

    pub fn k_set_speed(&mut self, i: usize) {
        self.profiles[self.kedit].look.speed = SPEEDS[i];
        self.kedit_changed();
    }

    pub fn k_set_color(&mut self, i: usize) {
        if i < 8 {
            self.profiles[self.kedit].look.color = SWATCHES[i];
            self.kedit_changed();
            return;
        }
        let cur = self.profiles[self.kedit].look.color;
        let edit = self.kedit;
        if let Some(rgb) = choose_color(self.hwnd, cur) {
            self.profiles[edit].look.color = rgb;
            self.kedit = edit;
            self.kedit_changed();
        }
    }

    pub fn k_toggle(&mut self, i: usize) {
        if i == 0 {
            self.kauto = !self.kauto;
            if self.kauto {
                let p = self.last_app.clone().unwrap_or_default();
                self.kactive = profiles::matching(&self.profiles, &p);
                self.kedit = self.kactive;
                self.kshow(self.kactive);
            } else {
                self.kactive = self.kedit;
            }
        } else {
            self.kpower = !self.kpower;
            self.kbd_send(KCmd::SetPowerSave(self.kpower));
        }
        save_config(self);
    }

    pub fn k_toggle_state(&self, i: usize) -> bool {
        match i {
            0 => self.kauto,
            1 => self.kpower,
            _ => false,
        }
    }

    /// Right-click menu of the keyboard icon.
    pub fn show_kbd_menu(&mut self) {
        unsafe {
            let m = CreatePopupMenu();
            AppendMenuW(m, MF_GRAYED, 0, wide(&format!("{} — {}", self.kname, self.kstatus_line())).as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            let sub = CreatePopupMenu();
            for (i, p) in self.profiles.iter().enumerate() {
                AppendMenuW(sub, 0, ID_TPROF + i, wide(&p.name).as_ptr());
            }
            CheckMenuRadioItem(sub, ID_TPROF as u32, (ID_TPROF + self.profiles.len() - 1) as u32, (ID_TPROF + self.kshown) as u32, 0);
            AppendMenuW(m, MF_POPUP, sub as usize, wide(tx("Profile", "Profil")).as_ptr());
            let sub = CreatePopupMenu();
            for (i, l) in KIND_LABELS.iter().enumerate() {
                AppendMenuW(sub, 0, ID_TKIND + i, wide(tr(*l)).as_ptr());
            }
            let cur = KINDS.iter().position(|&k| k == self.profiles[self.kshown].look.kind).unwrap_or(0);
            CheckMenuRadioItem(sub, ID_TKIND as u32, (ID_TKIND + 3) as u32, (ID_TKIND + cur) as u32, 0);
            AppendMenuW(
                m,
                MF_POPUP,
                sub as usize,
                wide(&format!("{} ({})", tx("Effect", "Effet"), self.profiles[self.kshown].name)).as_ptr(),
            );
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            AppendMenuW(m, if self.kauto { MF_CHECKED } else { 0 }, ID_TAUTO, wide(tr(K_TOGGLE_LABELS[0])).as_ptr());
            AppendMenuW(m, if self.kpower { MF_CHECKED } else { 0 }, ID_TPOWER, wide(tr(K_TOGGLE_LABELS[1])).as_ptr());
            AppendMenuW(
                m,
                if crate::autostart_enabled() { MF_CHECKED } else { 0 },
                ID_TSTART,
                wide(tx("Start with Windows", "Lancer au démarrage")).as_ptr(),
            );
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            AppendMenuW(m, 0, ID_TREFRESH, wide(tx("Refresh", "Actualiser")).as_ptr());
            AppendMenuW(m, 0, ID_TUNINST, wide(tx("Uninstall…", "Désinstaller…")).as_ptr());
            AppendMenuW(m, 0, ID_TQUIT, wide(tx("Quit", "Quitter")).as_ptr());
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, self.hwnd, null()) as usize;
            PostMessageW(self.hwnd, 0, 0, 0);
            DestroyMenu(m);
            match cmd {
                ID_TAUTO => self.k_toggle(0),
                ID_TPOWER => self.k_toggle(1),
                ID_TSTART => crate::set_autostart(!crate::autostart_enabled()),
                ID_TREFRESH => self.kbd_send(KCmd::Refresh),
                ID_TUNINST => crate::uninstall::run(self.hwnd),
                ID_TQUIT => {
                    DestroyWindow(self.hwnd);
                }
                c if c >= ID_TPROF && c < ID_TPROF + self.profiles.len() => {
                    // Until the next program switch when automatic profiles are on.
                    self.kactive = c - ID_TPROF;
                    self.kedit = self.kactive;
                    self.kshow(self.kactive);
                }
                c if (ID_TKIND..ID_TKIND + 4).contains(&c) => {
                    self.kedit = self.kshown;
                    self.k_set_kind(c - ID_TKIND);
                }
                _ => {}
            }
            self.update_tray();
        }
    }

    /// Dropdown of profiles + create / delete.
    pub fn show_profile_menu(&mut self) {
        unsafe {
            let m = CreatePopupMenu();
            for (i, p) in self.profiles.iter().enumerate() {
                AppendMenuW(m, 0, ID_PROF + i, wide(&p.name).as_ptr());
            }
            CheckMenuRadioItem(m, ID_PROF as u32, (ID_PROF + self.profiles.len() - 1) as u32, (ID_PROF + self.kedit) as u32, 0);
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            let new_for =
                self.last_app.as_ref().filter(|p| profiles::matching(&self.profiles, p) == 0).map(|p| profiles::program_profile(p));
            match &new_for {
                Some((name, _)) => AppendMenuW(
                    m,
                    0,
                    ID_PROF_NEW,
                    wide(&format!("{}{}{}", tx("New profile for “", "Nouveau profil pour « "), name, tx("”", " »"))).as_ptr(),
                ),
                None => AppendMenuW(
                    m,
                    MF_GRAYED,
                    0,
                    wide(tx("New profile: launch the game first", "Nouveau profil : lance d'abord le jeu")).as_ptr(),
                ),
            };
            if self.kedit != 0 {
                AppendMenuW(
                    m,
                    0,
                    ID_PROF_DEL,
                    wide(&format!("{}{}{}", tx("Delete “", "Supprimer « "), self.profiles[self.kedit].name, tx("”", " »"))).as_ptr(),
                );
            }
            let r = profile_rect();
            let mut pt = POINT { x: self.px(r.0), y: self.px(r.1 + r.3 + 2.0) };
            ClientToScreen(self.hwnd, &mut pt);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD, pt.x, pt.y, 0, self.hwnd, null()) as usize;
            DestroyMenu(m);
            match cmd {
                ID_PROF_NEW => {
                    if let Some((name, rule)) = new_for {
                        let look = self.profiles[self.kedit].look;
                        self.profiles.push(Profile { name, rule, look });
                        let i = self.profiles.len() - 1;
                        self.kactive = i;
                        self.kedit = i;
                        self.kedit_changed();
                    }
                }
                ID_PROF_DEL => {
                    self.profiles.remove(self.kedit);
                    let p = self.last_app.clone().unwrap_or_default();
                    self.kactive = if self.kauto { profiles::matching(&self.profiles, &p) } else { 0 };
                    self.kedit = self.kactive;
                    self.kedit_changed();
                }
                c if c >= ID_PROF && c < ID_PROF + self.profiles.len() => {
                    self.kedit = c - ID_PROF;
                    if !self.kauto {
                        self.kactive = self.kedit;
                    }
                    self.kshow(self.kedit);
                    save_config(self);
                    self.redraw();
                }
                _ => {}
            }
        }
    }
}

#[repr(C)]
struct CHOOSECOLORW {
    size: u32,
    owner: H,
    inst: H,
    result: u32,
    custom: *mut u32,
    flags: u32,
    data: isize,
    hook: usize,
    template: *const u16,
}
#[link(name = "comdlg32")]
extern "system" {
    fn ChooseColorW(c: *mut CHOOSECOLORW) -> i32;
}
static mut CUSTOM_COLORS: [u32; 16] = [0x00FF_FFFF; 16];

/// Windows colour picker; `rgb` is 0xRRGGBB.
fn choose_color(owner: H, rgb: u32) -> Option<u32> {
    let bgr = |c: u32| ((c & 0xFF) << 16) | (c & 0xFF00) | ((c >> 16) & 0xFF);
    unsafe {
        let mut cc = CHOOSECOLORW {
            size: std::mem::size_of::<CHOOSECOLORW>() as u32,
            owner,
            inst: 0,
            result: bgr(rgb),
            custom: std::ptr::addr_of_mut!(CUSTOM_COLORS) as *mut u32,
            flags: 0x1 | 0x2, // CC_RGBINIT | CC_FULLOPEN
            data: 0,
            hook: 0,
            template: null_mut(),
        };
        (ChooseColorW(&mut cc) != 0).then(|| bgr(cc.result))
    }
}
