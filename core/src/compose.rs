//! From what was said, or typed, to the language the user wants to read.
use crate::format::{finish, format, whole, Options, Script, Written};
use crate::token::*;
use crate::translate::Model;
use crate::{devanagari, grammar, translit};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The two translation models, read when they are first needed.
pub struct Translator { dir: PathBuf, hien: OnceLock<Option<Model>>, enhi: OnceLock<Option<Model>> }

impl Translator {
    pub fn new(dir: &Path) -> Translator {
        Translator { dir: dir.into(), hien: OnceLock::new(), enhi: OnceLock::new() }
    }
    fn one<'a>(&self, at: &'a OnceLock<Option<Model>>, name: &str) -> Option<&'a Model> {
        at.get_or_init(|| Model::load(&self.dir.join(format!("{name}.bin")), &self.dir.join(format!("{name}.spm"))).ok()).as_ref()
    }
    pub fn warm(&self, to: Script) {
        match to {
            Script::English => { self.one(&self.hien, "hien"); }
            Script::Hindi | Script::Hinglish => { self.one(&self.enhi, "enhi"); }
            Script::Auto => {}
        }
    }
    /// Devanagari (English words may stand in it) to English.
    fn english(&self, s: &str) -> Option<String> {
        Some(aside(s, |s| {
            let e = self.one(&self.hien, "hien")?.sentence(&money(s, "रुपये"));
            // काम is work to do; the model takes it for employment
            Some(if s.contains("काम है") || s.contains("काम था") { e.replace("have a job", "have some work").replace("had a job", "had some work") } else { e })
        })?.join(""))
    }
    fn hindi(&self, s: &str) -> Option<String> {
        Some(aside(s, |s| Some(self.one(&self.enhi, "enhi")?.sentence(&money(s, "rupees"))))?.join(""))
    }
}

/// The models know no rupee sign: ₹25,000 is said in words.
fn money(s: &str, word: &str) -> String {
    s.split(' ').map(|w| match w.strip_prefix('₹') {
        Some(n) => {
            let end = n.trim_end_matches(|c: char| !c.is_ascii_digit()).len();
            std::format!("{} {word}{}", &n[..end], &n[end..])
        }
        None => w.to_string(),
    }).collect::<Vec<_>>().join(" ")
}

/// Sentence by sentence; lines, bullets, numbers of a list and emoji are kept out of the model's sight.
fn aside(s: &str, f: impl Fn(&str) -> Option<String>) -> Option<Vec<String>> {
    let emoji = |c: char| c as u32 >= 0x2190 && !is_dev(c) || c == '\u{200d}' || c == '\u{fe0f}';
    let mut o = vec![];
    for (i, line) in s.split('\n').enumerate() {
        if i > 0 {
            o.push("\n".into());
        }
        let body = line.trim_start_matches(|c: char| c == ' ' || c == '•' || c == '-');
        let head = body.split_once(". ").filter(|(n, _)| n.len() < 3 && n.bytes().all(|b| b.is_ascii_digit())).map_or(0, |(n, _)| n.len() + 2);
        let body = &body[head..];
        o.push(line[..line.len() - body.len()].to_string());
        for (k, x) in crate::translate::split(body).iter().enumerate() {
            let text = x.trim_matches(|c: char| emoji(c) || c == ' ');
            if k > 0 {
                o.push(" ".into());
            }
            if text.is_empty() {
                o.push(x.clone());
                continue;
            }
            let at = x.find(text).unwrap_or(0);
            o.push(std::format!("{}{}{}", &x[..at], f(text)?, &x[at + text.len()..]));
        }
    }
    Some(o)
}

fn plain(script: Script, o: &Options) -> Options {
    Options { script, words: vec![], snippets: vec![], ..o.clone() }
}

