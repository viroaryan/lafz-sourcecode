//! The talk key: hold to talk, double-tap to talk hands-free, Esc to throw it away.
//! `Keys` decides what a key event means and knows nothing of Windows; the hook below feeds it.
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Start,
    /// Keep going after the key is let go.
    Lock,
    Stop,
    Cancel,
}

const CTRL: [u32; 3] = [0x11, 0xA2, 0xA3];
const WIN: [u32; 2] = [0x5B, 0x5C];
const ESC: u32 = 0x1B;
const TAP: u64 = 300;
const DOUBLE: u64 = 450;

#[derive(Default)]
pub struct Keys {
    combo: Combo,
    ctrl: bool,
    win: bool,
    down: bool,
    since: u64,
    tapped: Option<u64>,
    recording: bool,
    locked: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Combo {
    #[default]
    CtrlWin,
    One(u32),
}

impl Keys {
    pub fn set(&mut self, name: &str) {
        let combo = match name {
            "right-alt" => Combo::One(0xA5),
            "right-ctrl" => Combo::One(0xA3),
            "f8" => Combo::One(0x77),
            _ => Combo::CtrlWin,
        };
        *self = Keys { combo, recording: self.recording, locked: self.recording, ..Default::default() };
    }

    /// The recording ended some other way (the button, an error).
    pub fn ended(&mut self) {
        self.recording = false;
        self.locked = false;
    }
    /// One key event at `t` ms. Returns what to do, and whether other programs should not see the key.
    pub fn event(&mut self, vk: u32, down: bool, t: u64) -> (Option<Act>, bool) {
        if vk == ESC && down && self.recording {
            self.ended();
            return (Some(Act::Cancel), true);
        }
        let (ours, now, hide) = match self.combo {
            Combo::CtrlWin => {
                if CTRL.contains(&vk) {
                    self.ctrl = down;
                } else if WIN.contains(&vk) {
                    self.win = down;
                }
                (CTRL.contains(&vk) || WIN.contains(&vk), self.ctrl && self.win, false)
            }
            Combo::One(k) => (vk == k, if vk == k { down } else { self.down }, vk == k),
        };
        if !ours {
            // Ctrl + Win + arrow is a Windows shortcut, not talking
            if down && self.down && self.recording && !self.locked && self.combo == Combo::CtrlWin {
                self.ended();
                return (Some(Act::Cancel), false);
            }
            return (None, false);
        }
        let was = std::mem::replace(&mut self.down, now);
        let act = match (was, now) {
            (false, true) => {
                self.since = t;
                if self.recording && self.locked {
                    self.ended();
                    self.tapped = None;
                    // this press only stops; its release means nothing
                    self.since = u64::MAX;
                    Some(Act::Stop)
                } else if self.recording {
                    // second tap: the first one is still being recorded
                    self.locked = true;
                    self.tapped = None;
                    Some(Act::Lock)
                } else {
                    self.recording = true;
                    Some(Act::Start)
                }
            }
            (true, false) if self.recording && !self.locked && self.since != u64::MAX => {
                if t.saturating_sub(self.since) < TAP {
                    // maybe the first half of a double tap: `tick` ends it if not
                    self.tapped = Some(t);
                    None
                } else {
                    self.ended();
                    Some(Act::Stop)
                }
            }
            _ => None,
        };
        (act, hide)
    }

    /// Called now and then: a single tap is not a dictation.
    pub fn tick(&mut self, t: u64) -> Option<Act> {
        if self.tapped.is_some_and(|a| t.saturating_sub(a) > DOUBLE) {
            self.tapped = None;
            if self.recording && !self.locked && !self.down {
                self.ended();
                return Some(Act::Cancel);
            }
        }
        None
    }
}

pub fn keys() -> &'static Mutex<Keys> {
    static K: OnceLock<Mutex<Keys>> = OnceLock::new();
    K.get_or_init(Default::default)
}

type Handler = Box<dyn Fn(Act) + Send + Sync>;
static HANDLER: OnceLock<Handler> = OnceLock::new();

