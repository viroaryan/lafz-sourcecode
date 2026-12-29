//! Hindi in Roman letters, spelled the way people type it: a lexicon of ~87k attested spellings first, sound rules for
//! the rest.
use crate::token::key;
use std::collections::HashMap;
use std::sync::OnceLock;

static LEXICON: &str = include_str!("../data/hinglish_lexicon.tsv");

fn lexicon() -> &'static HashMap<&'static str, (&'static str, bool)> {
    static M: OnceLock<HashMap<&str, (&str, bool)>> = OnceLock::new();
    M.get_or_init(|| {
        LEXICON
            .lines()
            .filter_map(|l| {
                let mut p = l.split('\t');
                Some((p.next()?, (p.next()?, p.next()? == "e")))
            })
            .collect()
    })
}

/// Loads the lexicon now, so the first dictation does not wait for it.
pub fn warm() {
    lexicon();
}

/// The English word a Devanagari word stands for (रिपोर्ट: report).
pub fn loanword(w: &str) -> Option<&'static str> {
    lexicon().get(key(w).as_str()).filter(|x| x.1).map(|x| x.0)
}

pub fn roman(w: &str) -> String {
    if !w.chars().any(crate::token::is_dev) {
        return w.to_string();
    }
    if w.contains('-') {
        return w.split('-').map(roman).collect::<Vec<_>>().join("-");
    }
    if let Some((r, _)) = lexicon().get(key(w).as_str()) {
        return r.to_string();
    }
    rules(w)
}

fn cons(c: char) -> Option<&'static str> {
    Some(match c {
        'क' => "k", 'ख' => "kh", 'ग' => "g", 'घ' => "gh", 'ङ' => "n",
        'च' => "ch", 'छ' => "chh", 'ज' => "j", 'झ' => "jh", 'ञ' => "n",
        'ट' | 'त' => "t", 'ठ' | 'थ' => "th", 'ड' | 'द' => "d", 'ढ' | 'ध' => "dh", 'ण' | 'न' => "n",
        'प' => "p", 'फ' => "ph", 'ब' => "b", 'भ' => "bh", 'म' => "m",
        'य' => "y", 'र' => "r", 'ल' | 'ळ' => "l", 'व' => "v", 'श' | 'ष' => "sh", 'स' => "s", 'ह' => "h",
        _ => return None,
    })
}

fn vowel(c: char) -> Option<&'static str> {
    Some(match c {
        'अ' => "a", 'आ' | 'ा' => "aa", 'इ' | 'ि' => "i", 'ई' | 'ी' => "ee", 'उ' | 'ु' => "u", 'ऊ' | 'ू' => "oo",
        'ऋ' | 'ृ' => "ri", 'ए' | 'े' | 'ऍ' | 'ॅ' => "e", 'ऐ' | 'ै' => "ai", 'ओ' | 'ो' | 'ऑ' | 'ॉ' => "o", 'औ' | 'ौ' => "au",
        _ => return None,
    })
}

