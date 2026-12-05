//! Minimal Logitech HID++ 2.0 client for the G915 TKL (through its LIGHTSPEED receiver or
//! its USB cable): battery, brightness and on-board lighting effects. No external deps.
//! Byte layouts cross-checked against Solaar and OpenRGB, and against the device's own
//! effect tables (read at runtime, never hard-coded indices).
#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;
use std::time::{Duration, Instant};

type H = *mut c_void;
const INV: H = -1isize as H;

#[repr(C)]
struct GUID {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}
#[repr(C)]
struct IFD {
    cb: u32,
    g: GUID,
    flags: u32,
    res: usize,
}
#[repr(C)]
struct CAPS {
    usage: u16,
    page: u16,
    rest: [u16; 30],
}
#[repr(C)]
struct ATTR {
    size: u32,
    vid: u16,
    pid: u16,
    ver: u16,
}
#[repr(C)]
struct OVL {
    internal: usize,
    internal_high: usize,
    offset: u64,
    event: H,
}

#[link(name = "hid")]
extern "system" {
    fn HidD_GetHidGuid(g: *mut GUID);
    fn HidD_GetAttributes(h: H, a: *mut ATTR) -> u8;
    fn HidD_GetPreparsedData(h: H, p: *mut isize) -> u8;
    fn HidD_FreePreparsedData(p: isize) -> u8;
    #[link_name = "HidP_GetCaps"]
    fn hidp_get_caps(p: isize, c: *mut CAPS) -> i32;
    fn HidD_FlushQueue(h: H) -> u8;
}
#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(g: *const GUID, e: *const u16, w: H, f: u32) -> H;
    fn SetupDiEnumDeviceInterfaces(s: H, i: H, g: *const GUID, n: u32, d: *mut IFD) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(s: H, d: *mut IFD, o: *mut u8, n: u32, r: *mut u32, i: H) -> i32;
    fn SetupDiDestroyDeviceInfoList(s: H) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(n: *const u16, a: u32, s: u32, sa: H, d: u32, f: u32, t: H) -> H;
    fn WriteFile(h: H, b: *const u8, n: u32, w: *mut u32, o: *mut OVL) -> i32;
    fn ReadFile(h: H, b: *mut u8, n: u32, r: *mut u32, o: *mut OVL) -> i32;
    fn GetOverlappedResult(h: H, o: *mut OVL, n: *mut u32, wait: i32) -> i32;
    fn CreateEventW(sa: H, manual: i32, init: i32, n: *const u16) -> H;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
    fn CancelIo(h: H) -> i32;
    fn CloseHandle(h: H) -> i32;
    fn GetLastError() -> u32;
}

pub const LOGI_VID: u16 = 0x046D;
const F_ROOT: u16 = 0x0000;
const F_NAME: u16 = 0x0005;
const F_BATTERY_VOLTAGE: u16 = 0x1001;
const F_BRIGHTNESS: u16 = 0x8040;
const F_RGB_EFFECTS: u16 = 0x8071;
const SW_ID: u8 = 0x0B;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Error {
    /// Handle unusable (receiver/cable unplugged).
    Io,
    /// No answer: keyboard switched off, asleep or out of range.
    Timeout,
    /// HID++ error code from the device or receiver.
    Status(u8),
    Unsupported,
}

/// Lighting effects offered by the app (a subset of what the firmware knows).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    Off,
    Fixed(u32),
    /// Full period of the colour cycle, in ms.
    Cycle(u16),
    Wave(u16),
}

const ID_OFF: u16 = 0x00;
const ID_FIXED: u16 = 0x01;
const ID_CYCLE: u16 = 0x03;
const ID_WAVE: u16 = 0x04;

struct Zone {
    index: u8,
    /// Effect IDs in the firmware's list order (the list position goes on the wire).
    effects: Vec<u16>,
}

pub struct Keyboard {
    h: H,
    ev: H,
    /// HID++ device index: 1..6 behind a receiver, 0xFF over the cable.
    dev: u8,
    feats: Vec<(u16, u8)>,
    zones: Vec<Zone>,
    path: Vec<u16>,
    pub pid: u16,
    pub name: String,
}
unsafe impl Send for Keyboard {}

