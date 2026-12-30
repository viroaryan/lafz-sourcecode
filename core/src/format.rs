//! Turns recognized words into finished writing: voice commands, corrections, fillers, numbers and symbols, grammar,
//! tone, and the script the user wants to read.
use crate::token::*;
use crate::{clauses, grammar, numbers, slips, translit};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Script {
    /// English stays English, pure Hindi in Devanagari, a mix of both in Roman letters.
    #[default]
    Auto,
    English,
    Hinglish,
    Hindi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Formal,
    #[default]
    Natural,
    Casual,
    Excited,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub script: Script,
    pub tone: Tone,
    /// What was heard -> what to write.
    pub words: Vec<Entry>,
    /// Spoken trigger -> full text.
    pub snippets: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Written {
    pub text: String,
    /// The script it came out in (never Auto).
    pub script: Script,
}

pub fn format(raw: &str, o: &Options) -> Written {
    let mut ts = parse(&unglue(raw));
    if let Some(t) = whole_snippet(&ts, &o.snippets) {
        return Written { text: t, script: if o.script == Script::Auto { Script::English } else { o.script } };
    }
    corrections(&mut ts);
    fillers(&mut ts);
    commands(&mut ts);
    addresses(&mut ts);
    let script = decide(&ts, o.script);
    let hindi = script != Script::English;
    numbers::run(&mut ts, hindi);
    corrected_values(&mut ts);
    lists(&mut ts);
    grammar::english(&mut ts);
    grammar::hindi(&mut ts);
    clauses::run(&mut ts);
    slips::english(&mut ts);
    slips::hindi(&mut ts);
    grammar::commas(&mut ts);
    grammar::sentence_ends(&mut ts, script == Script::Hindi);
    if script != Script::Hindi {
        for t in ts.iter_mut().filter(|t| t.is_dev()) {
            t.core = translit::roman(&t.core);
        }
    }
    tone(&mut ts, o.tone);
    grammar::proper_nouns(&mut ts);
    grammar::months(&mut ts);
    grammar::capitals(&mut ts);
    dictionary(&mut ts, &o.words);
    inline_snippets(&mut ts, &o.snippets);
    Written { text: render(&ts), script }
}

/// Text that is written already (typed, or translated): spelling, grammar, marks, tone and the user's own words, but no
/// spoken commands. `script`: what it is in.
pub fn finish(text: &str, script: Script, o: &Options) -> String {
    let mut ts = parse(&text.replace(" a.m.", " AM").replace(" p.m.", " PM"));
    // sums of money come back from a translation as words
    for i in 0..ts.len().saturating_sub(1) {
        if matches!(ts[i].key().as_str(), "rs" | "inr") && ts[i + 1].core.starts_with(|c: char| c.is_ascii_digit()) {
            ts[i + 1].core.insert(0, '₹');
            ts[i].core.clear();
        } else if ts[i].core.bytes().all(|b| b.is_ascii_digit() || matches!(b, b',' | b'.')) && ts[i].post.is_empty() && matches!(ts[i + 1].key().as_str(), "rupees" | "rupee" | "रुपये" | "रुपए" | "रुपयों" | "rupaye" | "rupay") {
            ts[i].core.insert(0, '₹');
            ts[i].post = std::mem::take(&mut ts[i + 1].post);
            ts[i + 1].core.clear();
        }
    }
    ts.retain(|t| !t.core.is_empty());
    grammar::english(&mut ts);
    grammar::hindi(&mut ts);
    clauses::run(&mut ts);
    slips::english(&mut ts);
    slips::hindi(&mut ts);
    grammar::commas(&mut ts);
    grammar::sentence_ends(&mut ts, script == Script::Hindi);
    for t in ts.iter_mut().filter(|t| script == Script::Hinglish && t.is_dev()) {
        t.core = translit::roman(&t.core);
    }
    tone(&mut ts, o.tone);
    grammar::proper_nouns(&mut ts);
    grammar::months(&mut ts);
    grammar::capitals(&mut ts);
    dictionary(&mut ts, &o.words);
    render(&ts)
}

/// Words the recognizer runs together around spoken symbols.
fn unglue(s: &str) -> String {
    let mut s = format!(" {} ", s.replace('\u{a0}', " "));
    for (a, b) in [(" atgmail", " at gmail"), (" atyahoo", " at yahoo"), (" atoutlook", " at outlook"), (" newline", " new line"), (". com", ".com"), (". in ", ".in "), (". org", ".org"), (" can not ", " cannot ")] {
        // "gmail. com" is one address; "Come in. In the end" is not
        if a == ". in " {
            for h in ["gmail", "yahoo", "co"] {
                s = s.replace(&format!("{h}. in "), &format!("{h}.in "));
            }
        } else {
            s = s.replace(a, b);
        }
    }
    s
}

fn decide(ts: &[Tok], want: Script) -> Script {
    if want != Script::Auto {
        return want;
    }
    let words: Vec<&Tok> = ts.iter().filter(|t| t.core.chars().any(char::is_alphabetic)).collect();
    let dev = words.iter().filter(|t| t.is_dev()).count();
    if dev == 0 {
        return Script::English;
    }
    let english = words.iter().filter(|t| if t.is_dev() { translit::loanword(&t.core).is_some() } else { !t.core.contains('@') && t.core.len() > 1 }).count();
    if english >= 2 || english * 6 >= words.len() && english > 0 { Script::Hinglish } else { Script::Hindi }
}

// ---- what was said about the text, not in it

const SCRATCH: &[&str] = &["scratch that", "strike that", "delete that", "scratch this"];

/// "scratch that" takes back the sentence before it.
fn corrections(ts: &mut Vec<Tok>) {
    let mut i = 0;
    while i < ts.len() {
        if let Some((n, _)) = any_at(ts, i, SCRATCH) {
            // alone in its clause: "delete that file" is a request
            let alone = i + n == ts.len() || ts[i + n - 1].pauses();
            if alone {
                let to = if i > 0 && ts[i - 1].ends() { i - 1 } else { i };
                let from = ts[..to].iter().rposition(|t| t.ends()).map_or(0, |p| p + 1);
                ts.drain(from..i + n);
                i = from;
                continue;
            }
        }
        i += 1;
    }
}

const DAYS: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "मंडे", "ट्यूसडे", "फ्राइडे", "सोमवार", "मंगलवार", "बुधवार", "गुरुवार", "शुक्रवार", "शनिवार", "रविवार"];
const MONTHS: &[&str] = &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const RELATIVE: &[&str] = &["today", "tomorrow", "yesterday", "tonight", "आज", "कल", "परसों"];
const OOPS: &[&str] = &["no wait", "no no", "no sorry", "sorry", "i mean", "wait no", "wait", "oops", "or rather", "actually", "no actually", "नहीं नहीं", "नहीं सॉरी", "सॉरी", "मेरा मतलब", "नहीं sorry", "अरे नहीं", "sorry नहीं"];

