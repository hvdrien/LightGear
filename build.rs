//! Embeds the Windows resources (icon, version information, manifest) into the exe.
//!
//! No resource compiler and no crate: the compiled `.res` file is written here byte by
//! byte and handed to the MSVC linker, which accepts `.res` files as plain inputs.

use std::path::PathBuf;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
const LANG_EN_US: u16 = 0x0409;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/lightgear.ico");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let mut res = Vec::new();
    entry(&mut res, 0, 0, 0, 0, &[]); // a .res file starts with an empty entry

    // Icon: one RT_ICON per image of the .ico, plus the RT_GROUP_ICON directory (id 1,
    // the one Explorer shows).
    let ico = std::fs::read("assets/lightgear.ico").expect("assets/lightgear.ico");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend((count as u16).to_le_bytes());
    for i in 0..count {
        let d = &ico[6 + 16 * i..6 + 16 * (i + 1)];
        let size = u32::from_le_bytes([d[8], d[9], d[10], d[11]]) as usize;
        let offset = u32::from_le_bytes([d[12], d[13], d[14], d[15]]) as usize;
        let id = (i + 1) as u16;
        entry(&mut res, RT_ICON, id, 0x1010, LANG_EN_US, &ico[offset..offset + size]);
        group.extend(&d[..12]); // width, height, colours, reserved, planes, bit count, size
        group.extend(id.to_le_bytes());
    }
    entry(&mut res, RT_GROUP_ICON, 1, 0x1030, LANG_EN_US, &group);

    entry(&mut res, RT_VERSION, 1, 0x0030, LANG_EN_US, &version_info());

    let version = format!("{}.0", std::env::var("CARGO_PKG_VERSION").unwrap().split('-').next().unwrap());
    let manifest = MANIFEST.replace("{version}", &version);
    entry(&mut res, RT_MANIFEST, 1, 0x0030, LANG_EN_US, manifest.as_bytes());

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("lightgear.res");
    std::fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
    // Our manifest replaces the one the linker would otherwise generate.
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}

/// One resource with an ordinal type and name (header of 32 bytes), padded to 4 bytes.
fn entry(res: &mut Vec<u8>, ty: u16, name: u16, flags: u16, lang: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes());
    res.extend([0xFF, 0xFF]);
    res.extend(ty.to_le_bytes());
    res.extend([0xFF, 0xFF]);
    res.extend(name.to_le_bytes());
    res.extend(0u32.to_le_bytes()); // data version
    res.extend(flags.to_le_bytes());
    res.extend(lang.to_le_bytes());
    res.extend(0u32.to_le_bytes()); // version
    res.extend(0u32.to_le_bytes()); // characteristics
    res.extend(data);
    pad4(res);
}

fn pad4(b: &mut Vec<u8>) {
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect()
}

/// A VS_VERSIONINFO node: header, key, value, then the children, each 4-byte aligned.
fn node(key: &str, value: &[u8], value_len: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0, 0];
    b.extend(value_len.to_le_bytes());
    b.extend((text as u16).to_le_bytes());
    b.extend(utf16z(key));
    pad4(&mut b);
    b.extend(value);
    for c in children {
        pad4(&mut b);
        b.extend(c);
    }
    let len = b.len() as u16;
    b[..2].copy_from_slice(&len.to_le_bytes());
    b
}

fn version_info() -> Vec<u8> {
    let part = |k: &str| std::env::var(k).unwrap().parse::<u16>().unwrap_or(0) as u32;
    let (major, minor, patch) = (part("CARGO_PKG_VERSION_MAJOR"), part("CARGO_PKG_VERSION_MINOR"), part("CARGO_PKG_VERSION_PATCH"));
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();

    let mut fixed = Vec::new();
    for v in [
        0xFEEF_04BD,           // signature
        0x0001_0000,           // structure version
        (major << 16) | minor, // file version
        patch << 16,
        (major << 16) | minor, // product version
        patch << 16,
        0x3F,        // flags mask
        0,           // flags
        0x0004_0004, // VOS_NT_WINDOWS32
        1,           // VFT_APP
        0,
        0,
        0,
    ] {
        fixed.extend(v.to_le_bytes());
    }

    let strings = [
        ("CompanyName", "LightGear contributors"),
        ("FileDescription", "LightGear"),
        ("FileVersion", version.as_str()),
        ("InternalName", "lightgear"),
        ("LegalCopyright", "© 2026 LightGear contributors. GPL-3.0-or-later."),
        ("OriginalFilename", "lightgear.exe"),
        ("ProductName", "LightGear"),
        ("ProductVersion", version.as_str()),
        ("Comments", "Lightweight tray app for Razer mice and Logitech keyboards."),
    ];
    let strings: Vec<Vec<u8>> =
        strings.iter().map(|(k, v)| node(k, &utf16z(v), (v.encode_utf16().count() + 1) as u16, true, &[])).collect();
    let table = node("040904B0", &[], 0, true, &strings); // en-US, UTF-16
    let string_info = node("StringFileInfo", &[], 0, true, &[table]);
    let translation = node("Translation", &[0x09, 0x04, 0xB0, 0x04], 4, false, &[]);
    let var_info = node("VarFileInfo", &[], 0, true, &[translation]);
    node("VS_VERSION_INFO", &fixed, fixed.len() as u16, false, &[string_info, var_info])
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="LightGear" version="{version}" processorArchitecture="*"/>
  <description>LightGear</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <!-- Windows 10 and 11 -->
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>
"#;
