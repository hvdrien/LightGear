//! Hand-written Win32 bindings (only what the app needs).
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type H = isize;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn copy_wstr(dst: &mut [u16], s: &str) {
    let n = dst.len() - 1;
    let mut i = 0;
    for c in s.encode_utf16().take(n) {
        dst[i] = c;
        i += 1;
    }
    dst[i] = 0;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[repr(C)]
pub struct MSG {
    pub hwnd: H,
    pub message: u32,
    pub wParam: usize,
    pub lParam: isize,
    pub time: u32,
    pub pt: POINT,
    pub lPrivate: u32,
}
#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: unsafe extern "system" fn(H, u32, usize, isize) -> isize,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: H,
    pub hIcon: H,
    pub hCursor: H,
    pub hbrBackground: H,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: H,
}
#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: H,
    pub fErase: i32,
    pub rcPaint: RECT,
    pub fRestore: i32,
    pub fIncUpdate: i32,
    pub rgbReserved: [u8; 32],
}
#[repr(C)]
pub struct ICONINFO {
    pub fIcon: i32,
    pub xHotspot: u32,
    pub yHotspot: u32,
    pub hbmMask: H,
    pub hbmColor: H,
}
#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: u32,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: u32,
    pub biSizeImage: u32,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: u32,
    pub biClrImportant: u32,
}
#[repr(C)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [u32; 1],
}
#[repr(C)]
pub struct MONITORINFO {
    pub cbSize: u32,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GUID {
    pub d1: u32,
    pub d2: u16,
    pub d3: u16,
    pub d4: [u8; 8],
}
#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: u32,
    pub hWnd: H,
    pub uID: u32,
    pub uFlags: u32,
    pub uCallbackMessage: u32,
    pub hIcon: H,
    pub szTip: [u16; 128],
    pub dwState: u32,
    pub dwStateMask: u32,
    pub szInfo: [u16; 256],
    pub uVersion: u32,
    pub szInfoTitle: [u16; 64],
    pub dwInfoFlags: u32,
    pub guidItem: GUID,
    pub hBalloonIcon: H,
}

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_ACTIVATE: u32 = 0x0006;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MOUSEWHEEL: u32 = 0x020A;

pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_EX_TOPMOST: u32 = 0x0008;
pub const WS_EX_TOOLWINDOW: u32 = 0x0080;
pub const CS_DROPSHADOW: u32 = 0x0002_0000;
pub const HWND_TOPMOST: H = -1;
pub const SWP_SHOWWINDOW: u32 = 0x0040;
pub const SM_CXSMICON: i32 = 49;

pub const MF_GRAYED: u32 = 0x0001;
pub const MF_CHECKED: u32 = 0x0008;
pub const MF_SEPARATOR: u32 = 0x0800;
pub const MF_POPUP: u32 = 0x0010;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_RETURNCMD: u32 = 0x0100;

pub const NIM_ADD: u32 = 0;
pub const NIM_MODIFY: u32 = 1;
pub const NIM_DELETE: u32 = 2;
pub const NIF_MESSAGE: u32 = 0x01;
pub const NIF_ICON: u32 = 0x02;
pub const NIF_TIP: u32 = 0x04;
pub const NIF_INFO: u32 = 0x10;

