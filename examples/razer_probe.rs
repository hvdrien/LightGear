#[path = "../src/razer.rs"]
mod razer;

fn main() {
    let d = razer::find_device().expect("souris introuvable");
    let w = std::env::args().nth(1);
    println!("poll 00/85 : {:?}", d.cmd(0x00, 0x85, 0x01, &[]).map(|a| a[..4].to_vec()));
    println!("poll2 00/C0: {:?}", d.cmd(0x00, 0xC0, 0x01, &[]).map(|a| a[..4].to_vec()));
    println!("idle 07/83 : {:?}", d.cmd(0x07, 0x83, 0x02, &[]).map(|a| a[..4].to_vec()));
    if w.as_deref() == Some("write") {
        let old_p = d.cmd(0x00, 0x85, 0x01, &[]).unwrap()[0];
        let old_i = d.cmd(0x07, 0x83, 0x02, &[]).unwrap();
        println!("set poll 500 : {:?}", d.cmd(0x00, 0x05, 0x01, &[0x02]).map(|_| ()));
        println!("lu           : {:?}", d.cmd(0x00, 0x85, 0x01, &[]).map(|a| a[0]));
        println!("restore poll : {:?}", d.cmd(0x00, 0x05, 0x01, &[old_p]).map(|_| ()));
        println!("lu           : {:?}", d.cmd(0x00, 0x85, 0x01, &[]).map(|a| a[0]));
        println!("set idle 120 : {:?}", d.cmd(0x07, 0x03, 0x02, &[0x00, 0x78]).map(|_| ()));
        println!("lu           : {:?}", d.cmd(0x07, 0x83, 0x02, &[]).map(|a| a[..2].to_vec()));
        println!("restore idle : {:?}", d.cmd(0x07, 0x03, 0x02, &old_i[..2]).map(|_| ()));
        println!("lu           : {:?}", d.cmd(0x07, 0x83, 0x02, &[]).map(|a| a[..2].to_vec()));
    }
}
