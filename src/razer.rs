//! Minimal Razer HID protocol (feature reports), no external deps.
//! Protocol layout documented by the OpenRazer project.
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::time::Duration;

type HANDLE = *mut c_void;
const INVALID_HANDLE: HANDLE = -1isize as HANDLE;

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}
#[repr(C)]
struct SP_DEVICE_INTERFACE_DATA {
    cb_size: u32,
    guid: GUID,
    flags: u32,
    reserved: usize,
}
#[repr(C)]
struct HIDD_ATTRIBUTES {
    size: u32,
    vid: u16,
    pid: u16,
    ver: u16,
}
#[repr(C)]
struct HIDP_CAPS {
    usage: u16,
    usage_page: u16,
    input_len: u16,
    output_len: u16,
    feature_len: u16,
    rest: [u16; 27],
}

#[link(name = "hid")]
extern "system" {
    fn HidD_GetHidGuid(g: *mut GUID);
    fn HidD_GetAttributes(h: HANDLE, a: *mut HIDD_ATTRIBUTES) -> u8;
    fn HidD_SetFeature(h: HANDLE, buf: *mut c_void, len: u32) -> u8;
    fn HidD_GetFeature(h: HANDLE, buf: *mut c_void, len: u32) -> u8;
    fn HidD_GetPreparsedData(h: HANDLE, p: *mut isize) -> u8;
    fn HidD_FreePreparsedData(p: isize) -> u8;
    fn HidP_GetCaps(p: isize, caps: *mut HIDP_CAPS) -> i32;
}
#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(g: *const GUID, e: *const u16, hwnd: *mut c_void, flags: u32) -> HANDLE;
    fn SetupDiEnumDeviceInterfaces(set: HANDLE, info: *mut c_void, g: *const GUID, idx: u32, data: *mut SP_DEVICE_INTERFACE_DATA) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(
        set: HANDLE,
        data: *mut SP_DEVICE_INTERFACE_DATA,
        detail: *mut u8,
        size: u32,
        req: *mut u32,
        info: *mut c_void,
    ) -> i32;
    fn SetupDiDestroyDeviceInfoList(set: HANDLE) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *mut c_void, disp: u32, flags: u32, tmpl: HANDLE) -> HANDLE;
    fn CloseHandle(h: HANDLE) -> i32;
}

pub const RAZER_VID: u16 = 0x1532;
const REPORT_LEN: usize = 91; // report id 0 + 90 bytes

pub struct HidInfo {
    pub path: Vec<u16>,
    pub path_str: String,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub feature_len: u16,
}

fn open(path: &[u16]) -> HANDLE {
    unsafe {
        let h = CreateFileW(path.as_ptr(), 0xC000_0000, 3, std::ptr::null_mut(), 3, 0, std::ptr::null_mut());
        if h != INVALID_HANDLE {
            return h;
        }
        // Mice are opened exclusively by Windows: zero-access handle still allows feature reports.
        CreateFileW(path.as_ptr(), 0, 3, std::ptr::null_mut(), 3, 0, std::ptr::null_mut())
    }
}

/// Enumerate all present Razer HID collections.
pub fn enumerate() -> Vec<HidInfo> {
    let mut out = Vec::new();
    unsafe {
        let mut g: GUID = std::mem::zeroed();
        HidD_GetHidGuid(&mut g);
        let set = SetupDiGetClassDevsW(&g, std::ptr::null(), std::ptr::null_mut(), 0x02 | 0x10);
        if set == INVALID_HANDLE {
            return out;
        }
        let mut idx = 0;
        loop {
            let mut d: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            d.cb_size = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null_mut(), &g, idx, &mut d) == 0 {
                break;
            }
            idx += 1;
            let mut req = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &mut d, std::ptr::null_mut(), 0, &mut req, std::ptr::null_mut());
            if req < 8 {
                continue;
            }
            let mut buf = vec![0u8; req as usize + 2];
            *(buf.as_mut_ptr() as *mut u32) = 8; // sizeof(SP_DEVICE_INTERFACE_DETAIL_DATA_W) on x64
            if SetupDiGetDeviceInterfaceDetailW(set, &mut d, buf.as_mut_ptr(), req, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                continue;
            }
            let wide: Vec<u16> = buf[4..].as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).take_while(|&c| c != 0).collect();
            let path_str = String::from_utf16_lossy(&wide);
            if !path_str.to_ascii_lowercase().contains("vid_1532") {
                continue;
            }
            let mut path = wide.clone();
            path.push(0);
            let h = open(&path);
            if h == INVALID_HANDLE {
                continue;
            }
            let mut a: HIDD_ATTRIBUTES = std::mem::zeroed();
            a.size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
            HidD_GetAttributes(h, &mut a);
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            let mut pp = 0isize;
            if HidD_GetPreparsedData(h, &mut pp) != 0 {
                HidP_GetCaps(pp, &mut caps);
                HidD_FreePreparsedData(pp);
            }
            CloseHandle(h);
            out.push(HidInfo { path, path_str, pid: a.pid, usage_page: caps.usage_page, usage: caps.usage, feature_len: caps.feature_len });
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}

#[derive(Debug)]
pub enum Error {
    NotFound,
    Io,
    Status(u8),
}

pub struct Device {
    h: HANDLE,
    pub tid: u8,
    pub pid: u16,
}
unsafe impl Send for Device {}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.h) };
    }
}

impl Device {
    pub fn open_path(path: &[u16], pid: u16, tid: u8) -> Option<Device> {
        let h = open(path);
        if h == INVALID_HANDLE {
            None
        } else {
            Some(Device { h, tid, pid })
        }
    }

