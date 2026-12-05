//! Keyboard lighting experiments. `logitest` = read-only state; `logitest <step>...` runs steps.
#[path = "../src/logi.rs"]
mod logi;
use logi::Effect;

fn main() {
    let k = logi::find_keyboard().expect("clavier introuvable");
    println!("{}", k.describe());
    let state = |k: &logi::Keyboard| {
        println!("  batterie {:?} | luminosité {:?} | sw {:02X?}", k.battery(), k.brightness(), k.sw_control());
    };
    state(&k);
    for a in std::env::args().skip(1) {
        let t = std::time::Instant::now();
        let r = match a.as_str() {
            "red" => k.set_effect(Effect::Fixed(0xFF0000)),
            "green" => k.set_effect(Effect::Fixed(0x00FF00)),
            "blue" => k.set_effect(Effect::Fixed(0x0000FF)),
            "white" => k.set_effect(Effect::Fixed(0xFFFFFF)),
            "off" => k.set_effect(Effect::Off),
            "cycle" => k.set_effect(Effect::Cycle(5000)),
            "wave" => k.set_effect(Effect::Wave(5000)),
            "claim" => k.set_sw_control(3, 7),
            "release" => k.set_sw_control(0, 0),
            s if s.starts_with("claim") && s.len() > 5 => k.set_sw_control(3, s[5..].parse().unwrap_or(7)),
            s if s.starts_with("listen") => {
                let secs: u64 = s[6..].parse().unwrap_or(90);
                let t0 = std::time::Instant::now();
                while t0.elapsed().as_secs() < secs {
                    if let Some(b) = k.read_report(1000) {
                        println!("  {:6.1}s  {:02X?}  feat={:04X?}", t0.elapsed().as_secs_f32(), &b[..12], k.feature_of(b[2]));
                    }
                }
                Ok(())
            }
            // Host-side power management: idle → dim, +30 s → sleep, activity → restore.
            s if s.starts_with("power") => {
                let secs: u64 = s[5..].parse().unwrap_or(150);
                let t0 = std::time::Instant::now();
                let mut idle_at: Option<std::time::Instant> = None;
                let mut sleeping = false;
                let now = |t0: std::time::Instant| t0.elapsed().as_secs_f32();
                println!("  {:6.1}s claim(3,4) {:?} white {:?}", now(t0), k.set_sw_control(3, 4), k.set_effect(Effect::Fixed(0xFFFFFF)));
                while t0.elapsed().as_secs() < secs {
                    if let (Some(t), false) = (idle_at, sleeping) {
                        if t.elapsed().as_secs() >= 30 {
                            println!("  {:6.1}s SLEEP fn8(3) {:?}", now(t0), k.set_power_mode(3));
                            sleeping = true;
                        }
                    }
                    let Some(b) = k.read_report(500) else { continue };
                    match k.activity_event(&b) {
                        Some(false) if idle_at.is_none() => {
                            println!(
                                "  {:6.1}s IDLE → sw(3,2) {:?} dim {:?}",
                                now(t0),
                                k.set_sw_control(3, 2),
                                k.set_effect(Effect::Fixed(0x404040))
                            );
                            idle_at = Some(std::time::Instant::now());
                        }
                        Some(true) if idle_at.is_some() => {
                            let w = if sleeping { format!("{:?}", k.set_power_mode(1)) } else { "-".into() };
                            println!(
                                "  {:6.1}s ACTIVE → wake {} sw(3,4) {:?} white {:?}",
                                now(t0),
                                w,
                                k.set_sw_control(3, 4),
                                k.set_effect(Effect::Fixed(0xFFFFFF))
                            );
                            idle_at = None;
                            sleeping = false;
                        }
                        Some(a) => println!("  {:6.1}s (répétition {})", now(t0), if a { "actif" } else { "inactif" }),
                        None => {}
                    }
                }
                Ok(())
            }
            "timers" => k.timers().map(|t| println!("  timers idle={}s sleep={}s", t.0, t.1)),
            "b50" => k.set_brightness(50),
            "b100" => k.set_brightness(100),
            s if s.starts_with("sleep") => {
                std::thread::sleep(std::time::Duration::from_secs(s[5..].parse().unwrap_or(4)));
                Ok(())
            }
            s => {
                println!("étape inconnue {s}");
                Ok(())
            }
        };
        println!("{a:<8} {:?} ({} ms)", r, t.elapsed().as_millis());
    }
    if std::env::args().len() > 1 {
        state(&k);
    }
}
