//! Read-only HID++ 2.0 probe of Logitech devices behind a LIGHTSPEED receiver:
//! lists each device's feature table and reads name + battery.
#![allow(non_snake_case)]
use std::ffi::c_void;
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
struct OVL {
    internal: usize,
    internal_high: usize,
    offset: u64,
    event: H,
}

#[link(name = "hid")]
extern "system" {
    fn HidD_GetHidGuid(g: *mut GUID);
    fn HidD_GetPreparsedData(h: H, p: *mut isize) -> u8;
    fn HidD_FreePreparsedData(p: isize) -> u8;
    fn HidP_GetCaps(p: isize, c: *mut CAPS) -> i32;
}
#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(g: *const GUID, e: *const u16, w: H, f: u32) -> H;
    fn SetupDiEnumDeviceInterfaces(s: H, i: H, g: *const GUID, n: u32, d: *mut IFD) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(s: H, d: *mut IFD, o: *mut u8, n: u32, r: *mut u32, i: H) -> i32;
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
}

fn paths() -> Vec<(String, u16, u16)> {
    let mut v = Vec::new();
    unsafe {
        let mut g: GUID = std::mem::zeroed();
        HidD_GetHidGuid(&mut g);
        let set = SetupDiGetClassDevsW(&g, std::ptr::null(), std::ptr::null_mut(), 0x12);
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
            let mut b = vec![0u8; req as usize + 2];
            *(b.as_mut_ptr() as *mut u32) = 8;
            if SetupDiGetDeviceInterfaceDetailW(set, &mut d, b.as_mut_ptr(), req, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                continue;
            }
            let w: Vec<u16> = b[4..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            let s = String::from_utf16_lossy(&w);
            if !s.to_ascii_lowercase().contains("vid_046d") {
                continue;
            }
            let mut p = w.clone();
            p.push(0);
            let h = CreateFileW(p.as_ptr(), 0, 3, std::ptr::null_mut(), 3, 0, std::ptr::null_mut());
            if h == INV {
                continue;
            }
            let mut c: CAPS = std::mem::zeroed();
            let mut pp = 0;
            if HidD_GetPreparsedData(h, &mut pp) != 0 {
                HidP_GetCaps(pp, &mut c);
                HidD_FreePreparsedData(pp);
            }
            v.push((s, c.page, c.usage));
        }
    }
    v
}

struct Dev {
    h: H,
    ev: H,
}
impl Dev {
    fn xfer(&self, dev: u8, feat: u8, func: u8, params: &[u8]) -> Option<[u8; 16]> {
        let mut r = [0u8; 20];
        r[0] = 0x11;
        r[1] = dev;
        r[2] = feat;
        r[3] = (func << 4) | 0x0A;
        r[4..4 + params.len()].copy_from_slice(params);
        unsafe {
            let mut o: OVL = std::mem::zeroed();
            o.event = self.ev;
            let mut n = 0;
            if WriteFile(self.h, r.as_ptr(), 20, &mut n, &mut o) == 0 && WaitForSingleObject(self.ev, 500) != 0 {
                CancelIo(self.h);
                return None;
            }
            let t0 = std::time::Instant::now();
            while t0.elapsed().as_millis() < 600 {
                let mut b = [0u8; 20];
                let mut o: OVL = std::mem::zeroed();
                o.event = self.ev;
                if ReadFile(self.h, b.as_mut_ptr(), 20, &mut n, &mut o) == 0 && WaitForSingleObject(self.ev, 300) != 0 {
                    CancelIo(self.h);
                    GetOverlappedResult(self.h, &mut o, &mut n, 1);
                    continue;
                }
                if b[1] != dev {
                    continue;
                }
                if b[2] == 0xFF && b[3] == feat {
                    return None;
                } // HID++ 2.0 error
                if b[0] == 0x10 && b[2] == 0x8F {
                    return None;
                } // HID++ 1.0 error
                if b[2] == feat && b[3] == r[3] {
                    let mut p = [0u8; 16];
                    p.copy_from_slice(&b[4..20]);
                    return Some(p);
                }
            }
        }
        None
    }
}