pub const DT_LEFT: u32 = 0x0000;
pub const DT_CENTER: u32 = 0x0001;
pub const DT_RIGHT: u32 = 0x0002;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_NOCLIP: u32 = 0x0100;
pub const DT_NOPREFIX: u32 = 0x0800;
pub const DT_END_ELLIPSIS: u32 = 0x8000;
pub const NULL_PEN: i32 = 8;
pub const SRCCOPY: u32 = 0x00CC_0020;
pub const HKEY_CURRENT_USER: H = 0x8000_0001u32 as i32 as isize;

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        ex: u32,
        cls: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        inst: H,
        param: *mut c_void,
    ) -> H;
    pub fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn DestroyWindow(h: H) -> i32;
    pub fn GetMessageW(m: *mut MSG, h: H, a: u32, b: u32) -> i32;
    pub fn TranslateMessage(m: *const MSG) -> i32;
    pub fn DispatchMessageW(m: *const MSG) -> isize;
    pub fn PostQuitMessage(c: i32);
    pub fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
    pub fn ShowWindow(h: H, c: i32) -> i32;
    pub fn IsWindowVisible(h: H) -> i32;
    pub fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, h2: i32, f: u32) -> i32;
    pub fn SetForegroundWindow(h: H) -> i32;
    pub fn GetCursorPos(p: *mut POINT) -> i32;
    pub fn SetCapture(h: H) -> H;
    pub fn ReleaseCapture() -> i32;
    pub fn SetTimer(h: H, id: usize, ms: u32, f: *const c_void) -> usize;
    pub fn KillTimer(h: H, id: usize) -> i32;
    pub fn InvalidateRect(h: H, r: *const RECT, erase: i32) -> i32;
    pub fn BeginPaint(h: H, ps: *mut PAINTSTRUCT) -> H;
    pub fn EndPaint(h: H, ps: *const PAINTSTRUCT) -> i32;
    pub fn FillRect(dc: H, r: *const RECT, br: H) -> i32;
    pub fn DrawTextW(dc: H, s: *const u16, n: i32, r: *mut RECT, f: u32) -> i32;
    pub fn CreatePopupMenu() -> H;
    pub fn AppendMenuW(m: H, f: u32, id: usize, s: *const u16) -> i32;
    pub fn CheckMenuRadioItem(m: H, first: u32, last: u32, check: u32, flags: u32) -> i32;
    pub fn TrackPopupMenu(m: H, f: u32, x: i32, y: i32, r: i32, h: H, rc: *const RECT) -> i32;
    pub fn DestroyMenu(m: H) -> i32;
    pub fn CreateIconIndirect(i: *const ICONINFO) -> H;
    pub fn DestroyIcon(i: H) -> i32;
    pub fn GetSystemMetrics(i: i32) -> i32;
    pub fn RegisterWindowMessageW(s: *const u16) -> u32;
    pub fn LoadCursorW(inst: H, id: usize) -> H;
    pub fn SetProcessDpiAwarenessContext(ctx: isize) -> i32;
    pub fn GetDpiForSystem() -> u32;
    pub fn MonitorFromPoint(p: POINT, f: u32) -> H;
    pub fn GetMonitorInfoW(m: H, mi: *mut MONITORINFO) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(dc: H) -> H;
    pub fn CreateCompatibleBitmap(dc: H, w: i32, h: i32) -> H;
    pub fn CreateDIBSection(dc: H, bmi: *const BITMAPINFO, usage: u32, bits: *mut *mut c_void, sec: H, off: u32) -> H;
    pub fn CreateBitmap(w: i32, h: i32, planes: u32, bpp: u32, bits: *const c_void) -> H;
    pub fn SelectObject(dc: H, o: H) -> H;
    pub fn DeleteObject(o: H) -> i32;
    pub fn DeleteDC(dc: H) -> i32;
    pub fn CreateFontW(
        h: i32,
        w: i32,
        esc: i32,
        ori: i32,
        weight: i32,
        it: u32,
        ul: u32,
        so: u32,
        cs: u32,
        op: u32,
        cp: u32,
        q: u32,
        pf: u32,
        face: *const u16,
    ) -> H;
    pub fn SetTextColor(dc: H, c: u32) -> u32;
    pub fn SetBkMode(dc: H, m: i32) -> i32;
    pub fn CreateSolidBrush(c: u32) -> H;
    pub fn GetStockObject(i: i32) -> H;
    pub fn RoundRect(dc: H, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
    pub fn Ellipse(dc: H, l: i32, t: i32, r: i32, b: i32) -> i32;
    pub fn BitBlt(dc: H, x: i32, y: i32, w: i32, h: i32, src: H, sx: i32, sy: i32, rop: u32) -> i32;
    pub fn GdiFlush() -> i32;
}
#[link(name = "shell32")]
extern "system" {
    pub fn Shell_NotifyIconW(m: u32, d: *const NOTIFYICONDATAW) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(n: *const u16) -> H;
    pub fn GetModuleFileNameW(m: H, buf: *mut u16, n: u32) -> u32;
    pub fn CreateMutexW(sa: *const c_void, owner: i32, name: *const u16) -> H;
    pub fn GetLastError() -> u32;
    pub fn GetTickCount() -> u32;
}
#[link(name = "advapi32")]
extern "system" {
    pub fn RegGetValueW(k: H, sub: *const u16, v: *const u16, f: u32, ty: *mut u32, d: *mut c_void, n: *mut u32) -> i32;
    pub fn RegSetKeyValueW(k: H, sub: *const u16, v: *const u16, ty: u32, d: *const c_void, n: u32) -> i32;
    pub fn RegDeleteKeyValueW(k: H, sub: *const u16, v: *const u16) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmSetWindowAttribute(h: H, attr: u32, v: *const c_void, n: u32) -> i32;
}

#[repr(C)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: u32,
    pub dwFlags: u32,
    pub hwndTrack: H,
    pub dwHoverTime: u32,
}
#[repr(C)]
pub struct MARGINS {
    pub l: i32,
    pub r: i32,
    pub t: i32,
    pub b: i32,
}
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_DWMCOLORIZATIONCOLORCHANGED: u32 = 0x0320;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;

#[link(name = "user32")]
extern "system" {
    pub fn TrackMouseEvent(t: *mut TRACKMOUSEEVENT) -> i32;
    pub fn ClientToScreen(h: H, p: *mut POINT) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    pub fn LoadLibraryW(n: *const u16) -> H;
    pub fn GetProcAddress(m: H, name: usize) -> *const c_void;
}
#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmExtendFrameIntoClientArea(h: H, m: *const MARGINS) -> i32;
}

pub const PM_REMOVE: u32 = 0x0001;
pub const WM_QUIT: u32 = 0x0012;
#[link(name = "user32")]
extern "system" {
    pub fn PeekMessageW(m: *mut MSG, h: H, a: u32, b: u32, remove: u32) -> i32;
    pub fn UpdateWindow(h: H) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    /// Blocks until the next desktop composition (i.e. the display's refresh).
    pub fn DwmFlush() -> i32;
}
