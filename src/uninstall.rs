//! "Uninstall…" in the tray menus: removes everything LightGear put on the PC
//! (start-up entry, settings, Start menu shortcut and, when it lives in the standard
//! per-user folder, the program itself), then quits.

use crate::i18n::tx;
use crate::win::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Set once the user confirmed: nothing must write the settings back after that.
static DONE: AtomicBool = AtomicBool::new(false);

pub fn done() -> bool {
    DONE.load(Ordering::Relaxed)
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: H, text: *const u16, caption: *const u16, flags: u32) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(hwnd: H, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> H;
}
const MB_YESNO: u32 = 0x4;
const MB_ICONQUESTION: u32 = 0x20;
const MB_DEFBUTTON2: u32 = 0x100;
const IDYES: i32 = 6;

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

/// Folder of the running exe, only when it is `%LOCALAPPDATA%\Programs\LightGear`:
/// the one folder we may delete without asking where the user put the file.
fn install_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    let expected = env_path("LOCALAPPDATA")?.join("Programs").join(crate::APP_NAME);
    let same = |a: &Path, b: &Path| a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase();
    same(&dir, &expected).then_some(dir)
}

pub fn run(hwnd: H) {
    let dir = install_dir();
    let mut msg = String::from(if dir.is_some() {
        tx(
            "This removes LightGear from this PC: start-up entry, settings, shortcut and program folder.",
            "Ceci retire LightGear de ce PC : lancement au démarrage, réglages, raccourci et dossier du programme.",
        )
    } else {
        tx(
            "This removes LightGear's start-up entry, settings and shortcut from this PC.",
            "Ceci retire de ce PC le lancement au démarrage, les réglages et le raccourci de LightGear.",
        )
    });
    msg += tx("\nThe keyboard goes back to its built-in lighting.", "\nLe clavier reprend son éclairage intégré.");
    if dir.is_none() {
        if let Ok(exe) = std::env::current_exe() {
            msg += &format!(
                "{}{}",
                tx("\n\nDelete the program file yourself afterwards:\n", "\n\nSupprime ensuite toi-même le fichier du programme :\n"),
                exe.display()
            );
        }
    }
    msg += tx("\n\nUninstall now?", "\n\nDésinstaller maintenant ?");
    let title = tx("Uninstall LightGear", "Désinstaller LightGear");
    let r = unsafe { MessageBoxW(hwnd, wide(&msg).as_ptr(), wide(title).as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) };
    if r != IDYES {
        return;
    }
    DONE.store(true, Ordering::Relaxed);
    crate::set_autostart(false);
    if let Some(appdata) = env_path("APPDATA") {
        // The settings folder only ever holds config.txt.
        let _ = std::fs::remove_file(crate::config_path());
        let _ = std::fs::remove_dir(appdata.join(crate::APP_NAME));
        let _ = std::fs::remove_file(appdata.join("Microsoft\\Windows\\Start Menu\\Programs").join(format!("{}.lnk", crate::APP_NAME)));
    }
    if let (Some(dir), Some(sys)) = (dir, env_path("SystemRoot")) {
        // A running exe cannot delete itself: a hidden cmd waits for this process to exit
        // (about 3 s), then removes the folder.
        let cmd = wide(&sys.join("System32\\cmd.exe").to_string_lossy());
        let args = wide(&format!("/c ping -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display()));
        let cwd = wide(&sys.to_string_lossy());
        const SW_HIDE: i32 = 0;
        unsafe { ShellExecuteW(0, wide("open").as_ptr(), cmd.as_ptr(), args.as_ptr(), cwd.as_ptr(), SW_HIDE) };
    }
    unsafe { DestroyWindow(hwnd) };
}