fn now() -> u64 {
    static T: OnceLock<Instant> = OnceLock::new();
    T.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Watches the keyboard on its own thread.
pub fn watch(f: impl Fn(Act) + Send + Sync + 'static) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let _ = HANDLER.set(Box::new(f));
    now();
    std::thread::spawn(|| unsafe {
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0);
        if let Err(e) = &hook {
            eprintln!("keyboard hook: {e}");
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
    });
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(60));
        let a = keys().lock().unwrap().tick(now());
        if let (Some(a), Some(h)) = (a, HANDLER.get()) {
            h(a);
        }
    });
}

unsafe extern "system" fn hook(code: i32, w: windows::Win32::Foundation::WPARAM, l: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::*;
    if code >= 0 {
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        // our own pasting is not the user; keys sent by remappers and on-screen keyboards are
        if k.dwExtraInfo != crate::insert::OURS {
            let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let (act, hide) = keys().lock().unwrap().event(k.vkCode, down, now());
            if let (Some(a), Some(h)) = (act, HANDLER.get()) {
                h(a);
                if matches!(a, Act::Start | Act::Lock) && WIN.contains(&k.vkCode) || matches!(a, Act::Start) && CTRL.contains(&k.vkCode) {
                    // a key nobody uses, so that letting go of Win does not open the Start menu
                    crate::insert::tap(0xE8);
                }
            }
            if hide {
                return windows::Win32::Foundation::LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Act::*;
    const C: u32 = 0xA2;
    const W: u32 = 0x5B;
    fn run(k: &mut Keys, ev: &[(u32, bool, u64)]) -> Vec<Act> {
        ev.iter().filter_map(|e| k.event(e.0, e.1, e.2).0).collect()
    }
    #[test]
    fn hold_to_talk() {
        let mut k = Keys::default();
        // key repeat while held changes nothing
        assert_eq!(run(&mut k, &[(C, true, 0), (W, true, 10), (W, true, 500), (W, true, 540), (W, false, 2000), (C, false, 2010)]), [Start, Stop]);
        assert_eq!(run(&mut k, &[(W, true, 3000), (C, true, 3010), (C, false, 5000), (W, false, 5010)]), [Start, Stop]);
    }
    #[test]
    fn double_tap_is_hands_free() {
        let mut k = Keys::default();
        assert_eq!(run(&mut k, &[(C, true, 0), (W, true, 10), (W, false, 100), (C, false, 105)]), [Start]);
        assert_eq!(k.tick(300), None);
        assert_eq!(run(&mut k, &[(C, true, 310), (W, true, 320), (W, false, 420), (C, false, 425)]), [Lock]);
        assert_eq!(k.tick(5000), None);
        assert_eq!(run(&mut k, &[(C, true, 9000), (W, true, 9010), (W, false, 9100), (C, false, 9110)]), [Stop]);
        assert_eq!(k.tick(20000), None);
    }
    #[test]
    fn one_tap_is_nothing() {
        let mut k = Keys::default();
        assert_eq!(run(&mut k, &[(C, true, 0), (W, true, 10), (W, false, 100), (C, false, 105)]), [Start]);
        assert_eq!(k.tick(700), Some(Cancel));
        assert_eq!(run(&mut k, &[(C, true, 1000), (W, true, 1010), (W, false, 2000)]), [Start, Stop]);
    }
    #[test]
    fn windows_shortcuts_and_escape() {
        let mut k = Keys::default();
        assert_eq!(run(&mut k, &[(C, true, 0), (W, true, 10), (0x27, true, 200), (0x27, false, 250), (W, false, 300)]), [Start, Cancel]);
        assert_eq!(run(&mut k, &[(C, false, 400), (0x1B, true, 500)]), []);
        assert_eq!(run(&mut k, &[(C, true, 1000), (W, true, 1010), (0x1B, true, 1500), (W, false, 2000)]), [Start, Cancel]);
    }
    #[test]
    fn single_key() {
        let mut k = Keys::default();
        k.set("right-alt");
        assert_eq!(k.event(0xA5, true, 0), (Some(Start), true));
        assert_eq!(k.event(0x41, true, 100), (None, false));
        assert_eq!(k.event(0xA5, false, 900), (Some(Stop), true));
    }
}
