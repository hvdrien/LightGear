//! Read-only: which lighting / low-power commands does the mouse answer?
#[path = "../src/razer.rs"]
mod razer;

fn main() {
    let d = razer::find_device().expect("souris introuvable");
    let show = |name: &str, r: Result<[u8; 80], razer::Error>| match r {
        Ok(a) => println!("{name:<28} OK  {:02X?}", &a[..4]),
        Err(e) => println!("{name:<28} --  {e:?}"),
    };
    show("low batt threshold 07/81", d.cmd(0x07, 0x81, 0x01, &[]));
    show("low power mode? 07/8E", d.cmd(0x07, 0x8E, 0x01, &[]));
    for led in [0x00u8, 0x01, 0x03, 0x04, 0x05, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10] {
        show(&format!("led {led:02X} state 03/80"), d.cmd(0x03, 0x80, 0x03, &[0x01, led]));
        show(&format!("led {led:02X} bright 03/83"), d.cmd(0x03, 0x83, 0x03, &[0x01, led]));
        show(&format!("led {led:02X} ext bright 0F/84"), d.cmd(0x0F, 0x84, 0x03, &[0x01, led]));
    }
}