impl Drop for Keyboard {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.h);
            CloseHandle(self.ev);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Paths of Logitech HID++ "long report" collections (usage page FF00, usage 0002).
fn long_collections() -> Vec<(Vec<u16>, u16)> {
    let mut v = Vec::new();
    unsafe {
        let mut g: GUID = std::mem::zeroed();
        HidD_GetHidGuid(&mut g);
        let set = SetupDiGetClassDevsW(&g, std::ptr::null(), std::ptr::null_mut(), 0x12);
        if set == INV {
            return v;
        }
        let mut i = 0;
        loop {
            let mut d: IFD = std::mem::zeroed();
            d.cb = std::mem::size_of::<IFD>() as u32;
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null_mut(), &g, i, &mut d) == 0 {
                break;
            }
            i += 1;
            let mut req = 0;
            SetupDiGetDeviceInterfaceDetailW(set, &mut d, std::ptr::null_mut(), 0, &mut req, std::ptr::null_mut());
            if req < 8 {
                continue;
            }
            let mut b = vec![0u8; req as usize + 2];
            *(b.as_mut_ptr() as *mut u32) = 8;
            if SetupDiGetDeviceInterfaceDetailW(set, &mut d, b.as_mut_ptr(), req, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                continue;
            }
            let mut w: Vec<u16> = b[4..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            if !String::from_utf16_lossy(&w).to_ascii_lowercase().contains("vid_046d") {
                continue;
            }
            w.push(0);
            let h = CreateFileW(w.as_ptr(), 0, 3, std::ptr::null_mut(), 3, 0, std::ptr::null_mut());
            if h == INV {
                continue;
            }
            let mut c: CAPS = std::mem::zeroed();
            let mut pp = 0;
            if HidD_GetPreparsedData(h, &mut pp) != 0 {
                hidp_get_caps(pp, &mut c);
                HidD_FreePreparsedData(pp);
            }
            let mut a: ATTR = std::mem::zeroed();
            a.size = std::mem::size_of::<ATTR>() as u32;
            HidD_GetAttributes(h, &mut a);
            CloseHandle(h);
            if c.page == 0xFF00 && c.usage == 0x0002 {
                v.push((w, a.pid));
            }
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    v
}

/// Find the first Logitech keyboard that has RGB effects and a battery.
pub fn find_keyboard() -> Option<Keyboard> {
    for (path, pid) in long_collections() {
        let h = unsafe { CreateFileW(path.as_ptr(), 0xC000_0000, 3, std::ptr::null_mut(), 3, 0x4000_0000, std::ptr::null_mut()) };
        if h == INV {
            continue;
        }
        let ev = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
        let mut k = Keyboard { h, ev, dev: 0xFF, feats: Vec::new(), zones: Vec::new(), path: path.clone(), pid, name: String::new() };
        // Cable first (0xFF), then the receiver's pairing slots.
        for dev in [0xFFu8, 1, 2, 3, 4, 5, 6] {
            k.dev = dev;
            k.feats.clear();
            if k.feature_index(F_RGB_EFFECTS).is_some() && k.feature_index(F_BATTERY_VOLTAGE).is_some() {
                k.name = k.read_name().unwrap_or_else(|| "Logitech keyboard".into());
                k.load_zones();
                return Some(k);
            }
        }
        // Dropping `k` closes the handle.
    }
    None
}

impl Keyboard {
    fn xfer(&self, feat_idx: u8, func: u8, params: &[u8]) -> Result<[u8; 16], Error> {
        let mut r = [0u8; 20];
        r[0] = 0x11;
        r[1] = self.dev;
        r[2] = feat_idx;
        r[3] = (func << 4) | SW_ID;
        r[4..4 + params.len()].copy_from_slice(params);
        unsafe {
            // Drop stale reports (late answers, notifications) so they can't be mistaken for ours.
            HidD_FlushQueue(self.h);
            let mut n = 0;
            let mut o: OVL = std::mem::zeroed();
            o.event = self.ev;
            if WriteFile(self.h, r.as_ptr(), 20, &mut n, &mut o) == 0 {
                if GetLastError() != 997 {
                    return Err(Error::Io);
                }
                if WaitForSingleObject(self.ev, 500) != 0 {
                    CancelIo(self.h);
                    return Err(Error::Timeout);
                }
                if GetOverlappedResult(self.h, &mut o, &mut n, 0) == 0 {
                    return Err(Error::Io);
                }
            }
            let t0 = Instant::now();
            while t0.elapsed() < Duration::from_millis(700) {
                let mut b = [0u8; 20];
                let mut o: OVL = std::mem::zeroed();
                o.event = self.ev;
                if ReadFile(self.h, b.as_mut_ptr(), 20, &mut n, &mut o) == 0 {
                    if GetLastError() != 997 {
                        return Err(Error::Io);
                    }
                    if WaitForSingleObject(self.ev, 250) != 0 {
                        CancelIo(self.h);
                        GetOverlappedResult(self.h, &mut o, &mut n, 1);
                        continue;
                    }
                    if GetOverlappedResult(self.h, &mut o, &mut n, 0) == 0 {
                        return Err(Error::Io);
                    }
                }
                if b[1] != self.dev {
                    continue;
                }
                // HID++ 2.0 error: [11 dev FF feat func|sw code]
                if b[2] == 0xFF && b[3] == feat_idx && b[4] == r[3] {
                    return Err(Error::Status(b[5]));
                }
                // HID++ 1.0 error from the receiver (e.g. device not connected).
                if b[0] == 0x10 && b[2] == 0x8F && b[3] == feat_idx {
                    return Err(Error::Status(b[5]));
                }
                if b[2] == feat_idx && b[3] == r[3] {
                    let mut p = [0u8; 16];
                    p.copy_from_slice(&b[4..20]);
                    return Ok(p);
                }
            }
        }
        Err(Error::Timeout)
    }

    fn feature_index(&mut self, id: u16) -> Option<u8> {
        if let Some(f) = self.feats.iter().find(|f| f.0 == id) {
            return Some(f.1);
        }
        let r = self.xfer(0, 0, &id.to_be_bytes()).ok()?;
        if r[0] == 0 && id != F_ROOT {
            return None;
        }
        self.feats.push((id, r[0]));
        Some(r[0])
    }

    fn req(&self, id: u16, func: u8, params: &[u8]) -> Result<[u8; 16], Error> {
        let idx = self.feats.iter().find(|f| f.0 == id).map(|f| f.1).ok_or(Error::Unsupported)?;
        self.xfer(idx, func, params)
    }

    fn read_name(&mut self) -> Option<String> {
        self.feature_index(F_NAME)?;
        let n = self.req(F_NAME, 0, &[]).ok()?[0] as usize;
        let mut name = Vec::new();
        while name.len() < n {
            let part = self.req(F_NAME, 1, &[name.len() as u8]).ok()?;
            let take = (n - name.len()).min(16);
            name.extend_from_slice(&part[..take]);
        }
        let s = String::from_utf8_lossy(&name).to_string();
        // "G915 TKL LIGHTSPEED Wireless RGB Mechanical Gaming Keyboard" → "G915 TKL"
        let short: Vec<&str> =
            s.split_whitespace().take_while(|w| !w.eq_ignore_ascii_case("LIGHTSPEED") && !w.eq_ignore_ascii_case("Wireless")).collect();
        Some(if short.is_empty() { s } else { short.join(" ") })
    }

    fn load_zones(&mut self) {
        self.zones.clear();
        let _ = self.feature_index(F_BRIGHTNESS);
        let Ok(info) = self.req(F_RGB_EFFECTS, 0, &[0xFF, 0xFF, 0x00]) else { return };
        for z in 0..info[2] {
            let Ok(zi) = self.req(F_RGB_EFFECTS, 0, &[z, 0xFF, 0x00]) else { continue };
            let mut effects = Vec::new();
            for e in 0..zi[4] {
                match self.req(F_RGB_EFFECTS, 0, &[z, e, 0x00]) {
                    Ok(ei) => effects.push(u16::from_be_bytes([ei[2], ei[3]])),
                    Err(_) => effects.push(0xFFFF),
                }
            }
            self.zones.push(Zone { index: z, effects });
        }
    }

    /// Battery estimate (%), charging, millivolts.
    pub fn battery(&self) -> Result<(u8, bool, u16), Error> {
        let r = self.req(F_BATTERY_VOLTAGE, 0, &[])?;
        let mv = u16::from_be_bytes([r[0], r[1]]);
        let charging = r[2] & 0x80 != 0;
        Ok((voltage_percent(mv), charging, mv))
    }

    /// Backlight brightness 0..=100.
    pub fn brightness(&self) -> Result<u8, Error> {
        Ok(self.req(F_BRIGHTNESS, 1, &[])?[1])
    }

    pub fn set_brightness(&self, v: u8) -> Result<(), Error> {
        self.req(F_BRIGHTNESS, 2, &[0, v.min(100)]).map(|_| ())
    }

    /// Software-control mode of the lighting engine (0 = firmware/on-board).
    pub fn sw_control(&self) -> Result<[u8; 3], Error> {
        let r = self.req(F_RGB_EFFECTS, 5, &[0x00])?;
        Ok([r[0], r[1], r[2]])
    }

    pub fn set_sw_control(&self, mode: u8, flags: u8) -> Result<(), Error> {
        self.req(F_RGB_EFFECTS, 5, &[0x01, mode, flags]).map(|_| ())
    }

    /// Apply an effect to every zone. Zones that lack it (the logo has no wave) get the
    /// closest one (cycle).
    pub fn set_effect(&self, e: Effect) -> Result<(), Error> {
        let mut last = Ok(());
        for z in &self.zones {
            let want = match e {
                Effect::Off => ID_OFF,
                Effect::Fixed(_) => ID_FIXED,
                Effect::Cycle(_) => ID_CYCLE,
                Effect::Wave(_) => ID_WAVE,
            };
            let id = if z.effects.contains(&want) {
                want
            } else if want == ID_WAVE && z.effects.contains(&ID_CYCLE) {
                ID_CYCLE
            } else {
                continue;
            };
            let idx = z.effects.iter().position(|&x| x == id).unwrap() as u8;
            let mut p = [0u8; 10];
            match (id, e) {
                (ID_FIXED, Effect::Fixed(rgb)) => {
                    p[0] = (rgb >> 16) as u8;
                    p[1] = (rgb >> 8) as u8;
                    p[2] = rgb as u8;
                    p[3] = 0x02; // no fade-in ramp
                }
                (ID_CYCLE, Effect::Cycle(ms) | Effect::Wave(ms)) => {
                    p[5..7].copy_from_slice(&ms.to_be_bytes());
                    p[7] = 100;
                }
                (ID_WAVE, Effect::Wave(ms)) => {
                    p[6] = ms as u8;
                    p[7] = 0x01; // horizontal
                    p[8] = 100;
                    p[9] = (ms >> 8) as u8;
                }
                _ => {}
            }
            let mut payload = [0u8; 13];
            payload[0] = z.index;
            payload[1] = idx;
            payload[2..12].copy_from_slice(&p);
            payload[12] = 0x01;
            if let Err(err) = self.req(F_RGB_EFFECTS, 1, &payload) {
                last = Err(err);
            }
        }
        last
    }

    /// Next raw input report (notifications included), or None after `ms`.
    pub fn read_report(&self, ms: u32) -> Option<[u8; 20]> {
        unsafe {
            let mut b = [0u8; 20];
            let mut n = 0;
            let mut o: OVL = std::mem::zeroed();
            o.event = self.ev;
            if ReadFile(self.h, b.as_mut_ptr(), 20, &mut n, &mut o) == 0 {
                if WaitForSingleObject(self.ev, ms) != 0 {
                    CancelIo(self.h);
                    GetOverlappedResult(self.h, &mut o, &mut n, 1);
                    return None;
                }
                GetOverlappedResult(self.h, &mut o, &mut n, 0);
            }
            Some(b)
        }
    }

    /// Lighting power mode: 1 = on, 3 = sleep (firmware fades the LEDs out).
    pub fn set_power_mode(&self, mode: u8) -> Result<(), Error> {
        let mut last = Err(Error::Timeout);
        for _ in 0..3 {
            last = self.req(F_RGB_EFFECTS, 8, &[0x01, mode, 0x00]).map(|_| ());
            if last.is_ok() {
                break;
            }
        }
        last
    }

    /// If `report` is the keyboard's user-activity notification: Some(true) = active,
    /// Some(false) = idle.
    pub fn activity_event(&self, report: &[u8; 20]) -> Option<bool> {
        let idx = self.feats.iter().find(|f| f.0 == F_RGB_EFFECTS)?.1;
        (report[0] == 0x11 && report[1] == self.dev && report[2] == idx && report[3] >> 4 == 1 && report[3] & 0x0F == 0)
            .then(|| report[4] != 0)
    }

    /// A second handle on the same collection that waits for activity notifications.
    pub fn listener(&self) -> Option<Listener> {
        let feat = self.feats.iter().find(|f| f.0 == F_RGB_EFFECTS)?.1;
        let h = unsafe { CreateFileW(self.path.as_ptr(), 0xC000_0000, 3, std::ptr::null_mut(), 3, 0x4000_0000, std::ptr::null_mut()) };
        if h == INV {
            return None;
        }
        let ev = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
        Some(Listener { h, ev, dev: self.dev, feat })
    }

    pub fn feature_of(&self, idx: u8) -> Option<u16> {
        self.feats.iter().find(|f| f.1 == idx).map(|f| f.0)
    }

    pub fn timers(&self) -> Result<(u16, u16), Error> {
        let r = self.req(F_RGB_EFFECTS, 7, &[0x00])?;
        Ok((u16::from_be_bytes([r[3], r[4]]), u16::from_be_bytes([r[5], r[6]])))
    }

    pub fn describe(&self) -> String {
        let mut s = format!("{} (pid {:04X}, dev {:02X})", self.name, self.pid, self.dev);
        for z in &self.zones {
            s += &format!(" zone{}:{:02X?}", z.index, z.effects);
        }
        s
    }
}

/// Li-ion voltage → % (Solaar's table, linear between points).
pub fn voltage_percent(mv: u16) -> u8 {
    const T: [(u16, u8); 13] = [
        (4186, 100),
        (4067, 90),
        (3989, 80),
        (3922, 70),
        (3859, 60),
        (3811, 50),
        (3778, 40),
        (3751, 30),
        (3717, 20),
        (3671, 10),
        (3646, 5),
        (3579, 2),
        (3500, 0),
    ];
    if mv >= T[0].0 {
        return 100;
    }
    if mv <= T[12].0 {
        return 0;
    }
    for w in T.windows(2) {
        let ((vh, ph), (vl, pl)) = (w[0], w[1]);
        if mv >= vl {
            let f = (mv - vl) as f32 / (vh - vl) as f32;
            return (pl as f32 + f * (ph - pl) as f32).round() as u8;
        }
    }
    0
}

pub struct Listener {
    h: H,
    ev: H,
    dev: u8,
    feat: u8,
}
unsafe impl Send for Listener {}

impl Drop for Listener {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.h);
            CloseHandle(self.ev);
        }
    }
}

impl Listener {
    /// Blocks until the next user-activity report: Some(true) = typing again,
    /// Some(false) = idle. None once the handle is dead (receiver unplugged).
    pub fn next_activity(&self) -> Option<bool> {
        loop {
            let mut b = [0u8; 20];
            unsafe {
                let mut n = 0;
                let mut o: OVL = std::mem::zeroed();
                o.event = self.ev;
                if ReadFile(self.h, b.as_mut_ptr(), 20, &mut n, &mut o) == 0 {
                    if GetLastError() != 997 {
                        return None;
                    }
                    WaitForSingleObject(self.ev, 0xFFFF_FFFF);
                    if GetOverlappedResult(self.h, &mut o, &mut n, 0) == 0 {
                        return None;
                    }
                }
            }
            // Notification: [11 dev feat (event 1 << 4 | swid 0) type ...]
            if b[0] == 0x11 && b[1] == self.dev && b[2] == self.feat && b[3] == 0x10 {
                return Some(b[4] != 0);
            }
        }
    }
}
