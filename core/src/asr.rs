//! Speech to words with tinyasr. The Hindi model hears Hindi, Hinglish and the English inside them; the English model
//! is more exact on plain English. Audio is recognized while the user is still speaking, so little is left to do at
//! the end.
use crate::audio::Lift;
use crate::format::Script;
use crate::token::is_dev;
use std::path::Path;
use tinyasr::{lid, Models, Transcription, Vad, VadState};

pub struct Engine {
    hi: &'static Models,
    en: &'static Models,
    lid: lid::Model,
    vad: Vad,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    pub text: String,
    /// "hi" or "en": the model whose words these are.
    pub lang: &'static str,
    pub seconds: f32,
}

impl Engine {
    /// Loads the models from `dir`. They stay for the life of the program.
    pub fn load(dir: &Path, threads: usize) -> Result<Engine, String> {
        let vad = dir.join("silero_vad.onnx");
        let one = |f: &str| -> Result<&'static Models, String> {
            let mut m = Models::load_file(dir.join(f), &vad).map_err(|e| format!("{f}: {e}"))?;
            m.set_threads(threads);
            m.set_para_file(Some(&dir.join("tinypar.tpar"))).map_err(|e| format!("tinypar.tpar: {e}"))?;
            Ok(Box::leak(Box::new(m)))
        };
        let (hi, en) = std::thread::scope(|s| {
            let h = s.spawn(|| one("hi-mr-ur.tzf"));
            let e = one("en-es-it-pt.tzf");
            (h.join().unwrap_or_else(|_| Err("hi-mr-ur.tzf: loading failed".into())), e)
        });
        let mut lid = lid::Model::from_file(dir.join("tinylid.bin")).map_err(|e| format!("tinylid.bin: {e}"))?;
        let vad = std::fs::read(&vad).map_err(|e| e.to_string())?;
        lid.set_vad(&vad)?;
        lid.set_threads(threads);
        Ok(Engine { hi: hi?, en: en?, lid, vad: Vad::from_onnx(&vad)? })
    }

    /// Starts one dictation. `names`: words to listen for (the user's dictionary).
    pub fn start(&self, script: Script, names: &[String]) -> Result<Dictation<'_>, String> {
        let one = |m: &'static Models, lang: &str| -> Result<Pass, String> {
            let mut t = Transcription::new(m, lang, tinyasr::DEFAULT_BEAM)?;
            if !names.is_empty() {
                let n: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
                t.set_context_phrases(&n, tinyasr::DEFAULT_CONTEXT_SCORE);
            }
            Ok(Pass { t, words: String::new() })
        };
        Ok(Dictation {
            engine: self,
            hi: if script != Script::English { Some(one(self.hi, "hi")?) } else { None },
            en: if matches!(script, Script::English | Script::Auto) { Some(one(self.en, "en")?) } else { None },
            head: vec![],
            n: 0,
            lift: Lift::default(),
            ear: Ear::default(),
            early: None,
        })
    }
}

#[derive(Clone)]
struct Pass {
    t: Transcription<'static>,
    words: String,
}

impl Pass {
    fn drain(&mut self) {
        for ws in self.t.by_ref() {
            for w in ws {
                if !(w.join || self.words.is_empty() || self.words.ends_with('\n')) {
                    self.words.push(' ');
                }
                self.words.push_str(&w.text);
            }
        }
    }
}

#[derive(Clone)]
pub struct Dictation<'e> {
    engine: &'e Engine,
    hi: Option<Pass>,
    en: Option<Pass>,
    /// The first 30 s, for telling the language.
    head: Vec<f32>,
    n: usize,
    lift: Lift,
    ear: Ear,
    /// What the dictation is if nothing more is said.
    early: Option<Heard>,
}

/// Listens for pauses, right at the microphone.
#[derive(Clone, Default)]
struct Ear {
    state: VadState,
    held: Vec<f32>,
    /// Chunks of quiet since the last speech; None before any.
    quiet: Option<usize>,
}

const CHUNK: usize = 512;
/// A quarter of a second.
const PAUSE: usize = 7;

impl Dictation<'_> {
    pub fn push(&mut self, pcm: &[f32]) {
        self.n += pcm.len();
        let x = self.lift.push(pcm);
        self.hear(&x);
        // Most of the work is the last sentence. In every pause it is done as if the user had finished, so when they
        // have, the text is already there.
        let gain = self.lift.gain();
        self.ear.held.extend(pcm.iter().map(|x| (x * gain).clamp(-1.0, 1.0)));
        let mut paused = false;
        while self.ear.held.len() >= CHUNK {
            let c: Vec<f32> = self.ear.held.drain(..CHUNK).collect();
            let p = self.engine.vad.chunk(&mut self.ear.state, &c);
            if p > 0.25 {
                self.early = None;
                self.ear.quiet = if p > 0.5 { Some(0) } else { self.ear.quiet.map(|_| 0) };
            } else if let Some(q) = &mut self.ear.quiet {
                *q += 1;
                paused |= *q == PAUSE;
            }
        }
        if paused && self.ear.quiet.is_some_and(|q| q >= PAUSE) {
            self.early = Some(self.clone().end());
        }
    }

    fn hear(&mut self, pcm: &[f32]) {
        if self.hi.is_some() && self.en.is_some() {
            let room = (30 * 16_000usize).saturating_sub(self.head.len());
            self.head.extend_from_slice(&pcm[..pcm.len().min(room)]);
        }
        for p in [&mut self.hi, &mut self.en].into_iter().flatten() {
            p.t.push(pcm);
            p.drain();
        }
    }

    pub fn finish(mut self) -> Heard {
        let seconds = self.n as f32 / 16_000.0;
        match self.early.take() {
            Some(h) => Heard { seconds, ..h },
            None => self.end(),
        }
    }

    fn end(mut self) -> Heard {
        let seconds = self.n as f32 / 16_000.0;
        let x = self.lift.finish();
        self.hear(&x);
        // people let go of the key on the last word; the models want to hear it end
        let quiet = [0.0; 4800];
        let done = |p: Option<Pass>| {
            p.map(|mut p| {
                p.t.push(&quiet);
                p.t.finish();
                p.drain();
                p.words
            })
        };
        let hindi = |s: &str| s.split_whitespace().filter(|w| w.chars().any(is_dev)).count();
        let (text, lang) = match (self.hi.take(), self.en.take()) {
            (Some(h), Some(e)) => {
                let said = self.engine.lid.detect(&self.head, &["hi", "en"]);
                let english = said.as_ref().is_some_and(|(l, _)| l == "en");
                let sure = said.as_ref().is_some_and(|(_, p)| *p >= 0.85);
                if english && sure {
                    (done(Some(e)).unwrap_or_default(), "en")
                } else {
                    let h = done(Some(h)).unwrap_or_default();
                    // Hinglish that opens in English: the Hindi words in it decide
                    if hindi(&h) >= 2 || !english && hindi(&h) > 0 {
                        (h, "hi")
                    } else {
                        let e = done(Some(e)).unwrap_or_default();
                        if e.is_empty() || (e.split_whitespace().count() as f32) < 0.75 * h.split_whitespace().count() as f32 { (h, "hi") } else { (e, "en") }
                    }
                }
            }
            (h, None) => (done(h).unwrap_or_default(), "hi"),
            (None, e) => (done(e).unwrap_or_default(), "en"),
        };
        Heard { text: text.trim().to_string(), lang, seconds }
    }
}
