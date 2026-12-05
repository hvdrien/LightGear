//! Keyboard thread: owns the HID++ connection to the Logitech keyboard, keeps the requested
//! lighting applied (re-claiming it after the keyboard was switched off and on), and does the
//! power saving G HUB used to do: the firmware only *reports* inactivity, so the host dims the
//! backlight on "idle" and fades it out a few minutes later, then restores it on the next key.
//! A second thread blocks on the HID handle for those activity reports (0 % CPU while waiting).

use crate::logi::{self, Effect, Error, Keyboard};
use crate::win::{PostMessageW, H};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub const WM_KDEV: u32 = 0x8000 + 3;

/// Fade the lighting out this long after the keyboard reported inactivity (G HUB: 300 s
/// total, inactivity is reported after 60 s).
const SLEEP_AFTER_IDLE: Duration = Duration::from_secs(240);

pub enum KCmd {
    Refresh,
    Apply(Effect),
    SetPowerSave(bool),
    /// Give the lighting back to the keyboard's own on-board effect (app exit).
    Release(Sender<()>),
    /// From the listener thread.
    Activity(bool),
    ListenerDied,
}

pub enum KEvent {
    Status { name: String, battery: Option<(u8, bool)> },
    Lost,
}

pub fn spawn(hwnd: H, power_save: bool) -> Sender<KCmd> {
    let (tx, rx) = channel();
    let me = tx.clone();
    std::thread::spawn(move || {
        KWorker {
            hwnd,
            tx: me,
            dev: None,
            effect: None,
            applied: false,
            power_save,
            state: Power::Active,
            idle_at: None,
            dimmed_from: None,
            listening: false,
        }
        .run(rx)
    });
    tx
}

#[derive(PartialEq, Clone, Copy)]
enum Power {
    Active,
    Idle,
    Sleeping,
}

struct KWorker {
    hwnd: H,
    tx: Sender<KCmd>,
    dev: Option<Keyboard>,
    effect: Option<Effect>,
    /// The current effect is known to be on the keyboard.
    applied: bool,
    power_save: bool,
    state: Power,
    idle_at: Option<Instant>,
    /// Brightness before dimming, to restore.
    dimmed_from: Option<u8>,
    listening: bool,
}

impl KWorker {
    fn run(mut self, rx: Receiver<KCmd>) {
        loop {
            // Only wake up on our own when a fade-out is due.
            let cmd = match (self.state, self.idle_at) {
                (Power::Idle, Some(t)) => match rx.recv_timeout(SLEEP_AFTER_IDLE.saturating_sub(t.elapsed())) {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                _ => match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => return,
                },
            };
            match cmd {
                None => self.sleep(),
                Some(c) => {
                    if self.handle(c) {
                        return;
                    }
                }
            }
        }
    }

    fn post(&self, e: KEvent) {
        let p = Box::into_raw(Box::new(e));
        if unsafe { PostMessageW(self.hwnd, WM_KDEV, 0, p as isize) } == 0 {
            drop(unsafe { Box::from_raw(p) });
        }
    }