fn class(t: &Tok) -> u8 {
    let k = t.key();
    if DAYS.iter().any(|d| key(d) == k) { 1 } else if MONTHS.contains(&k.as_str()) { 2 } else if RELATIVE.contains(&k.as_str()) { 3 } else if k.trim_start_matches(['₹', '$', '€', '£']).starts_with(|c: char| c.is_ascii_digit()) { 4 } else { 0 }
}

/// "at 5, no wait, 6 PM": the later value replaces the earlier one.
fn corrected_values(ts: &mut Vec<Tok>) {
    const UNIT: &[&str] = &["am", "pm", "बजे", "lakh", "लाख", "crore", "करोड"];
    let mut i = 0;
    while i < ts.len() {
        let c = class(&ts[i]);
        if c > 0 {
            let unit = |j: usize| c == 4 && ts.get(j).is_some_and(|t| UNIT.contains(&t.key().as_str()));
            let mut j = i + 1;
            let ua = ts[i].post.is_empty() && unit(j);
            j += ua as usize;
            if let Some((n, _)) = any_at(ts, j, OOPS) {
                let mut b = j + n;
                // a repeated lead-in: "at 5, sorry, at 6"
                if i > 0 && ts.get(b).is_some_and(|t| t.key() == ts[i - 1].key()) {
                    b += 1;
                }
                if ts.get(b).is_some_and(|t| class(t) == c) {
                    let keep_unit = ua && !(ts[b].post.is_empty() && unit(b + 1));
                    let end = if keep_unit { ts[b].post.clone() } else { String::new() };
                    let u = ts.get(i + 1).cloned();
                    ts.drain(i..b);
                    if let Some(mut u) = u.filter(|_| keep_unit) {
                        ts[i].post.clear();
                        u.post = end;
                        ts.insert(i + 1, u);
                    }
                    continue;
                }
            }
        }
        i += 1;
    }
}