    /// Send a command and read back the response arguments (80 bytes).
    pub fn cmd(&self, class: u8, id: u8, size: u8, args: &[u8]) -> Result<[u8; 80], Error> {
        let mut r = [0u8; REPORT_LEN];
        // r[0] = report id
        r[2] = self.tid;
        r[6] = size;
        r[7] = class;
        r[8] = id;
        r[9..9 + args.len()].copy_from_slice(args);
        let mut crc = 0u8;
        for b in &r[3..89] {
            crc ^= b;
        }
        r[89] = crc;
        unsafe {
            for _attempt in 0..3 {
                let mut req = r;
                if HidD_SetFeature(self.h, req.as_mut_ptr() as _, REPORT_LEN as u32) == 0 {
                    return Err(Error::Io);
                }
                // Wireless devices need a moment to answer.
                for _ in 0..10 {
                    std::thread::sleep(Duration::from_millis(if self.tid == 0xFF { 2 } else { 6 }));
                    let mut resp = [0u8; REPORT_LEN];
                    if HidD_GetFeature(self.h, resp.as_mut_ptr() as _, REPORT_LEN as u32) == 0 {
                        return Err(Error::Io);
                    }
                    match resp[1] {
                        0x02 if resp[7] == class && resp[8] == id => {
                            let mut a = [0u8; 80];
                            a.copy_from_slice(&resp[9..89]);
                            return Ok(a);
                        }
                        0x00..=0x02 => continue, // busy / stale
                        0x04 => break,           // timeout: resend
                        s => return Err(Error::Status(s)),
                    }
                }
            }
        }
        Err(Error::Status(0x04))
    }

    /// Battery level 0..=100.
    pub fn battery(&self) -> Result<u8, Error> {
        let a = self.cmd(0x07, 0x80, 0x02, &[])?;
        Ok(((a[1] as u32 * 100 + 127) / 255) as u8)
    }

    pub fn charging(&self) -> Result<bool, Error> {
        let a = self.cmd(0x07, 0x84, 0x02, &[])?;
        Ok(a[1] != 0)
    }

    pub fn dpi(&self) -> Result<(u16, u16), Error> {
        let a = self.cmd(0x04, 0x85, 0x07, &[0x00])?;
        Ok((u16::from_be_bytes([a[1], a[2]]), u16::from_be_bytes([a[3], a[4]])))
    }

    pub fn set_dpi(&self, x: u16, y: u16) -> Result<(), Error> {
        let [xh, xl] = x.to_be_bytes();
        let [yh, yl] = y.to_be_bytes();
        self.cmd(0x04, 0x05, 0x07, &[0x00, xh, xl, yh, yl, 0, 0]).map(|_| ())
    }

    /// Returns (active stage, list of (x,y)).
    pub fn dpi_stages(&self) -> Result<(u8, Vec<(u16, u16)>), Error> {
        let a = self.cmd(0x04, 0x86, 0x26, &[0x01])?;
        let active = a[1];
        let n = (a[2] as usize).min(5);
        let mut v = Vec::new();
        for i in 0..n {
            let o = 3 + i * 7;
            v.push((u16::from_be_bytes([a[o + 1], a[o + 2]]), u16::from_be_bytes([a[o + 3], a[o + 4]])));
        }
        Ok((active, v))
    }

    /// Write DPI stages to on-board memory. `active` is 1-based.
    pub fn set_dpi_stages(&self, active: u8, stages: &[(u16, u16)]) -> Result<(), Error> {
        let mut args = vec![0x01, active, stages.len() as u8];
        for (i, (x, y)) in stages.iter().enumerate() {
            args.push(i as u8 + 1);
            args.extend_from_slice(&x.to_be_bytes());
            args.extend_from_slice(&y.to_be_bytes());
            args.extend_from_slice(&[0, 0]);
        }
        self.cmd(0x04, 0x06, 0x26, &args).map(|_| ())
    }

    pub fn poll_rate(&self) -> Result<u16, Error> {
        let a = self.cmd(0x00, 0x85, 0x01, &[])?;
        Ok(match a[0] {
            0x01 => 1000,
            0x02 => 500,
            0x08 => 125,
            _ => 0,
        })
    }

    /// 125, 500 or 1000 Hz.
    pub fn set_poll_rate(&self, hz: u16) -> Result<(), Error> {
        let code = match hz {
            1000 => 0x01,
            500 => 0x02,
            _ => 0x08,
        };
        self.cmd(0x00, 0x05, 0x01, &[code]).map(|_| ())
    }

    /// Idle time before the mouse sleeps, in seconds.
    pub fn idle_time(&self) -> Result<u16, Error> {
        let a = self.cmd(0x07, 0x83, 0x02, &[])?;
        Ok(u16::from_be_bytes([a[0], a[1]]))
    }

    pub fn set_idle_time(&self, secs: u16) -> Result<(), Error> {
        self.cmd(0x07, 0x03, 0x02, &secs.to_be_bytes()).map(|_| ())
    }
}

/// Find the control collection of a Razer mouse and the transaction id it answers to.
pub fn find_device() -> Result<Device, Error> {
    let list = enumerate();
    for info in list.iter().filter(|i| i.feature_len as usize == REPORT_LEN) {
        for tid in [0x1F, 0xFF, 0x3F, 0x9F] {
            if let Some(d) = Device::open_path(&info.path, info.pid, tid) {
                if d.battery().is_ok() {
                    return Ok(d);
                }
            }
        }
    }
    Err(Error::NotFound)
}