fn main() {
    let all = paths();
    let Some((p, _, _)) = all.iter().find(|(s, pg, u)| s.to_ascii_lowercase().contains("pid_c547") && *pg == 0xFF00 && *u == 2) else {
        println!("pas de collection HID++ longue");
        for a in &all {
            println!("{:04X}/{:04X} {}", a.1, a.2, a.0)
        }
        return;
    };
    let mut w: Vec<u16> = p.encode_utf16().collect();
    w.push(0);
    let h = unsafe { CreateFileW(w.as_ptr(), 0xC000_0000, 3, std::ptr::null_mut(), 3, 0x4000_0000, std::ptr::null_mut()) };
    if h == INV {
        println!("ouverture impossible");
        return;
    }
    let d = Dev { h, ev: unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) } };
    for idx in 1u8..=6 {
        let Some(fs) = d.xfer(idx, 0, 0, &[0x00, 0x01]) else { continue };
        let fsi = fs[0];
        let Some(c) = d.xfer(idx, fsi, 0, &[]) else { continue };
        println!("== appareil {idx}: {} fonctions", c[0]);
        let mut feats = Vec::new();
        for i in 0..=c[0] {
            if let Some(f) = d.xfer(idx, fsi, 1, &[i]) {
                feats.push((i, u16::from_be_bytes([f[0], f[1]])));
            }
        }
        println!("   {}", feats.iter().map(|(i, f)| format!("{i:02X}:{f:04X}")).collect::<Vec<_>>().join(" "));
        let find = |id: u16| feats.iter().find(|f| f.1 == id).map(|f| f.0);
        if let Some(ni) = find(0x0005) {
            if let Some(n) = d.xfer(idx, ni, 0, &[]) {
                let mut name = Vec::new();
                while (name.len() as u8) < n[0] {
                    let Some(part) = d.xfer(idx, ni, 1, &[name.len() as u8]) else { break };
                    name.extend(part.iter().take((n[0] as usize - name.len()).min(16)));
                }
                println!("   nom : {}", String::from_utf8_lossy(&name));
            }
        }
        if let Some(bi) = find(0x1001) {
            println!("   0x1001 tension : {:02X?}", d.xfer(idx, bi, 0, &[]).map(|b| b[..4].to_vec()));
        }
        if let Some(bi) = find(0x1004) {
            println!("   0x1004 batterie: {:02X?}", d.xfer(idx, bi, 1, &[]).map(|b| b[..4].to_vec()));
        }
        if let Some(ri) = find(0x8071) {
            let info = d.xfer(idx, ri, 0, &[0xFF, 0xFF, 0x00]);
            println!("   8071 info : {:02X?}", info.map(|b| b[..8].to_vec()));
            let zones = info.map(|b| b[2]).unwrap_or(0);
            for z in 0..zones {
                let zi = d.xfer(idx, ri, 0, &[z, 0xFF, 0x00]);
                println!("   zone {z}: {:02X?}", zi.map(|b| b[..8].to_vec()));
                let n = zi.map(|b| b[4]).unwrap_or(0);
                for e in 0..n {
                    let ei = d.xfer(idx, ri, 0, &[z, e, 0x00]);
                    println!("      effet {e}: {:02X?}", ei.map(|b| b[..10].to_vec()));
                }
            }
            println!("   8071 sw ctl (fn5 read): {:02X?}", d.xfer(idx, ri, 5, &[0x00]).map(|b| b[..6].to_vec()));
            println!("   8071 timers (fn7 read): {:02X?}", d.xfer(idx, ri, 7, &[0x00]).map(|b| b[..8].to_vec()));
        }
        if let Some(bi) = find(0x8040) {
            println!("   8040 info  : {:02X?}", d.xfer(idx, bi, 0, &[]).map(|b| b[..8].to_vec()));
            println!("   8040 bright: {:02X?}", d.xfer(idx, bi, 1, &[]).map(|b| b[..4].to_vec()));
        }
        if let Some(bi) = find(0x8100) {
            println!("   8100 info : {:02X?}", d.xfer(idx, bi, 0, &[]).map(|b| b[..12].to_vec()));
            println!("   8100 mode : {:02X?}", d.xfer(idx, bi, 2, &[]).map(|b| b[..4].to_vec()));
        }
        if let Some(bi) = find(0x1000) {
            println!("   0x1000 batterie: {:02X?}", d.xfer(idx, bi, 0, &[]).map(|b| b[..4].to_vec()));
        }
    }
}