fn fillers(ts: &mut Vec<Tok>) {
    const F: &[&str] = &["um", "umm", "uh", "uhh", "uhm", "er", "erm", "hmm", "mmm", "mhm", "उम", "उम्म", "अम्म", "हम्म", "हम्म्म", "अं", "ऊं", "एह"];
    // little words people repeat while they think; बार बार and "that that" are left alone
    const STUTTER: &[&str] = &["the", "a", "an", "i", "we", "you", "he", "she", "they", "it", "to", "of", "in", "on", "and", "but", "so", "is", "are", "my", "your", "this", "for", "with", "at", "if", "मैं", "हम", "तुम", "आप", "वो", "ये", "यह", "वह", "और", "तो", "लेकिन", "कि", "का", "की", "के", "को", "से", "में", "ने", "है", "मुझे", "मेरा", "मेरी", "हमें", "अगर", "क्योंकि"];
    const REPEAT: &[&str] = &["धीरे", "कभी", "अलग", "जल्दी", "बार", "साथ", "छोटे", "छोटी", "बड़े", "बड़ी", "अच्छे", "अच्छी", "नए", "नई", "घर", "रोज", "कहीं", "आगे", "पीछे", "कुछ", "थोड़ा", "थोड़ी", "बहुत", "सुबह", "दिन", "पास", "ऊपर", "बीच", "तरह", "जगह", "गरम", "चलते", "करते", "होते", "जाते"];
    let mut i = 0;
    while i < ts.len() {
        let k = ts[i].key();
        let prev_pause = i == 0 || ts[i - 1].pauses();
        let aside = prev_pause && (at(ts, i, "you know").is_some_and(|n| ts[i + n - 1].post == ",") || k == "like" && ts[i].post == "," || at(ts, i, "i mean").is_some_and(|n| ts[i + n - 1].post == ","));
        let n = if F.contains(&k.as_str()) { 1 } else if aside { if k == "like" { 1 } else { 2 } } else { 0 };
        if n > 0 {
            let post = ts[i + n - 1].post.clone();
            ts.drain(i..i + n);
            if i > 0 && post.contains(ENDS) && !ts[i - 1].ends() {
                ts[i - 1].post = post;
            }
            continue;
        }
        if i > 0 && !k.is_empty() && ts[i - 1].key() == k && (ts[i - 1].post.is_empty() || ts[i - 1].post == ",") {
            // "ignorant of it, it would …" says it twice for a reason
            let meant = ts[i - 1].post == "," && i > 1 && !ts[i - 2].pauses();
            if STUTTER.contains(&k.as_str()) && !meant {
                ts.remove(i - 1);
                continue;
            }
            if ts[i - 1].post.is_empty() && REPEAT.iter().any(|r| key(r) == k) {
                ts[i - 1].core = format!("{}-{}", ts[i - 1].core, ts[i].core);
                ts[i - 1].post = ts[i].post.clone();
                ts.remove(i);
                continue;
            }
        }
        i += 1;
    }
}

