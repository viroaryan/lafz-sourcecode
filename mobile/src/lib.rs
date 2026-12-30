//! What the Android app calls. Dictation: load once, then start, push sound, finish, all from one thread of the app. The
//! rest (suggestions, corrections, translation) needs no speech models and can be called from any thread.
use jni::objects::{JClass, JFloatArray, JString};
use jni::sys::{jboolean, jint, jstring};
use jni::JNIEnv;
use lafz_core::asr::{Dictation, Engine};
use lafz_core::compose::{self, Translator};
use lafz_core::format::{format, Entry, Options, Script, Tone};
use lafz_core::words;
use serde::Deserialize;
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::OnceLock;

static ENGINE: OnceLock<Engine> = OnceLock::new();
static TRANSLATOR: OnceLock<Translator> = OnceLock::new();
thread_local!(static LIVE: RefCell<Option<Dictation<'static>>> = const { RefCell::new(None) });

#[derive(Default, Deserialize)]
#[serde(default)]
struct Want {
    script: Script,
    tone: Tone,
    words: Vec<Entry>,
    snippets: Vec<Entry>,
}

impl Want {
    fn options(self) -> Options {
        Options { script: self.script, tone: self.tone, words: self.words, snippets: self.snippets }
    }
}

/// Runs `f`; a problem in it becomes a Java exception, never a crash of the app the user is typing in.
fn safe<T: Default>(env: &mut JNIEnv, f: impl FnOnce(&mut JNIEnv) -> Result<T, String>) -> T {
    let r = catch_unwind(AssertUnwindSafe(|| f(env))).unwrap_or_else(|_| Err("the speech engine failed".into()));
    r.unwrap_or_else(|e| {
        let _ = env.throw_new("java/lang/IllegalStateException", e);
        T::default()
    })
}
fn text(env: &mut JNIEnv, s: &JString) -> Result<String, String> {
    env.get_string(s).map(Into::into).map_err(|e| e.to_string())
}
fn want(env: &mut JNIEnv, s: &JString) -> Result<Want, String> {
    serde_json::from_str(&text(env, s)?).map_err(|e| e.to_string())
}
fn java(env: &mut JNIEnv, s: String) -> jstring {
    env.new_string(s).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_load(mut env: JNIEnv, _: JClass, dir: JString, threads: jint) {
    safe(&mut env, |env| {
        if ENGINE.get().is_none() {
            let e = Engine::load(text(env, &dir)?.as_ref(), threads.max(1) as usize)?;
            let _ = ENGINE.set(e);
            lafz_core::translit::warm();
        }
        Ok(())
    })
}

/// Where the translation models are, and the word lists into memory. Quick.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_ready(mut env: JNIEnv, _: JClass, dir: JString) {
    safe(&mut env, |env| {
        let d = text(env, &dir)?;
        TRANSLATOR.get_or_init(|| Translator::new(d.as_ref()));
        words::warm();
        Ok(())
    })
}

#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_start(mut env: JNIEnv, _: JClass, json: JString) {
    safe(&mut env, |env| {
        let w = want(env, &json)?;
        let names: Vec<String> = w.words.iter().map(|w| w.to.clone()).filter(|w| w.is_ascii()).collect();
        let d = ENGINE.get().ok_or("the speech models are not loaded")?.start(Script::Auto, &names)?;
        LIVE.with(|l| *l.borrow_mut() = Some(d));
        Ok(())
    })
}

/// 16 kHz mono sound, `n` samples of `pcm`.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_push(mut env: JNIEnv, _: JClass, pcm: JFloatArray, n: jint) {
    safe(&mut env, |env| {
        let mut x = vec![0f32; n.max(0) as usize];
        env.get_float_array_region(&pcm, 0, &mut x).map_err(|e| e.to_string())?;
        LIVE.with(|l| if let Some(d) = l.borrow_mut().as_mut() { d.push(&x) });
        Ok(())
    })
}

