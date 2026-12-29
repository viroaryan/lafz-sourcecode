//! One dictation from key press to pasted text. Everything runs in order on one thread.
use crate::insert::{self, Kind};
use crate::mic::Mic;
use crate::store::{Item, Settings};
use crate::{hotkey, polish, App};
use lafz_core::asr::{Dictation, Engine, Heard};
use lafz_core::audio::Resampler;
use lafz_core::format::{self, Options, Tone};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub enum Msg {
    Start { locked: bool },
    Lock,
    Stop,
    Cancel,
    Audio(u64, Vec<f32>),
    MicLost(u64),
}

/// Kept after the key is let go: the end of the last word.
const TAIL: Duration = Duration::from_millis(180);

#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Pill {
    Listening { locked: bool },
    Writing,
    Done,
    Note { text: String },
    Hidden,
}

/// The microphone is open.
pub static TALKING: AtomicBool = AtomicBool::new(false);

struct Live {
    id: u64,
    _mic: Mic,
    res: Resampler,
    d: Dictation<'static>,
    set: Settings,
    exe: String,
    title: String,
    stop_at: Option<Instant>,
}

pub fn run(app: AppHandle, rx: Receiver<Msg>, tx: Sender<Msg>) {
    let dir = models_dir(&app);
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4));
    let engine: &'static Engine = match Engine::load(&dir, threads) {
        Ok(e) => Box::leak(Box::new(e)),
        Err(e) => {
            let _ = app.emit("fatal", format!("The speech models could not be loaded from {}: {e}. Reinstall Lafz to put them back.", dir.display()));
            for m in rx {
                if matches!(m, Msg::Start { .. }) {
                    hotkey::keys().lock().unwrap().ended();
                    pill(&app, Pill::Note { text: "Speech models are missing. Reinstall Lafz.".into() });
                }
            }
            return;
        }
    };
    lafz_core::translit::warm();
    app.state::<App>().ready.store(true, Ordering::Relaxed);
    let _ = app.emit("ready", ());

    let level = Arc::new(AtomicU32::new(0));
    meter(app.clone(), level.clone());
    let (jobs, work) = std::sync::mpsc::channel::<Job>();
    let a = app.clone();
    std::thread::spawn(move || work.into_iter().for_each(|j| write(&a, j)));
    let mut live: Option<Live> = None;
    let mut n = 0;
    loop {
        let wait = live.as_ref().and_then(|l| l.stop_at).map_or(Duration::from_secs(3600), |t| t.saturating_duration_since(Instant::now()));
        let msg = match rx.recv_timeout(wait) {
            Ok(m) => m,
            Err(RecvTimeoutError::Timeout) => {
                if live.as_ref().is_some_and(|l| l.stop_at.is_some_and(|t| t <= Instant::now())) {
                    finish(&app, live.take().unwrap(), &jobs);
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        match msg {
            Msg::Start { locked } => {
                // a new press right after the last one: finish that first
                if let Some(l) = live.take() {
                    finish(&app, l, &jobs);
                }
                n += 1;
                let set = app.state::<App>().settings.lock().unwrap().clone();
                let (exe, title) = insert::front();
                pill(&app, Pill::Listening { locked });
                let names: Vec<String> = set.words.iter().map(|w| w.to.clone()).filter(|w| w.is_ascii()).collect();
                let begun = Mic::open(&set.mic, n, tx.clone(), level.clone()).and_then(|m| Ok((m, engine.start(set.script, &names)?)));
                match begun {
                    Ok((mic, d)) => {
                        TALKING.store(true, Ordering::Relaxed);
                        chime(&set, true);
                        live = Some(Live { id: n, res: Resampler::new(mic.rate), _mic: mic, d, set, exe, title, stop_at: None });
                    }
                    Err(e) => {
                        hotkey::keys().lock().unwrap().ended();
                        pill(&app, Pill::Note { text: e });
                    }
                }
            }
            Msg::Lock => {
                if live.is_some() {
                    pill(&app, Pill::Listening { locked: true });
                }
            }
            Msg::Stop => {
                if let Some(l) = &mut live {
                    l.stop_at = Some(Instant::now() + TAIL);
                }
            }
            Msg::Cancel => {
                if live.take().is_some() {
                    TALKING.store(false, Ordering::Relaxed);
                    pill(&app, Pill::Hidden);
                }
            }
            Msg::Audio(id, x) => {
                if let Some(l) = live.as_mut().filter(|l| l.id == id) {
                    let x = l.res.push(&x);
                    l.d.push(&x);
                }
            }
            Msg::MicLost(id) => {
                if live.as_ref().is_some_and(|l| l.id == id) {
                    hotkey::keys().lock().unwrap().ended();
                    // what was said so far is still good
                    finish(&app, live.take().unwrap(), &jobs);
                }
            }
        }
    }
}

struct Job {
    heard: Heard,
    set: Settings,
    exe: String,
    title: String,
    t: Instant,
}

fn finish(app: &AppHandle, l: Live, jobs: &Sender<Job>) {
    let t = Instant::now();
    let Live { _mic, mut res, mut d, set, exe, title, .. } = l;
    drop(_mic);
    TALKING.store(false, Ordering::Relaxed);
    pill(app, Pill::Writing);
    d.push(&res.finish());
    let heard = d.finish();
    if heard.text.is_empty() {
        pill(app, if heard.seconds < 0.8 { Pill::Hidden } else { Pill::Note { text: "I didn't hear any words. Check the microphone in Settings.".into() } });
        return;
    }
    let _ = jobs.send(Job { heard, set, exe, title, t });
}

/// Shows how the writing went, unless the user is already talking again.
fn quiet_pill(app: &AppHandle, p: Pill) {
    if !TALKING.load(Ordering::Relaxed) {
        pill(app, p);
    }
}

fn write(app: &AppHandle, j: Job) {
    let Job { heard, set, exe, title, t } = j;
    let tone: Tone = match insert::kind(&exe, &title) {
        Kind::Email => set.tones.email,
        Kind::Work => set.tones.work,
        Kind::Personal => set.tones.personal,
        Kind::Other => set.tones.other,
    };
    let w = format::format(&heard.text, &Options { script: set.script, tone, words: set.words.clone(), snippets: set.snippets.clone() });
    let mut text = w.text;
    if text.is_empty() {
        quiet_pill(app, Pill::Hidden);
        return;
    }
    let mut note = None;
    if set.polish && text.split_whitespace().count() >= 4 && !set.snippets.iter().any(|s| s.to == text) {
        if let Some(k) = polish::key() {
            match tauri::async_runtime::block_on(polish::edit(&k, &set.polish_model, &text, w.script, tone, &set.words)) {
                Ok(t) => text = t,
                Err(e) => note = Some(format!("{e} Used Lafz's own version.")),
            }
        }
    }
    let ms = t.elapsed().as_millis() as u32;
    let out = if set.space && !text.ends_with('\n') { format!("{text} ") } else { text.clone() };
    let put = if set.insert == "type" { insert::type_out(&out) } else { insert::paste(&out) };
    match put {
        Ok(()) => quiet_pill(app, note.map_or(Pill::Done, |text| Pill::Note { text })),
        Err(e) => quiet_pill(app, Pill::Note { text: format!("{e} Your text is saved in Lafz.") }),
    }
    chime(&set, false);
    let st = app.state::<App>();
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let item = Item { id: at, at, words: text.split_whitespace().count() as u32, seconds: heard.seconds, text, app: exe, wait: ms };
    let mut h = st.history.lock().unwrap();
    h.add(item, set.history);
    let _ = st.store.save_history(&h);
    let _ = app.emit("history", &*h);
}

pub fn pill(app: &AppHandle, p: Pill) {
    crate::show_pill(app, !matches!(p, Pill::Hidden));
    let _ = app.emit_to("pill", "pill", p);
}

/// Sends the loudness to the pill 30 times a second while the microphone is open.
fn meter(app: AppHandle, level: Arc<AtomicU32>) {
    std::thread::spawn(move || loop {
        if TALKING.load(Ordering::Relaxed) {
            let _ = app.emit_to("pill", "level", f32::from_bits(level.load(Ordering::Relaxed)));
            std::thread::sleep(Duration::from_millis(33));
        } else {
            std::thread::sleep(Duration::from_millis(80));
        }
    });
}

fn models_dir(app: &AppHandle) -> std::path::PathBuf {
    if let Ok(d) = std::env::var("LAFZ_MODELS") {
        return d.into();
    }
    app.path().resource_dir().map(|d| d.join("models")).unwrap_or_else(|_| "models".into())
}

/// Two soft notes: up when listening starts, down when the text is in.
fn chime(set: &Settings, up: bool) {
    if !set.sounds {
        return;
    }
    static WAVS: std::sync::OnceLock<[Vec<u8>; 2]> = std::sync::OnceLock::new();
    let w = WAVS.get_or_init(|| [note(&[523.25, 783.99]), note(&[659.25, 523.25])]);
    use windows::Win32::Media::Audio::*;
    let b: &'static [u8] = &w[if up { 0 } else { 1 }];
    unsafe {
        let _ = PlaySoundW(windows::core::PCWSTR(b.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

fn note(hz: &[f32]) -> Vec<u8> {
    const R: f32 = 44_100.0;
    let step = 0.055;
    let n = ((hz.len() as f32 * step + 0.16) * R) as usize;
    let pcm: Vec<u8> = (0..n)
        .flat_map(|i| {
            let t = i as f32 / R;
            let v: f32 = hz.iter().enumerate().map(|(k, f)| {
                let u = t - k as f32 * step;
                if u < 0.0 { 0.0 } else { (std::f32::consts::TAU * f * u).sin() * (1.0 - (-u * 400.0).exp()) * (-u * 26.0).exp() }
            }).sum();
            ((v * 0.09 * 32767.0) as i16).to_le_bytes()
        })
        .collect();
    let mut w = vec![];
    w.extend(b"RIFF");
    w.extend((36 + pcm.len() as u32).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(44_100u32.to_le_bytes());
    w.extend(88_200u32.to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend((pcm.len() as u32).to_le_bytes());
    w.extend(pcm);
    w
}
