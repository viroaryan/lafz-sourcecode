//! Settings and history: two small JSON files in the user's app data folder.
use lafz_core::format::{Entry, Script, Tone};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tones {
    pub email: Tone,
    pub work: Tone,
    pub personal: Tone,
    pub other: Tone,
}
impl Default for Tones {
    fn default() -> Self {
        Tones { email: Tone::Formal, work: Tone::Natural, personal: Tone::Casual, other: Tone::Natural }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub script: Script,
    /// "ctrl+win", "right-alt", "right-ctrl", "f8"
    pub hotkey: String,
    pub tones: Tones,
    pub words: Vec<Entry>,
    pub snippets: Vec<Entry>,
    /// Microphone name; empty: the Windows default.
    pub mic: String,
    /// "paste" or "type"
    pub insert: String,
    /// A space after each dictation, so the next one continues the line.
    pub space: bool,
    pub sounds: bool,
    pub history: bool,
    /// Claude edits the text after the built-in writing engine (needs the user's own API key).
    pub polish: bool,
    pub polish_model: String,
    /// The introduction has been read.
    pub welcomed: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            script: Script::Auto,
            hotkey: "ctrl+win".into(),
            tones: Tones::default(),
            words: vec![],
            snippets: vec![],
            mic: String::new(),
            insert: "paste".into(),
            space: true,
            sounds: true,
            history: true,
            polish: false,
            polish_model: "claude-opus-5-6".into(),
            welcomed: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    /// Unix time, ms.
    pub at: u64,
    pub text: String,
    pub app: String,
    pub words: u32,
    pub seconds: f32,
    /// From letting go of the key to the text being ready, ms.
    pub wait: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub items: Vec<Item>,
    pub words: u64,
    pub seconds: f64,
}

const KEEP: usize = 500;

impl History {
    pub fn add(&mut self, item: Item, keep_text: bool) {
        self.words += item.words as u64;
        self.seconds += item.seconds as f64;
        if keep_text {
            self.items.insert(0, item);
            self.items.truncate(KEEP);
        }
    }
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: &Path) -> Store {
        let _ = std::fs::create_dir_all(dir);
        Store { dir: dir.into() }
    }
    fn read<T: Default + serde::de::DeserializeOwned>(&self, name: &str) -> T {
        let p = self.dir.join(name);
        let Ok(s) = std::fs::read_to_string(&p) else { return T::default() };
        serde_json::from_str(&s).unwrap_or_else(|_| {
            // keep a file we can't read instead of writing over it
            let _ = std::fs::rename(&p, p.with_extension("broken.json"));
            T::default()
        })
    }
    fn write<T: Serialize>(&self, name: &str, v: &T) -> Result<(), String> {
        let p = self.dir.join(name);
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
    }
    pub fn settings(&self) -> Settings {
        self.read("settings.json")
    }
    pub fn save_settings(&self, s: &Settings) -> Result<(), String> {
        self.write("settings.json", s)
    }
    pub fn history(&self) -> History {
        self.read("history.json")
    }
    pub fn save_history(&self, h: &History) -> Result<(), String> {
        self.write("history.json", h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_old_and_broken_files() {
        let d = std::env::temp_dir().join(format!("lafz-test-{}", std::process::id()));
        let s = Store::new(&d);
        std::fs::write(d.join("settings.json"), r#"{"script":"hinglish","gone":1}"#).unwrap();
        assert_eq!(s.settings(), Settings { script: Script::Hinglish, ..Default::default() });
        std::fs::write(d.join("settings.json"), "{").unwrap();
        assert_eq!(s.settings(), Settings::default());
        assert!(d.join("settings.broken.json").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
