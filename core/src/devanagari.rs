//! Hindi typed in English letters: tells it apart from English, and writes it in Devanagari.
use crate::token::*;
use crate::words;
use std::collections::HashMap;
use std::sync::OnceLock;

struct Lists {
    hindi: HashMap<&'static str, Vec<(&'static str, u8)>>,
    loan: HashMap<&'static str, &'static str>,
}

fn lists() -> &'static Lists {
    static L: OnceLock<Lists> = OnceLock::new();
    L.get_or_init(|| {
        let mut l = Lists { hindi: HashMap::new(), loan: HashMap::new() };
        for x in include_str!("../data/devanagari.tsv").lines() {
            let mut p = x.split('\t');
            if let (Some(r), Some(d), Some(n)) = (p.next(), p.next(), p.next()) {
                match n.parse() {
                    Ok(n) => l.hindi.entry(r).or_default().push((d, n)),
                    Err(_) => { l.loan.insert(r, d); }
                }
            }
        }
        for x in include_str!("../data/english_in_hindi.tsv").lines() {
            if let Some((e, d)) = x.split_once('\t') { l.loan.insert(e, d); }
        }
        l
    })
}

/// How common a Roman word is as Hindi, on the scale of the word lists.
pub fn as_hindi(w: &str) -> u8 {
    lists().hindi.get(w).map_or(0, |v| v[0].1)
}

/// The Devanagari of an English word (meeting: मीटिंग).
pub fn loan(w: &str) -> Option<&'static str> {
    lists().loan.get(w.to_lowercase().as_str()).copied()
}

const UNKNOWN: f32 = 24.0;
const SWITCH: f32 = 34.0;

/// For each word, whether it is Hindi in Roman letters. A word alone can be either (to, the, main); its neighbours tell.
pub fn hindi_words(ts: &[Tok]) -> Vec<bool> {
    let n = ts.len();
    let mut score = [0.0f32, 0.0];
    let mut back: Vec<[usize; 2]> = Vec::with_capacity(n);
    for t in ts {
        let k = t.key();
        let e = if t.is_dev() { [0.0, 200.0] } else if k.is_empty() || !k.bytes().all(|b| b.is_ascii_alphabetic() || b == b'\'') { [0.0, 0.0] } else {
            let en = words::as_english(&k) as f32;
            [en.max(UNKNOWN), (as_hindi(&k) as f32).max(UNKNOWN)]
        };
        let stay = [score[0], score[1]];
        let from = [if stay[1] - SWITCH > stay[0] { 1 } else { 0 }, if stay[0] - SWITCH > stay[1] { 0 } else { 1 }];
        score = [stay[from[0]] - if from[0] == 0 { 0.0 } else { SWITCH } + e[0], stay[from[1]] - if from[1] == 1 { 0.0 } else { SWITCH } + e[1]];
        back.push(from);
    }
    let mut at = (score[1] > score[0]) as usize;
    let mut o = vec![false; n];
    for i in (0..n).rev() {
        o[i] = at == 1;
        at = back[i][at];
    }
    o
}

/// Words that end a thought, after which `ki` is कि (that), not की (of).
const BEFORE_KI: &[&str] = &["है", "हैं", "हूं", "था", "थी", "थे", "कहा", "बोला", "बोली", "बोले", "बताया", "लगता", "लगा", "पता", "मालूम", "सोचा", "सोचता", "सुना", "क्यों", "बोलो", "देखो", "देखा", "चाहता", "चाहती", "चाहते", "यकीन", "उम्मीद", "जानता", "जानते", "समझ", "ताकि", "इतना", "हुआ", "गया", "दिया", "रहा", "रहे", "रही", "कहना", "मतलब"];

/// Roman Hindi in `ts` in Devanagari; English words stay. Says how much of the text was Hindi (0 to 1).
pub fn write(ts: &mut [Tok]) -> f32 {
    let h = hindi_words(ts);
    let (mut hindi, mut all) = (0, 0);
    let mut before = String::new();
    for (i, (t, h)) in ts.iter_mut().zip(h).enumerate() {
        let k = t.key();
        if !k.chars().any(char::is_alphabetic) {
            continue;
        }
        all += 1;
        if t.is_dev() {
            hindi += 1;
        } else if h && k.bytes().all(|b| b.is_ascii_alphabetic()) {
            let name = i > 0 && t.core.starts_with(|c: char| c.is_uppercase()) && !before.is_empty();
            if let Some(v) = lists().hindi.get(k.as_str()) {
                let mut w = v[0].0;
                if k == "ki" {
                    w = if BEFORE_KI.contains(&before.as_str()) { "कि" } else { "की" };
                }
                // an English word people use in Hindi stays English: "meeting", "client"
                if !(words::as_english(&k) > v[0].1.saturating_add(20) && loan(&k).is_some()) {
                    t.core = w.to_string();
                    hindi += 1;
                }
            } else if words::as_english(&k) == 0 && !name && k.len() > 1 {
                t.core = sound(&k);
                hindi += 1;
            }
        }
        before = if t.ends() { String::new() } else { t.key() };
    }
    if all == 0 { 0.0 } else { hindi as f32 / all as f32 }
}

