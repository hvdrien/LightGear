//! Low-battery alert drawn by the app itself: a Windows 11-style toast that stays on top
//! even with Do Not Disturb on (system notifications are silenced then).
//! Slides in at the bottom-right corner without taking focus; closes after a while
//! (paused while hovered), on its × button, or when clicked (which opens the flyout).

use crate::gfx::{Canvas, CENTER, NEAR};
use crate::win::*;
use crate::{app, apply_backdrop, show_popup, App, View, APP_NAME};
use std::ptr::{null, null_mut};
use std::time::Instant;

const W: f32 = 364.0;
const H: f32 = 104.0;
const MARGIN: f32 = 12.0;
const SLIDE: f32 = 40.0;
const IN_S: f32 = 0.26;
const OUT_S: f32 = 0.18;
const SHOW_MS: u32 = 10_000;
const RESUME_MS: u32 = 4_000;
const T_HIDE: usize = 1;
const CLOSE: (f32, f32, f32) = (W - 8.0 - 32.0, 8.0, 32.0);
const G_MOUSE: &str = "\u{E962}";
const G_CLOSE: &str = "\u{E8BB}";

const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const WM_MOUSEACTIVATE: u32 = 0x0021;
const MA_NOACTIVATE: isize = 3;

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    Hidden,
    In,
    Shown,
    Out,
}

pub struct Toast {
    pub hwnd: H,
    backdrop: bool,
    title: String,
    line1: String,
    line2: String,
    percent: u8,
    color: u32,
    /// Stays until dismissed (battery almost empty).
    sticky: bool,
    phase: Phase,
    t0: Instant,
    /// 0 → 1 during the entrance, 1 → 0 during the exit.
    t: f32,
    anchor: (i32, i32),
    hover: bool,
    hover_close: bool,
    tracking: bool,
    /// Device the alert is about (clicking opens its panel).
    view: View,
}

impl Toast {
    pub unsafe fn create(hinst: H) -> Toast {
        let cls = wide("LightGearToast");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: toast_proc,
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
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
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
        Toast {
            hwnd,
            backdrop: false,
            title: String::new(),
            line1: String::new(),
            line2: String::new(),
            percent: 0,
            color: 0,
            sticky: false,
            phase: Phase::Hidden,
            t0: Instant::now(),
            t: 0.0,
            anchor: (0, 0),
            hover: false,
            hover_close: false,
            tracking: false,
            view: View::Mouse,
        }
    }

    pub fn animating(&self) -> bool {
        matches!(self.phase, Phase::In | Phase::Out)
    }
}

impl App {
    pub fn toast_apply_theme(&mut self) {
        self.toast.backdrop = apply_backdrop(self.toast.hwnd, self.theme.light);
    }

    pub fn toast_show(&mut self, view: View, name: &str, title: &str, line2: &str, percent: u8, color: u32, sticky: bool) {
        let ts = &mut self.toast;
        ts.view = view;
        ts.title = title.into();
        ts.line1 = name.into();
        ts.line2 = line2.into();
        ts.percent = percent;
        ts.color = color;
        ts.sticky = sticky;
        ts.hover = false;
        ts.hover_close = false;
        unsafe {
            // Bottom-right of the primary screen, above the taskbar, like system toasts.
            let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, 1);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(mon, &mut mi);
            let wa = mi.rcWork;
            let (w, h, m) = (self.px(W), self.px(H), self.px(MARGIN));
            let ts = &mut self.toast;
            ts.anchor = (wa.right - w - m, wa.bottom - h - m);
            KillTimer(ts.hwnd, T_HIDE);
            if ts.phase == Phase::Hidden || ts.phase == Phase::Out {
                ts.phase = Phase::In;
                ts.t0 = Instant::now();
            }
        }
        self.toast_place();
        unsafe {
            let (w, h) = (self.px(W), self.px(H));
            SetWindowPos(self.toast.hwnd, HWND_TOPMOST, 0, 0, w, h, SWP_NOMOVE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            InvalidateRect(self.toast.hwnd, null(), 0);
        }
        self.kick_anim();
    }

    fn toast_place(&self) {
        let ts = &self.toast;
        let k = (1.0 - ts.t).powi(3);
        let x = ts.anchor.0 + (self.px(SLIDE) as f32 * k) as i32;
        unsafe { SetWindowPos(ts.hwnd, HWND_TOPMOST, x, ts.anchor.1, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE) };
    }

    pub fn toast_hide(&mut self) {
        let ts = &mut self.toast;
        if matches!(ts.phase, Phase::In | Phase::Shown) {
            unsafe { KillTimer(ts.hwnd, T_HIDE) };
            ts.phase = Phase::Out;
            ts.t0 = Instant::now();
            self.kick_anim();
        }
    }

