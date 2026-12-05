//! Device thread: every HID exchange with the mouse happens here, so the UI thread never
//! waits on the wireless link (≈7 ms per command, much more when the mouse is asleep).
//! The UI sends `Cmd`s; results come back as `Event`s posted to the window (WM_DEV).

use crate::razer::{self, Device, Error};
use crate::win::{PostMessageW, H};
use std::sync::mpsc::{channel, Receiver, Sender};

pub const WM_DEV: u32 = 0x8000 + 2;

pub type Stages = Vec<(u16, u16)>;

pub enum Cmd {
    /// Read battery, DPI and on-board settings. `reconnect` drops the handle first.
    Refresh {
        locked: bool,
        saved: Stages,
        reconnect: bool,
    },
    SetDpi(u16),
    /// While locked, make the single on-board stage follow the current DPI.
    LockStage(u16),
    SetLocked {
        on: bool,
        dpi: u16,
        saved: Stages,
    },
    SetPoll(u16),
    /// Seconds before the mouse sleeps.
    SetIdle(u16),
}

#[derive(Default)]
pub struct Status {
    /// Some while a handle to the receiver is open.
    pub pid: Option<u16>,
    /// Some when the mouse itself answered (awake and in range).
    pub battery: Option<u8>,
    pub charging: bool,
    pub dpi: Option<u16>,
    pub poll: Option<u16>,
    pub idle: Option<u16>,
}

pub enum Event {
    Status(Status),
    /// On-board stages captured before locking, to restore when unlocking.
    Stages(Stages),
    DpiDone(bool),
    Poll(u16),
    Idle(u16),
    /// A command failed; `gone` when the receiver itself disappeared.
    Lost {
        gone: bool,
    },
}

pub fn spawn(hwnd: H) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || Worker { hwnd, dev: None, locked: false, saved: Vec::new() }.run(rx));
    tx
}

struct Worker {
    hwnd: H,
    dev: Option<Device>,
    locked: bool,
    saved: Stages,
}

fn nearest_stage(st: &[(u16, u16)], dpi: u16) -> u8 {
    st.iter().enumerate().min_by_key(|(_, s)| (s.0 as i32 - dpi as i32).abs()).map(|(i, _)| i as u8 + 1).unwrap_or(1)
}

impl Worker {
    fn run(mut self, rx: Receiver<Cmd>) {
        while let Ok(cmd) = rx.recv() {
            self.handle(cmd);
        }
    }

    fn post(&self, e: Event) {
        let p = Box::into_raw(Box::new(e));
        if unsafe { PostMessageW(self.hwnd, WM_DEV, 0, p as isize) } == 0 {
            drop(unsafe { Box::from_raw(p) });
        }
    }

    fn fail(&mut self, e: Error) {
        let gone = matches!(e, Error::Io);
        if gone {
            self.dev = None;
        }
        self.post(Event::Lost { gone });
    }

    /// Open the mouse if needed; a fresh connection re-applies the lock setting.
    fn ensure(&mut self) -> bool {
        if self.dev.is_none() {
            if let Ok(d) = razer::find_device() {
                self.dev = Some(d);
                self.enforce_lock();
            }
        }
        self.dev.is_some()
    }

    /// Make the on-board DPI stages match the lock setting.
    fn enforce_lock(&mut self) {
        let Some(d) = &self.dev else { return };
        let Ok((_, stages)) = d.dpi_stages() else { return };
        let Ok((cur, _)) = d.dpi() else { return };
        if self.locked {
            if stages.len() > 1 {
                self.saved = stages.clone();
                self.post(Event::Stages(stages.clone()));
            }
            if stages.len() != 1 || stages[0].0 != cur {
                let _ = d.set_dpi_stages(1, &[(cur, cur)]);
                let _ = d.set_dpi(cur, cur);
            }
        } else if stages.len() <= 1 && self.saved.len() > 1 {
            let _ = d.set_dpi_stages(nearest_stage(&self.saved, cur), &self.saved);
            let _ = d.set_dpi(cur, cur);
        }
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Refresh { locked, saved, reconnect } => {
                self.locked = locked;
                self.saved = saved;
                if reconnect {
                    self.dev = None;
                }
                self.ensure();
                let mut st = Status::default();
                if let Some(d) = &self.dev {
                    st.pid = Some(d.pid);
                    match d.battery() {
                        Ok(b) => {
                            st.battery = Some(b);
                            st.charging = d.charging().unwrap_or(false);
                            st.dpi = d.dpi().ok().map(|v| v.0);
                            st.poll = d.poll_rate().ok().filter(|&v| v != 0);
                            st.idle = d.idle_time().ok();
                        }
                        Err(Error::Io) => {
                            self.dev = None;
                            st.pid = None;
                        }
                        Err(_) => {}
                    }
                }
                self.post(Event::Status(st));
            }
            Cmd::SetDpi(v) => {
                if !self.ensure() {
                    return self.post(Event::DpiDone(false));
                }
                let r = self.dev.as_ref().unwrap().set_dpi(v, v);
                match r {
                    Ok(()) => self.post(Event::DpiDone(true)),
                    Err(e) => {
                        self.post(Event::DpiDone(false));
                        self.fail(e);
                    }
                }
            }
            Cmd::LockStage(v) => {
                if let (true, Some(d)) = (self.locked, &self.dev) {
                    let _ = d.set_dpi_stages(1, &[(v, v)]);
                }
            }
            Cmd::SetLocked { on, dpi, saved } => {
                self.locked = on;
                self.saved = saved;
                if !self.ensure() {
                    return;
                }
                let d = self.dev.as_ref().unwrap();
                if on {
                    if let Ok((_, st)) = d.dpi_stages() {
                        if st.len() > 1 {
                            self.saved = st.clone();
                            self.post(Event::Stages(st));
                        }
                    }
                    let _ = d.set_dpi_stages(1, &[(dpi, dpi)]);
                    let _ = d.set_dpi(dpi, dpi);
                } else {
                    let st =
                        if self.saved.len() > 1 { self.saved.clone() } else { vec![(400, 400), (800, 800), (1600, 1600), (3200, 3200)] };
                    let _ = d.set_dpi_stages(nearest_stage(&st, dpi), &st);
                    let _ = d.set_dpi(dpi, dpi);
                }
            }
            Cmd::SetPoll(hz) => {
                if !self.ensure() {
                    return self.post(Event::Lost { gone: true });
                }
                match self.dev.as_ref().unwrap().set_poll_rate(hz) {
                    Ok(()) => self.post(Event::Poll(hz)),
                    Err(e) => self.fail(e),
                }
            }
            Cmd::SetIdle(secs) => {
                if !self.ensure() {
                    return self.post(Event::Lost { gone: true });
                }
                match self.dev.as_ref().unwrap().set_idle_time(secs) {
                    Ok(()) => self.post(Event::Idle(secs)),
                    Err(e) => self.fail(e),
                }
            }
        }
    }
}