/// Sound rules: consonant + inherent vowel units, then the silent vowels taken out (Ohala's rule: between VC and CV,
/// from the right, and at the end of a word).
fn rules(w: &str) -> String {
    #[derive(Clone)]
    struct U {
        c: String,
        v: &'static str,
        schwa: bool,
        nasal: bool,
    }
    let ch: Vec<char> = w.chars().collect();
    let mut us: Vec<U> = vec![];
    let mut i = 0;
    while i < ch.len() {
        let c = ch[i];
        // precomposed nukta letters become letter + nukta
        let (base, mut nukta) = match c {
            '\u{0958}' => ('क', true), '\u{0959}' => ('ख', true), '\u{095a}' => ('ग', true), '\u{095b}' => ('ज', true),
            '\u{095c}' => ('ड', true), '\u{095d}' => ('ढ', true), '\u{095e}' => ('फ', true), c => (c, false),
        };
        if let Some(mut r) = cons(base) {
            if ch.get(i + 1) == Some(&'\u{093c}') {
                nukta = true;
                i += 1;
            }
            if nukta {
                r = match base { 'क' => "q", 'ज' => "z", 'फ' => "f", 'ग' => "g", _ => r };
            }
            let mut u = U { c: r.into(), v: "a", schwa: true, nasal: false };
            // conjuncts that are said as one sound
            if base == 'ज' && ch.get(i + 1) == Some(&'्') && ch.get(i + 2) == Some(&'ञ') {
                u.c = "gy".into();
                i += 2;
            } else if base == 'क' && ch.get(i + 1) == Some(&'्') && ch.get(i + 2) == Some(&'ष') {
                u.c = "ksh".into();
                i += 2;
            }
            match ch.get(i + 1) {
                Some('्') => {
                    u.v = "";
                    u.schwa = false;
                    i += 1;
                }
                Some(&n) if !('अ'..='औ').contains(&n) && vowel(n).is_some() => {
                    u.v = vowel(n).unwrap();
                    u.schwa = false;
                    i += 1;
                }
                _ => {}
            }
            us.push(u);
        } else if let Some(v) = vowel(c) {
            us.push(U { c: String::new(), v, schwa: false, nasal: false });
        } else if matches!(c, 'ं' | 'ँ') {
            if let Some(u) = us.last_mut() {
                u.nasal = true;
            }
        } else if c == 'ः' {
            if let Some(u) = us.last_mut() {
                u.schwa = false;
            }
            us.push(U { c: "h".into(), v: "", schwa: false, nasal: false });
        } else if ('०'..='९').contains(&c) {
            us.push(U { c: ((c as u32 - '०' as u32) as u8 + b'0').to_string_char(), v: "", schwa: false, nasal: false });
        } else {
            us.push(U { c: c.to_string(), v: "", schwa: false, nasal: false });
        }
        i += 1;
    }
    let n = us.len();
    if n > 1 && us[n - 1].schwa && !us[n - 1].nasal {
        // राज्य keeps a sound at the end of a cluster with y, r, v
        let cluster = us[n - 2].v.is_empty() && matches!(us[n - 1].c.as_str(), "y" | "r" | "v");
        if !cluster {
            us[n - 1].v = "";
            us[n - 1].schwa = false;
        }
    }
    for k in (1..n.saturating_sub(1)).rev() {
        if us[k].schwa && !us[k].nasal && !us[k - 1].v.is_empty() && !us[k + 1].v.is_empty() && !us[k + 1].c.is_empty() {
            us[k].v = "";
            us[k].schwa = false;
        }
    }
    let syllables = us.iter().filter(|u| !u.v.is_empty()).count();
    let mut o = String::new();
    for (k, u) in us.iter().enumerate() {
        o.push_str(&u.c);
        let last = k + 1 == n;
        // aa, ee, oo in full only where people write them: in a one-syllable word
        o.push_str(match u.v {
            "aa" if last || syllables > 1 => "a",
            "ee" if last || syllables > 1 => "i",
            "oo" if last || syllables > 1 => "u",
            v => v,
        });
        if u.nasal {
            let lip = us.get(k + 1).is_some_and(|x| matches!(x.c.as_str(), "p" | "b" | "bh" | "ph" | "m" | "f"));
            o.push(if lip { 'm' } else { 'n' });
        }
    }
    o
}

trait ToStringChar {
    fn to_string_char(self) -> String;
}
impl ToStringChar for u8 {
    fn to_string_char(self) -> String {
        (self as char).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everyday_words() {
        for (d, r) in [("मैं", "main"), ("नहीं", "nahi"), ("क्योंकि", "kyunki"), ("मीटिंग", "meeting"), ("रिपोर्ट", "report"), ("आऊँगा", "aaunga"), ("ज़रूरत", "zaroorat"), ("प्लीज", "please"), ("धीरे-धीरे", "dheere-dheere")] {
            assert_eq!(roman(d), r, "{d}");
        }
    }
    #[test]
    fn sound_rules() {
        for (d, r) in [("समझना", "samajhna"), ("करवट", "karvat"), ("लड़कपन", "ladakpan"), ("चमकदार", "chamakdar"), ("विज्ञान", "vigyan"), ("शिक्षक", "shikshak"), ("संभव", "sambhav"), ("राज्य", "rajya")] {
            assert_eq!(rules(d), r, "{d}");
        }
    }
}