    fn toast_arm_timer(&self, ms: u32) {
        if !self.toast.sticky {
            unsafe { SetTimer(self.toast.hwnd, T_HIDE, ms, null()) };
        }
    }

    /// One animation frame; called from the main loop while `animating()`.
    pub fn toast_tick(&mut self) {
        let e = self.toast.t0.elapsed().as_secs_f32();
        match self.toast.phase {
            Phase::In => {
                self.toast.t = (e / IN_S).min(1.0);
                if self.toast.t >= 1.0 {
                    self.toast.phase = Phase::Shown;
                    if !self.toast.hover {
                        self.toast_arm_timer(SHOW_MS);
                    }
                }
            }
            Phase::Out => {
                self.toast.t = 1.0 - (e / OUT_S).min(1.0);
                if self.toast.t <= 0.0 {
                    self.toast.phase = Phase::Hidden;
                    unsafe { ShowWindow(self.toast.hwnd, 0) };
                    return;
                }
            }
            _ => return,
        }
        self.toast_place();
        unsafe {
            InvalidateRect(self.toast.hwnd, null(), 0);
            UpdateWindow(self.toast.hwnd);
        }
    }
}

fn in_close(x: f32, y: f32) -> bool {
    let (cx, cy, s) = CLOSE;
    x >= cx && x < cx + s && y >= cy && y < cy + s
}

fn draw(a: &App, c: &mut Canvas) {
    let t = &a.theme;
    let f = &a.fonts;
    let ts = &a.toast;
    // Header: app glyph + name, close button.
    c.text(G_MOUSE, 16.0, 12.0, 16.0, 16.0, &f.icon_small, t.text2, CENTER);
    c.text(APP_NAME, 40.0, 10.0, 200.0, 20.0, &f.caption, t.text2, NEAR);
    let (cx, cy, s) = CLOSE;
    if ts.hover_close {
        c.fill_round(cx, cy, s, s, 4.0, t.subtle_hover);
    }
    if ts.hover || ts.sticky {
        c.text(G_CLOSE, cx, cy, s, s, &f.icon_small, t.text2, CENTER);
    }
    // Battery glyph (Fluent "Battery0..9") in the warning colour.
    let glyph = char::from_u32(0xE850 + (ts.percent as u32 / 10).min(9)).unwrap_or('\u{E850}').to_string();
    c.text(&glyph, 16.0, 44.0, 36.0, 40.0, &f.icon_large, ts.color, CENTER);
    // Title "Batterie faible · 18 %", then device name and advice.
    let tw = c.measure(&ts.title, &f.strong);
    c.text(&ts.title, 64.0, 38.0, tw + 1.0, 22.0, &f.strong, t.text1, NEAR);
    c.text("·", 64.0 + tw, 38.0, 16.0, 22.0, &f.body, t.text3, CENTER);
    c.text(&format!("{} %", ts.percent), 64.0 + tw + 16.0, 38.0, 60.0, 22.0, &f.strong, ts.color, NEAR);
    c.text(&ts.line1, 64.0, 60.0, W - 64.0 - 16.0, 20.0, &f.body, t.text2, NEAR);
    c.text(&ts.line2, 64.0, 79.0, W - 64.0 - 16.0, 20.0, &f.body, t.text2, NEAR);
}

unsafe fn paint(a: &App, hdc: H) {
    let (w, h) = (a.px(W), a.px(H));
    let mut buf = vec![0u32; (w * h) as usize];
    {
        let mut c = Canvas::new(buf.as_mut_ptr() as *mut u8, w, h, true, a.scale);
        c.clear(if a.toast.backdrop { 0 } else { a.theme.solid_bg });
        c.alpha = 1.0 - (1.0 - a.toast.t).powi(2);
        draw(a, &mut c);
    }
    crate::blit(hdc, w, h, &buf);
}

unsafe extern "system" fn toast_proc(hwnd: H, msg: u32, wp: usize, lp: isize) -> isize {
    if crate::APP.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let a = app();
    let xy = |lp: isize| ((lp & 0xFFFF) as i16 as f32 / a.scale, ((lp >> 16) & 0xFFFF) as i16 as f32 / a.scale);
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            paint(a, dc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            a.toast_hide();
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            let ts = &mut a.toast;
            if !ts.tracking {
                let mut t = TRACKMOUSEEVENT { cbSize: 24, dwFlags: 2, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                ts.tracking = true;
                ts.hover = true;
                KillTimer(hwnd, T_HIDE);
            }
            ts.hover_close = in_close(x, y);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_MOUSELEAVE => {
            let ts = &mut a.toast;
            ts.tracking = false;
            ts.hover = false;
            ts.hover_close = false;
            if ts.phase == Phase::Shown {
                a.toast_arm_timer(RESUME_MS);
            }
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            a.toast_hide();
            if !in_close(x, y) {
                a.view = a.toast.view;
                show_popup(a);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