/// How the dictation reads by now, or null when there is nothing new to show.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_glance(mut env: JNIEnv, _: JClass, json: JString) -> jstring {
    let s = safe(&mut env, |env| {
        let Some(g) = LIVE.with(|l| l.borrow_mut().as_mut().and_then(|d| d.glance())) else { return Ok(None) };
        let o = want(env, &json)?.options();
        Ok(Some(match TRANSLATOR.get() {
            Some(t) => compose::live(&g.done, &g.open, &o, t),
            None => format(&[g.done, g.open].join(" "), &o).text,
        }))
    });
    s.map_or(std::ptr::null_mut(), |s| java(&mut env, s))
}

/// Ends the dictation: {"text", "raw", "script", "seconds"}.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_finish(mut env: JNIEnv, _: JClass, json: JString) -> jstring {
    let s = safe(&mut env, |env| {
        let w = want(env, &json)?;
        let h = LIVE.with(|l| l.borrow_mut().take()).ok_or("nothing was being recorded")?.finish();
        let o = match TRANSLATOR.get() {
            Some(t) => compose::dictation(&h.text, &w.options(), t),
            None => format(&h.text, &w.options()),
        };
        Ok(serde_json::json!({ "text": o.text, "raw": h.text, "script": o.script, "seconds": h.seconds }).to_string())
    });
    java(&mut env, s)
}

/// Writes `raw` the way a dictation is written. Needs no models.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_write(mut env: JNIEnv, _: JClass, raw: JString, json: JString) -> jstring {
    let s = safe(&mut env, |env| {
        let w = want(env, &json)?;
        Ok(format(&text(env, &raw)?, &w.options()).text)
    });
    java(&mut env, s)
}

#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_cancel(_: JNIEnv, _: JClass) {
    LIVE.with(|l| *l.borrow_mut() = None);
}

/// The translation model for the script of `json`, read before it is needed.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_warm(mut env: JNIEnv, _: JClass, json: JString) {
    safe(&mut env, |env| {
        let w = want(env, &json)?;
        if let Some(t) = TRANSLATOR.get() { t.warm(w.script) }
        Ok(())
    })
}

/// Typed text in the language of `json`; with "auto", put right in its own.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_convert(mut env: JNIEnv, _: JClass, typed: JString, json: JString) -> jstring {
    let s = safe(&mut env, |env| {
        let w = want(env, &json)?;
        let to = w.script;
        compose::convert(&text(env, &typed)?, to, &w.options(), TRANSLATOR.get().ok_or("not ready")?).ok_or("the translation models are missing".into())
    });
    java(&mut env, s)
}

/// Lines: "1" when the first word takes the place of the typed one, then up to three words. `hindi`: the letters are
/// Hindi typed in English letters.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_suggest(mut env: JNIEnv, _: JClass, before: JString, typed: JString, hindi: jboolean) -> jstring {
    let s = safe(&mut env, |env| {
        let w = text(env, &typed)?;
        let s = if hindi != 0 && !w.is_empty() { words::suggest_hindi(&w) } else { words::suggest(&text(env, &before)?, &w) };
        Ok(format!("{}\n{}", s.replace as u8, s.list.join("\n")))
    });
    java(&mut env, s)
}

#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_glide(mut env: JNIEnv, _: JClass, before: JString, path: JFloatArray) -> jstring {
    let s = safe(&mut env, |env| {
        let n = env.get_array_length(&path).map_err(|e| e.to_string())?;
        let mut p = vec![0f32; n as usize];
        env.get_float_array_region(&path, 0, &mut p).map_err(|e| e.to_string())?;
        Ok(words::glide(&text(env, &before)?, &p).join("\n"))
    });
    java(&mut env, s)
}

#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_known(mut env: JNIEnv, _: JClass, word: JString) -> jboolean {
    safe(&mut env, |env| Ok(words::known(&text(env, &word)?))) as jboolean
}

/// A word the user types that is in no list. Times 0: forget them all.
#[no_mangle]
pub extern "system" fn Java_app_lafz_Native_learn(mut env: JNIEnv, _: JClass, word: JString, times: jint) {
    safe(&mut env, |env| {
        let w = text(env, &word)?;
        if times > 0 { words::learn(&w, times as u32) } else { words::forget() }
        Ok(())
    })
}