    fn ensure(&mut self) -> bool {
        if self.dev.is_none() {
            self.dev = logi::find_keyboard();
            self.applied = false;
            self.state = Power::Active;
            self.idle_at = None;
        }
        if let (Some(d), false) = (&self.dev, self.listening) {
            if let Some(l) = d.listener() {
                self.listening = true;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    while let Some(ev) = l.next_activity() {
                        if tx.send(KCmd::Activity(ev)).is_err() {
                            return;
                        }
                    }
                    let _ = tx.send(KCmd::ListenerDied);
                });
            }
        }
        self.dev.is_some()
    }

    fn drop_dev(&mut self) {
        self.dev = None;
        self.applied = false;
        self.post(KEvent::Lost);
    }

    /// Software control with the flags for the current power state: firmware watches for
    /// inactivity while active (4) and for activity while idle (2).
    fn claim(&self, d: &Keyboard) -> Result<(), Error> {
        d.set_sw_control(3, if self.state == Power::Active { 4 } else { 2 })
    }

    fn apply(&mut self) {
        let Some(e) = self.effect else { return };
        if !self.ensure() {
            return;
        }
        let d = self.dev.as_ref().unwrap();
        let r = self.claim(d).and_then(|_| d.set_effect(e));
        match r {
            Ok(()) => self.applied = true,
            Err(Error::Io) => self.drop_dev(),
            Err(_) => self.applied = false,
        }
    }

    fn sleep(&mut self) {
        self.idle_at = None;
        if self.state != Power::Idle {
            return;
        }
        if let Some(d) = &self.dev {
            if d.set_power_mode(3).is_ok() {
                self.state = Power::Sleeping;
            }
        }
    }

    fn on_activity(&mut self, active: bool) {
        let Some(d) = &self.dev else { return };
        if !active {
            if self.state != Power::Active || !self.power_save || !self.applied {
                return;
            }
            self.state = Power::Idle;
            self.idle_at = Some(Instant::now());
            let _ = self.claim(d);
            // Dim through the global brightness so colours stay true (scaling a colour down
            // shifts its hue on these LEDs).
            if let Ok(b) = d.brightness() {
                if b > 10 && d.set_brightness(b / 2).is_ok() {
                    self.dimmed_from = Some(b);
                }
            }
        } else {
            if self.state == Power::Active {
                return;
            }
            let was_sleeping = self.state == Power::Sleeping;
            self.state = Power::Active;
            self.idle_at = None;
            if was_sleeping {
                let _ = d.set_power_mode(1);
            }
            let _ = self.claim(d);
            if let Some(b) = self.dimmed_from.take() {
                let _ = d.set_brightness(b);
            }
            if was_sleeping {
                if let Some(e) = self.effect {
                    let _ = d.set_effect(e);
                }
            }
        }
    }

    fn wake_up(&mut self) {
        if self.state == Power::Active {
            return;
        }
        self.on_activity(true);
    }

    /// Returns true when the thread should stop.
    fn handle(&mut self, cmd: KCmd) -> bool {
        match cmd {
            KCmd::Refresh => {
                if !self.ensure() {
                    self.post(KEvent::Lost);
                    return false;
                }
                let d = self.dev.as_ref().unwrap();
                match d.battery() {
                    Ok((pct, charging, _)) => {
                        // Switched off and on again (or taken by another app): claim again.
                        let ours = matches!(d.sw_control(), Ok([_, 3, _]));
                        let name = d.name.clone();
                        if !ours {
                            self.applied = false;
                            self.state = Power::Active;
                            self.idle_at = None;
                            self.dimmed_from = None;
                        }
                        self.post(KEvent::Status { name, battery: Some((pct, charging)) });
                        if !self.applied {
                            self.apply();
                        }
                    }
                    Err(Error::Io) => self.drop_dev(),
                    // Switched off / out of range: the receiver is there, the keyboard is not.
                    Err(_) => {
                        self.applied = false;
                        let name = d.name.clone();
                        self.post(KEvent::Status { name, battery: None });
                    }
                }
            }
            KCmd::Apply(e) => {
                self.effect = Some(e);
                self.wake_up();
                self.apply();
            }
            KCmd::SetPowerSave(on) => {
                self.power_save = on;
                if !on {
                    self.wake_up();
                }
            }
            KCmd::Release(ack) => {
                if let Some(d) = &self.dev {
                    if let Some(b) = self.dimmed_from.take() {
                        let _ = d.set_brightness(b);
                    }
                    if self.state == Power::Sleeping {
                        let _ = d.set_power_mode(1);
                    }
                    let _ = d.set_sw_control(0, 0);
                }
                let _ = ack.send(());
                return true;
            }
            KCmd::Activity(a) => self.on_activity(a),
            KCmd::ListenerDied => {
                self.listening = false;
                self.drop_dev();
            }
        }
        false
    }
}