/// Spoken marks. `L` sticks to the word before, `R` to the word after, `B` both, `W` stands alone, `N` breaks the line.
enum M {
    L(&'static str),
    R(&'static str),
    B(&'static str),
    W(&'static str),
    N(&'static str),
}
const COMMANDS: &[(&str, M)] = &[
    ("new line", M::N("\n")), ("next line", M::N("\n")), ("नई लाइन", M::N("\n")), ("न्यू लाइन", M::N("\n")), ("नेक्स्ट लाइन", M::N("\n")), ("अगली लाइन", M::N("\n")), ("new लाइन", M::N("\n")),
    ("new paragraph", M::N("\n\n")), ("next paragraph", M::N("\n\n")), ("नया पैराग्राफ", M::N("\n\n")), ("न्यू पैराग्राफ", M::N("\n\n")), ("new पैराग्राफ", M::N("\n\n")),
    ("comma", M::L(",")), ("कॉमा", M::L(",")), ("कोमा", M::L(",")), ("full stop", M::L(".")), ("फुल स्टॉप", M::L(".")), ("पूर्ण विराम", M::L(".")), ("question mark", M::L("?")), ("क्वेश्चन मार्क", M::L("?")), ("प्रश्न चिह्न", M::L("?")),
    ("exclamation mark", M::L("!")), ("exclamation point", M::L("!")), ("semicolon", M::L(";")), ("semi colon", M::L(";")), ("colon", M::L(":")), ("dot dot dot", M::L("…")),
    ("open quote", M::R("\"")), ("open quotes", M::R("\"")), ("close quote", M::L("\"")), ("close quotes", M::L("\"")), ("unquote", M::L("\"")),
    ("open bracket", M::R("(")), ("open brackets", M::R("(")), ("close bracket", M::L(")")), ("close brackets", M::L(")")), ("open parenthesis", M::R("(")), ("close parenthesis", M::L(")")), ("ब्रैकेट ओपन", M::R("(")), ("ब्रैकेट क्लोज", M::L(")")),
    ("hashtag", M::R("#")), ("hash tag", M::R("#")), ("हैशटैग", M::R("#")), ("underscore", M::B("_")), ("अंडरस्कोर", M::B("_")), ("hyphen", M::B("-")), ("हाइफन", M::B("-")), ("forward slash", M::B("/")), ("backslash", M::B("\\")),
    ("ampersand", M::W("&")), ("em dash", M::W("—")), ("asterisk", M::W("*")), ("bullet point", M::N("\n• ")), ("बुलेट पॉइंट", M::N("\n• ")), ("plus sign", M::W("+")), ("equal sign", M::W("=")), ("equals sign", M::W("=")), ("dollar sign", M::R("$")), ("rupee sign", M::R("₹")), ("rupee symbol", M::R("₹")), ("percent sign", M::L("%")), ("copyright symbol", M::W("©")), ("arrow symbol", M::W("→")), ("degree symbol", M::L("°")),
];
const EMOJI: &[(&str, &str)] = &[
    ("smiley", "😊"), ("smiling", "😊"), ("smile", "😊"), ("स्माइली", "😊"), ("laughing", "😂"), ("laugh", "😂"), ("crying", "😢"), ("sad", "😔"), ("heart", "❤️"), ("हार्ट", "❤️"), ("love", "😍"), ("thumbs up", "👍"), ("थम्स अप", "👍"), ("fire", "🔥"), ("फायर", "🔥"), ("party", "🎉"), ("celebration", "🎉"), ("clap", "👏"), ("clapping", "👏"), ("folded hands", "🙏"), ("namaste", "🙏"), ("नमस्ते", "🙏"), ("rocket", "🚀"), ("star", "⭐"), ("ok", "👌"), ("okay", "👌"), ("wink", "😉"), ("thinking", "🤔"), ("cool", "😎"), ("angry", "😠"), ("check mark", "✅"), ("tick", "✅"), ("hundred", "💯"), ("100", "💯"), ("eyes", "👀"), ("strong", "💪"), ("muscle", "💪"), ("cake", "🎂"), ("birthday", "🎂"),
];

fn commands(ts: &mut Vec<Tok>) {
    let mut out: Vec<Tok> = Vec::with_capacity(ts.len());
    let (mut i, mut glue) = (0, None::<&'static str>);
    let mut lead = String::new();
    while i < ts.len() {
        let emoji = EMOJI.iter().filter_map(|(w, e)| {
            let n = at(ts, i, w)?;
            let k = ts.get(i + n)?.key();
            (matches!(k.as_str(), "emoji" | "इमोजी" | "ईमोजी") && ts[i + n - 1].post.is_empty()).then_some((n + 1, *e))
        }).max_by_key(|x| x.0);
        if let Some((n, e)) = emoji {
            // the mark goes before the emoji: "Great job! 🔥"
            let post = ts[i + n - 1].post.trim_end_matches([',', '.', '।']).to_string();
            out.push(Tok { post, ..Tok::new(e) });
            i += n;
            continue;
        }
        let hit = COMMANDS.iter().filter_map(|(w, m)| at(ts, i, w).map(|n| (n, m))).max_by_key(|x| x.0);
        // "a comma", "the colon", "comma separated": talking about the mark
        let about = hit.is_some() && out.last().is_some_and(|t| t.post.is_empty() && matches!(t.key().as_str(), "a" | "an" | "the" | "this" | "that" | "any" | "every" | "in" | "with")) || at(ts, i, "comma separated").is_some() || at(ts, i, "new line of").is_some() || at(ts, i, "next line of").is_some();
        if let Some((n, m)) = hit.filter(|_| !about) {
            let post = ts[i + n - 1].post.clone();
            match m {
                M::N(s) => {
                    let words = out.iter().rev().take_while(|t| !t.is_break()).count();
                    if let Some(t) = out.last_mut().filter(|t| !t.is_break() && words > 3) {
                        while t.post.ends_with(',') {
                            t.post.pop();
                        }
                    }
                    let (br, bullet) = if s.ends_with("• ") { ("\n", true) } else { (*s, false) };
                    if !out.is_empty() || bullet {
                        match out.last_mut() {
                            Some(t) if t.is_break() => if br.len() > t.core.len() { t.core = br.into() },
                            Some(_) => out.push(Tok::new(br)),
                            None => {}
                        }
                    }
                    if bullet {
                        lead.push_str("• ");
                    }
                }
                M::L(s) => match out.last_mut().filter(|t| !t.is_break()) {
                    Some(t) => {
                        // the recognizer's own guess gives way to the mark that was asked for
                        if !matches!(*s, "\"" | ")" | "%" | "°") {
                            t.post = t.post.trim_end_matches([',', '.', '?', '!', '।']).into();
                        }
                        t.post.push_str(s);
                        if matches!(*s, "\"" | ")" | "%" | "°") {
                            t.post.push_str(&post);
                        }
                    }
                    None => {}
                },
                M::R(s) => lead.push_str(s),
                M::B(s) => glue = Some(s),
                M::W(s) => out.push(Tok::new(*s)),
            }
            i += n;
            continue;
        }
        let mut t = ts[i].clone();
        if !lead.is_empty() {
            t.pre.insert_str(0, &std::mem::take(&mut lead));
        }
        if let Some(g) = glue.take() {
            if let Some(p) = out.last_mut().filter(|p| !p.is_break()) {
                p.core = format!("{}{g}{}", p.core, t.core);
                p.post = t.post;
                i += 1;
                continue;
            }
        }
        out.push(t);
        i += 1;
    }
    *ts = out;
}

/// rahul at gmail dot com: rahul@gmail.com; www dot site dot in: www.site.in
fn addresses(ts: &mut Vec<Tok>) {
    const TLD: &[&str] = &["com", "in", "org", "net", "io", "ai", "co", "dev", "app", "edu", "gov", "कॉम", "इन"];
    let latin = |t: &Tok| if t.is_dev() { translit::roman(&t.core).to_lowercase() } else { t.core.to_lowercase() };
    let is_dot = |t: &Tok| matches!(t.key().as_str(), "dot" | "डॉट");
    // join "x dot com" and "x dot co dot in"
    let mut i = 1;
    while i + 1 < ts.len() {
        if is_dot(&ts[i]) && ts[i - 1].post.is_empty() && ts[i].post.is_empty() {
            let k = ts[i + 1].key();
            let www = ts[i - 1].key().starts_with("www");
            if TLD.contains(&k.as_str()) || www || ts.get(i + 2).is_some_and(|t| is_dot(t)) && ts[i + 1].post.is_empty() {
                let tail = match k.as_str() { "कॉम" => "com".into(), "इन" => "in".into(), _ => latin(&ts[i + 1]) };
                ts[i - 1].core = format!("{}.{tail}", latin(&ts[i - 1]));
                ts[i - 1].post = ts[i + 1].post.clone();
                ts.drain(i..i + 2);
                continue;
            }
        }
        i += 1;
    }
    let mut i = 1;
    while i < ts.len() {
        let n = any_at(ts, i, &["at the rate", "at the rate of", "एट द रेट", "at", "एट"]).map(|x| (x.0, x.1.len() > 6));
        if let Some((n, spelled)) = n {
            let host = ts.get(i + n).map(|t| t.core.to_lowercase()).unwrap_or_default();
            let domain = host.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && TLD.contains(&b));
            if domain && ts[i - 1].post.is_empty() && (spelled || !matches!(ts[i - 1].key().as_str(), "me" | "us" | "them" | "it" | "look" | "available" | "is" | "website")) {
                // letters and digits said apart belong to the name: rahul 1 2 3 at gmail.com
                let mut a = i - 1;
                while a > 0 && ts[a].core.bytes().all(|b| b.is_ascii_digit()) && ts[a - 1].post.is_empty() && ts[a - 1].core.is_ascii() {
                    a -= 1;
                }
                let name: String = ts[a..i].iter().map(|t| latin(t)).collect();
                ts[a].core = format!("{name}@{host}");
                ts[a].post = ts[i + n].post.clone();
                ts.drain(a + 1..=i + n);
                i = a + 1;
                continue;
            }
        }
        i += 1;
    }
}

/// "number one ..., number two ..." and "first ..., second ..., third ..." as a numbered list.
fn lists(ts: &mut Vec<Tok>) {
    const ORD: &[&[&str]] = &[
        &["first", "firstly", "first of all", "पहला", "पहली बात", "सबसे पहले"], &["second", "secondly", "दूसरा", "दूसरी बात"], &["third", "thirdly", "तीसरा", "तीसरी बात"],
        &["fourth", "fourthly", "चौथा"], &["fifth", "पांचवा", "पांचवां"], &["sixth"], &["seventh"], &["eighth"], &["ninth"], &["tenth"],
    ];
    let numbered = |ts: &[Tok], i: usize, n: usize| -> Option<usize> {
        let head = any_at(ts, i, &["number", "point number", "point", "नंबर", "पॉइंट", "पॉइंट नंबर", "पॉइंट number"])?.0;
        let k = ts.get(i + head)?.key();
        let words = [["one", "एक"], ["two", "दो"], ["three", "तीन"], ["four", "चार"], ["five", "पांच"], ["six", "छह"], ["seven", "सात"], ["eight", "आठ"], ["nine", "नौ"], ["ten", "दस"]];
        (k == n.to_string() || words.get(n - 1)?.contains(&k.as_str())).then_some(head + 1)
    };
    let find = |ordinal: bool| {
        let mut hits: Vec<(usize, usize)> = vec![];
        for i in 0..ts.len() {
            let n = hits.len() + 1;
            let hit = if ordinal {
                (i == 0 || ts[i - 1].pauses()).then(|| ORD.get(n - 1).and_then(|l| any_at(ts, i, l)).map(|x| x.0)).flatten()
            } else {
                numbered(ts, i, n)
            };
            if let Some(len) = hit {
                if hits.last().is_none_or(|h| i > h.0 + h.1) {
                    hits.push((i, len));
                }
            }
        }
        hits
    };
    let mut hits = find(false);
    if hits.len() < 2 {
        hits = find(true);
        if hits.len() < 3 {
            return;
        }
    }
    if hits.last().is_some_and(|h| h.0 + h.1 >= ts.len()) {
        return;
    }
    for (k, (i, n)) in hits.iter().enumerate().rev() {
        ts.drain(*i..i + n);
        ts[*i].pre.insert_str(0, &format!("{}. ", k + 1));
        if *i > 0 {
            let p = &mut ts[i - 1];
            if !p.is_break() {
                while p.post.ends_with([',', ';']) {
                    p.post.pop();
                }
                if k == 0 && !p.ends() {
                    p.post = ":".into();
                }
                ts.insert(*i, Tok::new("\n"));
            }
        }
        // "first, we ...": the comma after the marker went with it; "and second" leaves an "and"
        if *i > 0 {
            let j = i - 1;
            if k > 0 && matches!(ts[j].key().as_str(), "and" | "और") && ts[j].post.is_empty() {
                ts.remove(j);
            }
        }
    }
}

fn tone(ts: &mut Vec<Tok>, tone: Tone) {
    const LONG: &[(&str, &str)] = &[
        ("don't", "do not"), ("doesn't", "does not"), ("didn't", "did not"), ("can't", "cannot"), ("won't", "will not"), ("isn't", "is not"), ("aren't", "are not"), ("wasn't", "was not"), ("weren't", "were not"),
        ("couldn't", "could not"), ("shouldn't", "should not"), ("wouldn't", "would not"), ("haven't", "have not"), ("hasn't", "has not"), ("i'm", "I am"), ("i've", "I have"), ("i'll", "I will"), ("i'd", "I would"),
        ("we're", "we are"), ("we've", "we have"), ("we'll", "we will"), ("you're", "you are"), ("you've", "you have"), ("you'll", "you will"), ("they're", "they are"), ("they've", "they have"), ("they'll", "they will"),
        ("it's", "it is"), ("that's", "that is"), ("there's", "there is"), ("let's", "let us"), ("gonna", "going to"), ("wanna", "want to"), ("gotta", "have to"), ("kinda", "somewhat"), ("yeah", "yes"), ("yep", "yes"), ("nope", "no"), ("pls", "please"), ("plz", "please"), ("thanks", "thank you"), ("hey", "hello"), ("asap", "as soon as possible"),
    ];
    match tone {
        Tone::Natural => {}
        Tone::Formal => {
            for i in 0..ts.len() {
                let k = ts[i].key();
                // "can't you" turns around when it is written out
                let turned = k.ends_with("n't") && ts.get(i + 1).is_some_and(|t| matches!(t.key().as_str(), "you" | "i" | "we" | "they" | "he" | "she" | "it"));
                let been = k == "it's" && ts.get(i + 1).is_some_and(|t| t.key() == "been");
                if let Some(x) = LONG.iter().find(|x| x.0 == k).filter(|_| !turned) {
                    let w = if been { "it has" } else { x.1 };
                    ts[i].core = if ts[i].core.starts_with(char::is_uppercase) { grammar::cap(w) } else { w.into() };
                }
                ts[i].post = ts[i].post.replace('!', ".");
            }
        }
        Tone::Casual | Tone::Excited => {
            const SHORT: &[(&str, &str, &str)] = &[("do", "not", "don't"), ("does", "not", "doesn't"), ("did", "not", "didn't"), ("is", "not", "isn't"), ("are", "not", "aren't"), ("will", "not", "won't"), ("i", "am", "I'm"), ("i", "have", "I've"), ("i", "will", "I'll"), ("we", "are", "we're"), ("you", "are", "you're"), ("they", "are", "they're"), ("it", "is", "it's"), ("that", "is", "that's"), ("could", "not", "couldn't"), ("should", "not", "shouldn't")];
            let mut i = 0;
            while i + 1 < ts.len() {
                let (a, b) = (ts[i].key(), ts[i + 1].key());
                let open = ts[i].post.is_empty() && ts[i + 1].post.is_empty() && i + 2 < ts.len();
                // "I have a car" keeps its verb
                let verb = !(a == "i" && b == "have") || ts.get(i + 2).is_some_and(|t| t.key().ends_with("ed") || matches!(t.key().as_str(), "been" | "done" | "sent" | "got" | "seen" | "made"));
                if let Some(s) = SHORT.iter().find(|s| s.0 == a && s.1 == b).filter(|_| open && verb) {
                    ts[i].core = if ts[i].core.starts_with(char::is_uppercase) { grammar::cap(s.2) } else { s.2.into() };
                    ts.remove(i + 1);
                }
                i += 1;
            }
            let ends = ts.iter().filter(|t| !t.is_break() && t.ends()).count();
            if tone == Tone::Excited {
                if let Some(t) = ts.last_mut() {
                    t.post = t.post.replace(['.', '।'], "!");
                }
            } else if ends == 1 {
                // one short message: no full stop, the way people text
                if let Some(t) = ts.last_mut() {
                    t.post = t.post.trim_end_matches(['.', '।']).into();
                }
            }
        }
    }
}

fn dictionary(ts: &mut Vec<Tok>, words: &[Entry]) {
    for e in words {
        let to = e.to.trim();
        if to.is_empty() {
            continue;
        }
        for from in e.from.split(',').chain([to]) {
            let from = render(&parse(from)).split_whitespace().map(key).collect::<Vec<_>>().join(" ");
            if from.is_empty() {
                continue;
            }
            let mut i = 0;
            while i < ts.len() {
                if let Some(n) = at(ts, i, &from).filter(|&n| ts[i..i + n - 1].iter().all(|t| t.post.is_empty())) {
                    let post = ts[i + n - 1].post.clone();
                    ts.drain(i + 1..i + n);
                    ts[i].core = to.into();
                    ts[i].post = post;
                }
                i += 1;
            }
        }
    }
}

/// Whether what was said is one of the user's snippets and nothing else.
pub fn whole(raw: &str, o: &Options) -> bool {
    whole_snippet(&parse(&unglue(raw)), &o.snippets).is_some()
}

fn whole_snippet(ts: &[Tok], sn: &[Entry]) -> Option<String> {
    let said: Vec<String> = ts.iter().filter(|t| !t.is_break()).map(|t| key(&translit::roman(&t.core))).collect();
    sn.iter().find(|s| !s.from.trim().is_empty() && parse(&s.from).iter().map(|t| key(&translit::roman(&t.core))).collect::<Vec<_>>() == said).map(|s| s.to.clone())
}

fn inline_snippets(ts: &mut Vec<Tok>, sn: &[Entry]) {
    for s in sn {
        let from = parse(&s.from).iter().map(|t| key(&translit::roman(&t.core))).collect::<Vec<_>>().join(" ");
        // one ordinary word inside a sentence is not a trigger
        if !from.contains(' ') {
            continue;
        }
        let mut i = 0;
        while i < ts.len() {
            if let Some(n) = at(ts, i, &from) {
                let post = ts[i + n - 1].post.clone();
                ts.drain(i + 1..i + n);
                ts[i].core = s.to.clone();
                ts[i].post = if s.to.ends_with(ENDS) { String::new() } else { post };
            }
            i += 1;
        }
    }
}
