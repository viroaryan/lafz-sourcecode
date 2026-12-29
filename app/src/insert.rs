//! Puts finished text where the cursor is, in whatever program is in front.
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Marks the key events that Lafz sends.
pub const OURS: usize = 0x4C41_465A;

fn key(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OURS } } }
}
fn send(k: &[INPUT]) -> bool {
    unsafe { SendInput(k, size_of::<INPUT>() as i32) as usize == k.len() }
}
pub fn tap(vk: u16) {
    send(&[key(vk, 0, KEYBD_EVENT_FLAGS(0)), key(vk, 0, KEYEVENTF_KEYUP)]);
}

/// Waits until the user's fingers are off Ctrl, Win, Alt and Shift, which would turn our keys into shortcuts.
fn hands_off() {
    let mut t = Instant::now();
    while t.elapsed() < Duration::from_millis(700) {
        // already holding the talk key for the next dictation: wait for that to end
        if crate::worker::TALKING.load(std::sync::atomic::Ordering::Relaxed) {
            t = Instant::now();
        }
        if ![0x10, 0x11, 0x12, 0x5B, 0x5C].iter().any(|&k| unsafe { GetAsyncKeyState(k) } as u16 & 0x8000 != 0) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct Clip;
impl Clip {
    fn open() -> Option<Clip> {
        for _ in 0..25 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Clip);
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        None
    }
    unsafe fn put(&self, format: u32, bytes: &[u8]) -> bool {
        unsafe {
            let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) else { return false };
            let p = GlobalLock(h) as *mut u8;
            if p.is_null() {
                return false;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(h);
            SetClipboardData(format, Some(HANDLE(h.0))).is_ok()
        }
    }
    /// Everything on the clipboard that is plain memory: text, HTML, images, file lists.
    unsafe fn all(&self) -> Vec<(u32, Vec<u8>)> {
        let mut out = vec![];
        let mut f = 0;
        let mut total = 0;
        loop {
            f = unsafe { EnumClipboardFormats(f) };
            if f == 0 {
                return out;
            }
            // these are handles to drawings, not memory; Windows makes them again from the others
            if matches!(f, 2 | 3 | 9 | 14 | 0x80..=0x8E | 0x300..=0x3FF) {
                continue;
            }
            unsafe {
                let Ok(h) = GetClipboardData(f) else { continue };
                let g = HGLOBAL(h.0);
                let n = GlobalSize(g);
                let p = GlobalLock(g) as *const u8;
                if p.is_null() {
                    continue;
                }
                total += n;
                if total < 64 << 20 {
                    out.push((f, std::slice::from_raw_parts(p, n).to_vec()));
                }
                let _ = GlobalUnlock(g);
            }
        }
    }
}
impl Drop for Clip {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn wide(s: &str) -> Vec<u8> {
    s.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).flat_map(|u| u.to_le_bytes()).collect()
}

pub fn copy(text: &str) -> Result<(), String> {
    let c = Clip::open().ok_or("The clipboard is busy in another program. Try again.")?;
    unsafe {
        EmptyClipboard().map_err(|e| e.to_string())?;
        c.put(13, &wide(text)).then_some(()).ok_or("Windows did not accept the text.".into())
    }
}

pub fn paste(text: &str) -> Result<(), String> {
    hands_off();
    let saved = {
        let c = Clip::open().ok_or("The clipboard is busy in another program.")?;
        unsafe {
            let saved = c.all();
            EmptyClipboard().map_err(|e| e.to_string())?;
            if !c.put(13, &wide(text)) {
                return Err("Windows did not accept the text.".into());
            }
            // keep dictations out of the Win+V history and clipboard managers
            for name in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] {
                c.put(RegisterClipboardFormatW(name), &0u32.to_le_bytes());
            }
            saved
        }
    };
    let ours = unsafe { GetClipboardSequenceNumber() };
    let none = KEYBD_EVENT_FLAGS(0);
    if !send(&[key(0x11, 0, none), key(0x56, 0, none), key(0x56, 0, KEYEVENTF_KEYUP), key(0x11, 0, KEYEVENTF_KEYUP)]) {
        return Err("Windows blocked typing into this window.".into());
    }
    // give the program time to read it, then put back what the user had copied
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        if unsafe { GetClipboardSequenceNumber() } != ours {
            return;
        }
        if let Some(c) = Clip::open() {
            unsafe {
                let _ = EmptyClipboard();
                for (f, b) in &saved {
                    c.put(*f, b);
                }
            }
        }
    });
    Ok(())
}

/// Types the text key by key, for programs that do not take a paste.
pub fn type_out(text: &str) -> Result<(), String> {
    hands_off();
    let mut k = vec![];
    for u in text.encode_utf16() {
        if u == 10 {
            // Shift+Enter: a new line, not "send"
            k.extend([key(0x10, 0, KEYBD_EVENT_FLAGS(0)), key(0x0D, 0, KEYBD_EVENT_FLAGS(0)), key(0x0D, 0, KEYEVENTF_KEYUP), key(0x10, 0, KEYEVENTF_KEYUP)]);
        } else {
            k.extend([key(0, u, KEYEVENTF_UNICODE), key(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]);
        }
    }
    for c in k.chunks(60) {
        if !send(c) {
            return Err("Windows blocked typing into this window.".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

/// The program in front: (exe name without .exe, window title).
pub fn front() -> (String, String) {
    unsafe {
        let h = GetForegroundWindow();
        let mut t = [0u16; 512];
        let n = GetWindowTextW(h, &mut t).max(0) as usize;
        let title = String::from_utf16_lossy(&t[..n]);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut exe = String::new();
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut b = [0u16; 512];
            let mut n = b.len() as u32;
            if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n).is_ok() {
                exe = String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string();
            }
            let _ = CloseHandle(p);
        }
        (exe, title)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Email,
    Work,
    Personal,
    Other,
}

/// What sort of writing the program in front is for.
pub fn kind(exe: &str, title: &str) -> Kind {
    let (e, t) = (exe.to_lowercase(), title.to_lowercase());
    let browser = ["chrome", "msedge", "firefox", "brave", "opera", "arc", "vivaldi"].contains(&e.as_str());
    let hit = |l: &[&str]| l.iter().any(|x| e.contains(x) || browser && t.contains(x));
    if hit(&["outlook", "olk", "thunderbird", "gmail", "proton mail", "yahoo mail", "zoho mail"]) {
        Kind::Email
    } else if hit(&["whatsapp", "telegram", "instagram", "messenger", "discord", "signal", "snapchat"]) {
        Kind::Personal
    } else if hit(&["slack", "teams", "linkedin", "notion", "asana", "jira", "zoom"]) {
        Kind::Work
    } else {
        Kind::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds() {
        assert_eq!(kind("chrome", "Inbox (3) - a@b.com - Gmail - Google Chrome"), Kind::Email);
        assert_eq!(kind("WhatsApp.Root", "WhatsApp"), Kind::Personal);
        assert_eq!(kind("slack", "general"), Kind::Work);
        assert_eq!(kind("notepad", "gmail notes.txt"), Kind::Other);
    }
}
