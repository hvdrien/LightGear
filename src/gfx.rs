//! Tiny anti-aliased 2D canvas over GDI+ flat API (ships with Windows, no deps).
#![allow(non_snake_case, dead_code)]

use crate::win::wide;
use std::ffi::c_void;
use std::ptr::null_mut;

type P = *mut c_void;

#[repr(C)]
pub struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
#[repr(C)]
struct StartupInput {
    ver: u32,
    cb: *const c_void,
    suppress_bg: i32,
    suppress_codecs: i32,
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, out: *mut c_void) -> i32;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, fmt: i32, scan0: *mut u8, bmp: *mut P) -> i32;
    fn GdipGetImageGraphicsContext(img: P, g: *mut P) -> i32;
    fn GdipDeleteGraphics(g: P) -> i32;
    fn GdipDisposeImage(img: P) -> i32;
    fn GdipSetSmoothingMode(g: P, m: i32) -> i32;
    fn GdipSetTextRenderingHint(g: P, m: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: P, m: i32) -> i32;
    fn GdipSetCompositingMode(g: P, m: i32) -> i32;
    fn GdipGraphicsClear(g: P, c: u32) -> i32;
    fn GdipCreateSolidFill(c: u32, b: *mut P) -> i32;
    fn GdipDeleteBrush(b: P) -> i32;
    fn GdipFillRectangle(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipFillEllipse(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipCreatePen1(c: u32, w: f32, unit: i32, p: *mut P) -> i32;
    fn GdipDeletePen(p: P) -> i32;
    fn GdipDrawEllipse(g: P, p: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipCreatePath(fill: i32, p: *mut P) -> i32;
    fn GdipAddPathArc(p: P, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipClosePathFigure(p: P) -> i32;
    fn GdipFillPath(g: P, b: P, p: P) -> i32;
    fn GdipDrawPath(g: P, pen: P, p: P) -> i32;
    fn GdipDeletePath(p: P) -> i32;
    fn GdipCreateFontFamilyFromName(n: *const u16, coll: P, f: *mut P) -> i32;
    fn GdipNewPrivateFontCollection(c: *mut P) -> i32;
    fn GdipPrivateAddFontFile(c: P, f: *const u16) -> i32;
    fn GdipDeleteFontFamily(f: P) -> i32;
    fn GdipCreateFont(fam: P, size: f32, style: i32, unit: i32, font: *mut P) -> i32;
    fn GdipDeleteFont(f: P) -> i32;
    fn GdipStringFormatGetGenericTypographic(f: *mut P) -> i32;
    fn GdipCloneStringFormat(f: P, out: *mut P) -> i32;
    fn GdipSetStringFormatAlign(f: P, a: i32) -> i32;
    fn GdipSetStringFormatLineAlign(f: P, a: i32) -> i32;
    fn GdipSetStringFormatFlags(f: P, flags: i32) -> i32;
    fn GdipDeleteStringFormat(f: P) -> i32;
    fn GdipMeasureString(
        g: P,
        s: *const u16,
        len: i32,
        font: P,
        rect: *const RectF,
        fmt: P,
        bbox: *mut RectF,
        cp: *mut i32,
        lines: *mut i32,
    ) -> i32;
    fn GdipDrawString(g: P, s: *const u16, len: i32, font: P, rect: *const RectF, fmt: P, b: P) -> i32;
}

/// Private collection holding only the Segoe files we draw with. Looking a family up in the
/// system collection makes GDI+ index every installed font first (over a second on machines
/// with thousands of fonts); the private one loads in a few ms and yields the same faces.
static mut FONTS: P = null_mut();
const FONT_FILES: [&str; 3] = ["SegUIVar.ttf", "SegoeIcons.ttf", "segoeui.ttf"];

pub fn startup() {
    let mut token = 0usize;
    let input = StartupInput { ver: 1, cb: std::ptr::null(), suppress_bg: 0, suppress_codecs: 0 };
    unsafe {
        GdiplusStartup(&mut token, &input, null_mut());
        let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:/Windows".into());
        let mut c = null_mut();
        if GdipNewPrivateFontCollection(&mut c) == 0 {
            for f in FONT_FILES {
                GdipPrivateAddFontFile(c, wide(&format!("{dir}/Fonts/{f}")).as_ptr());
            }
            FONTS = c;
        }
    }
}

pub const NEAR: i32 = 0;
pub const CENTER: i32 = 1;
pub const FAR: i32 = 2;

pub struct Font(P);
unsafe impl Send for Font {}

impl Font {
    /// `px` is the em size in device pixels. Tries each family in order, in our private
    /// collection first, then (only if none matched) in the system one.
    pub fn new(families: &[&str], px: f32) -> Font {
        unsafe {
            for coll in [FONTS, null_mut()] {
                for name in families {
                    let mut fam = null_mut();
                    if GdipCreateFontFamilyFromName(wide(name).as_ptr(), coll, &mut fam) == 0 {
                        let mut f = null_mut();
                        GdipCreateFont(fam, px, 0, 2, &mut f);
                        GdipDeleteFontFamily(fam);
                        if !f.is_null() {
                            return Font(f);
                        }
                    }
                }
            }
        }
        Font(null_mut())
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDeleteFont(self.0) };
        }
    }
}

pub struct Canvas {
    g: P,
    bmp: P,
    fmts: [P; 3],
    /// logical → device scale
    pub s: f32,
    /// global opacity multiplier
    pub alpha: f32,
}

impl Canvas {
    /// Wraps a top-down 32bpp buffer. `premultiplied` for window surfaces, straight alpha for icons.
    pub unsafe fn new(bits: *mut u8, w: i32, h: i32, premultiplied: bool, s: f32) -> Canvas {
        let fmt = if premultiplied { 0x000E_200B } else { 0x0026_200A };
        let mut bmp = null_mut();
        GdipCreateBitmapFromScan0(w, h, w * 4, fmt, bits, &mut bmp);
        let mut g = null_mut();
        GdipGetImageGraphicsContext(bmp, &mut g);
        GdipSetSmoothingMode(g, 4);
        GdipSetPixelOffsetMode(g, 4);
        GdipSetTextRenderingHint(g, 3);
        let mut base = null_mut();
        GdipStringFormatGetGenericTypographic(&mut base);
        let mut fmts = [null_mut(); 3];
        for (i, f) in fmts.iter_mut().enumerate() {
            GdipCloneStringFormat(base, f);
            GdipSetStringFormatFlags(*f, 0x7004);
            GdipSetStringFormatAlign(*f, i as i32);
            GdipSetStringFormatLineAlign(*f, 1);
        }
        Canvas { g, bmp, fmts, s, alpha: 1.0 }
    }

    fn col(&self, argb: u32) -> u32 {
        let a = ((argb >> 24) as f32 * self.alpha).round() as u32;
        (a.min(255) << 24) | (argb & 0x00FF_FFFF)
    }

    fn brush(&self, argb: u32) -> P {
        let mut b = null_mut();
        unsafe { GdipCreateSolidFill(self.col(argb), &mut b) };
        b
    }

    pub fn clear(&mut self, argb: u32) {
        unsafe { GdipGraphicsClear(self.g, argb) };
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, argb: u32) {
        let s = self.s;
        unsafe {
            let b = self.brush(argb);
            GdipFillRectangle(self.g, b, x * s, y * s, w * s, h * s);
            GdipDeleteBrush(b);
        }
    }

    unsafe fn round_path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> P {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.5);
        let d = r * 2.0;
        let mut p = null_mut();
        GdipCreatePath(0, &mut p);
        GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(p);
        p
    }

    pub fn fill_round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let s = self.s;
        unsafe {
            let p = self.round_path(x * s, y * s, w * s, h * s, r * s);
            let b = self.brush(argb);
            GdipFillPath(self.g, b, p);
            GdipDeleteBrush(b);
            GdipDeletePath(p);
        }
    }

    /// Stroke drawn inside the given bounds.
    pub fn stroke_round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, argb: u32) {
        let s = self.s;
        let i = width * s / 2.0;
        unsafe {
            let p = self.round_path(x * s + i, y * s + i, w * s - 2.0 * i, h * s - 2.0 * i, r * s - i);
            let mut pen = null_mut();
            GdipCreatePen1(self.col(argb), width * s, 2, &mut pen);
            GdipDrawPath(self.g, pen, p);
            GdipDeletePen(pen);
            GdipDeletePath(p);
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, argb: u32) {
        let s = self.s;
        unsafe {
            let b = self.brush(argb);
            GdipFillEllipse(self.g, b, (cx - r) * s, (cy - r) * s, 2.0 * r * s, 2.0 * r * s);
            GdipDeleteBrush(b);
        }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, width: f32, argb: u32) {
        let s = self.s;
        let rr = r * s - width * s / 2.0;
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(self.col(argb), width * s, 2, &mut pen);
            GdipDrawEllipse(self.g, pen, cx * s - rr, cy * s - rr, 2.0 * rr, 2.0 * rr);
            GdipDeletePen(pen);
        }
    }

    /// Punches a fully transparent hole.
    pub fn clear_circle(&mut self, cx: f32, cy: f32, r: f32) {
        unsafe {
            GdipSetCompositingMode(self.g, 1);
            let a = self.alpha;
            self.alpha = 0.0;
            self.fill_circle(cx, cy, r, 0);
            self.alpha = a;
            GdipSetCompositingMode(self.g, 0);
        }
    }

    /// Width of `s` in logical px.
    pub fn measure(&self, s: &str, font: &Font) -> f32 {
        let t: Vec<u16> = s.encode_utf16().collect();
        let layout = RectF { x: 0.0, y: 0.0, w: 10000.0, h: 1000.0 };
        let mut bb = RectF { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        unsafe {
            GdipMeasureString(self.g, t.as_ptr(), t.len() as i32, font.0, &layout, self.fmts[0], &mut bb, null_mut(), null_mut());
        }
        bb.w / self.s
    }

    pub fn text(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32, font: &Font, argb: u32, align: i32) {
        let k = self.s;
        let t: Vec<u16> = s.encode_utf16().collect();
        let r = RectF { x: x * k, y: y * k, w: w * k, h: h * k };
        unsafe {
            let b = self.brush(argb);
            GdipDrawString(self.g, t.as_ptr(), t.len() as i32, font.0, &r, self.fmts[align as usize], b);
            GdipDeleteBrush(b);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            for f in self.fmts {
                GdipDeleteStringFormat(f);
            }
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.bmp);
        }
    }
}