/// A dictation. With a language chosen, whatever was spoken comes out in it.
pub fn dictation(raw: &str, o: &Options, tr: &Translator) -> Written {
    let ts = parse(raw);
    let spoken = |t: &&Tok| t.core.chars().any(char::is_alphabetic);
    let dev = ts.iter().filter(spoken).filter(|t| t.is_dev()).count();
    let any = ts.iter().any(|t| spoken(&t));
    if whole(raw, o) || !any {
        return format(raw, o);
    }
    let natural = |s| Options { tone: crate::format::Tone::Natural, ..plain(s, o) };
    match o.script {
        Script::English if dev > 0 => {
            // names keep the user's spelling through the translation when they stand in Roman letters
            let w = Options { words: o.words.clone(), ..natural(Script::Hindi) };
            if let Some(t) = tr.english(&format(raw, &w).text) {
                return Written { text: finish(&t, Script::English, o), script: Script::English };
            }
        }
        Script::Hindi if dev == 0 => {
            if let Some(t) = tr.hindi(&format(raw, &natural(Script::English)).text) {
                return Written { text: hindi(&t, o), script: Script::Hindi };
            }
        }
        Script::Hindi => return Written { text: hindi(&format(raw, &Options { words: vec![], ..o.clone() }).text, o), script: Script::Hindi },
        // people who write Hinglish write their English sentences in English
        Script::Hinglish if dev == 0 => return Written { text: format(raw, &Options { script: Script::English, ..o.clone() }).text, script: Script::English },
        _ => {}
    }
    format(raw, o)
}

fn hindi(t: &str, o: &Options) -> String {
    let mut ts = parse(t);
    // the user's own words stay as they write them
    let own: Vec<String> = o.words.iter().map(|w| key(&w.to)).collect();
    for t in ts.iter_mut().filter(|t| !own.contains(&t.key())) {
        devanagari::write_english(std::slice::from_mut(t));
    }
    finish(&render(&ts), Script::Hindi, o)
}

/// What a typed text is in: Hindi, Hinglish or English; and the text with its Roman Hindi in Devanagari.
fn read(text: &str) -> (Script, Vec<Tok>) {
    let mut ts = parse(text);
    if ts.iter().filter(|t| t.is_dev()).count() * 2 > ts.len() {
        return (Script::Hindi, ts);
    }
    let was = ts.clone();
    if devanagari::write(&mut ts) >= 0.3 { (Script::Hinglish, ts) } else { (Script::English, was) }
}

/// Typed text in another language. None when the models are not there.
pub fn convert(text: &str, to: Script, o: &Options, tr: &Translator) -> Option<String> {
    let (from, ts) = read(text);
    // a slip can turn the meaning round ("i dont think")
    let right = || correct(text, &plain(Script::English, &Options::default()));
    let dev = || {
        let mut ts = ts.clone();
        grammar::hindi(&mut ts);
        grammar::commas(&mut ts);
        render(&ts)
    };
    Some(match (from, to) {
        (_, Script::Auto) => correct(text, o),
        (Script::English, Script::English) => finish(text, Script::English, o),
        (_, Script::English) => finish(&tr.english(&finish(&dev(), Script::Hindi, &plain(Script::Hindi, &Options::default())))?, Script::English, o),
        (Script::English, Script::Hindi) => hindi(&tr.hindi(&right())?, o),
        (_, Script::Hindi) => hindi(&dev(), o),
        (Script::English, Script::Hinglish) => finish(&tr.hindi(&right())?, Script::Hinglish, o),
        (_, Script::Hinglish) => finish(&dev(), Script::Hinglish, o),
    })
}

/// Typed text put right, in the language it is in: spelling, grammar, capitals, marks.
pub fn correct(text: &str, o: &Options) -> String {
    let (from, mut ts) = read(text);
    let o = Options { tone: match o.tone { crate::format::Tone::Excited | crate::format::Tone::Formal => crate::format::Tone::Natural, t => t }, ..o.clone() };
    if from == Script::English {
        let mut before = String::new();
        for t in &mut ts {
            if t.core.bytes().all(|b| b.is_ascii_alphabetic() || b == b'\'') && !t.core.is_empty() {
                let s = crate::words::suggest(&before, &t.core);
                if s.replace {
                    t.core = s.list[0].clone();
                }
            }
            if t.is_break() { before.clear(); } else { before = std::format!("{before} {}{}", t.core, t.post); }
        }
    }
    finish(&render(&ts), from, &o)
}

/// Hindi in Roman letters or the other way round, word by word, with nothing changed but the script.
pub fn roman(text: &str) -> String {
    let mut ts = parse(text);
    for t in ts.iter_mut().filter(|t| t.is_dev()) {
        t.core = translit::roman(&t.core);
    }
    render(&ts)
}