/// English words of a Hindi text in Devanagari too. Names and brands nobody writes that way stay.
pub fn write_english(ts: &mut [Tok]) {
    for t in ts {
        if t.core.len() > 1 && t.core.bytes().all(|b| b.is_ascii_alphabetic()) && !(t.core.len() < 6 && t.core.bytes().all(|b| b.is_ascii_uppercase())) {
            if let Some(d) = loan(&t.core) {
                t.core = d.to_string();
            }
        }
    }
}

/// What a Roman word can be in Devanagari, best first.
pub fn candidates(w: &str) -> Vec<String> {
    let k = w.to_lowercase();
    let mut o: Vec<String> = lists().hindi.get(k.as_str()).map(|v| v.iter().map(|x| x.0.to_string()).collect()).unwrap_or_default();
    let english = loan(&k).map(str::to_string);
    if let Some(e) = english.filter(|e| !o.contains(e)) {
        if words::as_english(&k) > as_hindi(&k) { o.insert(0, e) } else { o.push(e) }
    }
    let s = sound(&k);
    if !s.is_empty() && !o.contains(&s) {
        o.push(s);
    }
    o
}

/// By sound, for words in no list.
pub fn sound(w: &str) -> String {
    const CONS: &[(&str, &str)] = &[
        ("ksh", "क्ष"), ("chh", "छ"), ("shr", "श्र"), ("kh", "ख"), ("gh", "घ"), ("ch", "च"), ("jh", "झ"), ("th", "थ"), ("dh", "ध"), ("ph", "फ"), ("bh", "भ"), ("sh", "श"), ("gy", "ज्ञ"), ("ck", "क"),
        ("k", "क"), ("g", "ग"), ("j", "ज"), ("t", "त"), ("d", "द"), ("n", "न"), ("p", "प"), ("b", "ब"), ("m", "म"), ("y", "य"), ("r", "र"), ("l", "ल"), ("v", "व"), ("w", "व"), ("s", "स"), ("h", "ह"), ("z", "ज़"), ("f", "फ़"), ("q", "क़"), ("x", "क्स"), ("c", "क"),
    ];
    // on its own, after a consonant
    const VOW: &[(&str, &str, &str)] = &[("aa", "आ", "ा"), ("ai", "ऐ", "ै"), ("au", "औ", "ौ"), ("ee", "ई", "ी"), ("ii", "ई", "ी"), ("oo", "ऊ", "ू"), ("uu", "ऊ", "ू"), ("a", "अ", ""), ("i", "इ", "ि"), ("u", "उ", "ु"), ("e", "ए", "े"), ("o", "ओ", "ो")];
    const JOIN: &[(&str, &str)] = &[("p", "r"), ("t", "r"), ("k", "r"), ("g", "r"), ("b", "r"), ("d", "r"), ("s", "t"), ("s", "th"), ("s", "k"), ("s", "p"), ("s", "m"), ("s", "w"), ("s", "v"), ("t", "y"), ("d", "y"), ("n", "y"), ("k", "y"), ("l", "y"), ("t", "v"), ("t", "w"), ("d", "v"), ("sh", "t"), ("sh", "n"), ("sh", "v"), ("m", "h"), ("n", "h")];
    let (mut o, mut i) = (String::new(), 0);
    let mut last: Option<&str> = None; // the consonant that waits for a vowel
    while i < w.len() {
        let r = &w[i..];
        if let Some((v, own, mark)) = VOW.iter().find(|x| r.starts_with(x.0)) {
            let end = i + v.len() == w.len();
            o.push_str(match (last.is_some(), *v) {
                (true, "a") if end => "ा",
                (true, "i") if end => "ी",
                (true, "u") if end => "ू",
                (true, _) => mark,
                (false, "a") if end && i > 0 => "आ",
                (false, "i") if end => "ई",
                _ => own,
            });
            last = None;
            i += v.len();
        } else if let Some((c, d)) = CONS.iter().find(|x| r.starts_with(x.0)) {
            let next = r[c.len()..].chars().next();
            let stop = next.is_some_and(|n| !"aeiouynhm".contains(n));
            if (*c == "n" || *c == "m" && next.is_some_and(|n| "pb".contains(n))) && last.is_none() && i > 0 && stop {
                o.push('ं');
                last = None;
                i += c.len();
                continue;
            }
            if let Some(l) = last {
                if l == *c || JOIN.contains(&(l, *c)) && (i == l.len() || *c != "r") {
                    o.push('्');
                }
            }
            o.push_str(d);
            last = Some(c);
            i += c.len();
        } else {
            i += r.chars().next().map_or(1, char::len_utf8);
        }
    }
    o
}
