//! UI language: English by default, French when the Windows display language is French.
//! Set `LIGHTGEAR_LANG=en` or `fr` to force one (handy for screenshots and tests).

use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};

static FR: AtomicBool = AtomicBool::new(false);

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

/// A label in both languages: (English, French).
pub type Tr = (&'static str, &'static str);

pub fn init() {
    const LANG_FRENCH: u16 = 0x0C;
    let fr = match std::env::var("LIGHTGEAR_LANG").as_deref() {
        Ok("fr") => true,
        Ok("en") => false,
        _ => (unsafe { GetUserDefaultUILanguage() } & 0x3FF) == LANG_FRENCH,
    };
    FR.store(fr, Ordering::Relaxed);
}

pub fn is_fr() -> bool {
    FR.load(Ordering::Relaxed)
}

/// Picks the label for the current language.
pub fn tx(en: &'static str, fr: &'static str) -> &'static str {
    if is_fr() {
        fr
    } else {
        en
    }
}

pub fn tr(p: Tr) -> &'static str {
    tx(p.0, p.1)
}

/// "35%" in English, "35 %" in French.
pub fn pct(v: impl Display) -> String {
    if is_fr() {
        format!("{v} %")
    } else {
        format!("{v}%")
    }
}
