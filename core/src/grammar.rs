//! Grammar and punctuation of a sentence: English slips, question marks, commas before clauses, capitals.
use crate::token::*;
use std::collections::HashMap;
use std::sync::OnceLock;

fn proper() -> &'static HashMap<String, &'static str> {
    static M: OnceLock<HashMap<String, &str>> = OnceLock::new();
    M.get_or_init(|| include_str!("../data/proper.txt").split_whitespace().map(|w| (w.to_lowercase(), w)).collect())
}
fn same_case(from: &str, to: &str) -> String {
    if from.chars().next().is_some_and(char::is_uppercase) { cap(to) } else { to.to_string() }
}
pub fn cap(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
fn has(l: &[&str], k: &str) -> bool {
    l.contains(&k)
}

const APOS: &[(&str, &str)] = &[
    ("dont", "don't"), ("doesnt", "doesn't"), ("didnt", "didn't"), ("cant", "can't"), ("wont", "won't"), ("isnt", "isn't"), ("arent", "aren't"), ("wasnt", "wasn't"),
    ("werent", "weren't"), ("couldnt", "couldn't"), ("shouldnt", "shouldn't"), ("wouldnt", "wouldn't"), ("hasnt", "hasn't"), ("havent", "haven't"), ("im", "I'm"), ("ive", "I've"),
    ("youre", "you're"), ("theyre", "they're"), ("weve", "we've"), ("thats", "that's"), ("whats", "what's"), ("heres", "here's"), ("theres", "there's"),
];
const BASE: &[(&str, &str)] = &[
    ("went", "go"), ("came", "come"), ("saw", "see"), ("got", "get"), ("sent", "send"), ("told", "tell"), ("took", "take"), ("made", "make"), ("said", "say"), ("gave", "give"),
    ("found", "find"), ("knew", "know"), ("wrote", "write"), ("bought", "buy"), ("thought", "think"), ("ran", "run"), ("ate", "eat"), ("called", "call"), ("asked", "ask"),
    ("received", "receive"), ("worked", "work"), ("completed", "complete"), ("finished", "finish"), ("started", "start"), ("wanted", "want"), ("replied", "reply"), ("had", "have"), ("understood", "understand"),
];
const DONE: &[(&str, &str)] = &[
    ("went", "gone"), ("came", "come"), ("did", "done"), ("saw", "seen"), ("took", "taken"), ("gave", "given"), ("wrote", "written"), ("ate", "eaten"), ("spoke", "spoken"), ("broke", "broken"),
    ("forgot", "forgotten"), ("chose", "chosen"), ("drove", "driven"), ("began", "begun"), ("knew", "known"), ("ran", "run"), ("became", "become"), ("grew", "grown"), ("flew", "flown"), ("fell", "fallen"),
];
/// he go: he goes. Verbs that are no noun or helper.
const VERBS: &[&str] = &["go", "come", "take", "make", "want", "need", "know", "think", "say", "tell", "give", "get", "see", "look", "work", "live", "like", "love", "eat", "read", "write", "speak", "play", "run", "walk", "sleep", "teach", "learn", "help", "ask", "use", "feel", "keep", "buy", "sell", "send", "pay", "understand", "believe", "drive", "drink", "wake", "sit", "stay", "talk", "watch", "study", "try", "seem", "do", "have"];
/// Things people count.
const COUNTED: &[&str] = &["brother", "sister", "friend", "day", "week", "month", "year", "hour", "minute", "second", "file", "photo", "picture", "message", "email", "call", "meeting", "time", "thing", "question", "answer", "problem", "issue", "mistake", "book", "ticket", "item", "option", "reason", "point", "student", "employee", "customer", "client", "report", "project", "task", "house", "car", "room", "son", "daughter", "rupee", "dollar", "kilometer", "mile"];
const PLURAL: &[(&str, &str)] = &[("peoples", "people"), ("childrens", "children"), ("mens", "men"), ("womens", "women"), ("staffs", "staff"), ("stuffs", "stuff"), ("softwares", "software"), ("sceneries", "scenery"), ("evidences", "evidence"), ("knowledges", "knowledge"), ("informations", "information"), ("advices", "advice"), ("furnitures", "furniture"), ("equipments", "equipment"), ("feedbacks", "feedback"), ("homeworks", "homework"), ("luggages", "luggage")];

/// Slips that have one right answer, whatever the sentence means.
pub fn english(ts: &mut Vec<Tok>) {
    let mut i = 0;
    while i < ts.len() {
        let k = ts[i].key();
        let prev = if i > 0 && !ts[i - 1].ends() { ts[i - 1].key() } else { String::new() };
        let prev2 = if i > 1 && !prev.is_empty() && !ts[i - 2].ends() { ts[i - 2].key() } else { String::new() };
        let next = if ts[i].post.is_empty() { ts.get(i + 1).map(|t| t.key()).unwrap_or_default() } else { String::new() };
        let c = ts[i].core.clone();
        let mut new: Option<&str> = None;
        let mut fixed: Option<String> = None;
        let mut set = |w: &'static str| new = Some(w);
        if k == "i" {
            set("I");
        } else if k.starts_with("i'") {
            set(match k.as_str() { "i'm" => "I'm", "i'll" => "I'll", "i've" => "I've", "i'd" => "I'd", _ => "I" });
        } else if let Some(x) = APOS.iter().find(|x| x.0 == k) {
            set(x.1);
        } else if let Some(x) = PLURAL.iter().find(|x| x.0 == k) {
            set(x.1);
        } else if k == "of" && has(&["could", "should", "would", "must", "might"], &prev) {
            set("have");
        } else if k == "don't" && has(&["he", "she", "it"], &prev) {
            set("doesn't");
        } else if k == "was" && has(&["you", "we", "they"], &prev) && !has(&["of", "and"], &prev2) {
            set("were");
        } else if k == "has" && has(&["i", "you", "we", "they"], &prev) && !has(&["of", "and", "to"], &prev2) {
            set("have");
        } else if k == "have" && has(&["he", "she"], &prev) && (prev2.is_empty() || has(&["that", "because", "and", "but", "so", "think"], &prev2)) {
            set("has");
        } else if has(&["did", "didn't", "doesn't", "don't"], &prev) || prev == "not" && has(&["did", "does", "do"], &prev2) {
            if let Some(x) = BASE.iter().find(|x| x.0 == k) {
                set(x.1);
            } else if let Some(v) = VERBS.iter().find(|v| more(v) == k) {
                set(v);
            }
        } else if has(&["have", "has", "had", "haven't", "hasn't", "hadn't", "i've", "you've", "we've", "they've"], &prev) && DONE.iter().any(|x| x.0 == k) {
            set(DONE.iter().find(|x| x.0 == k).unwrap().1);
        } else if has(&["he", "she", "it"], &prev) && !(prev == "it" && has(&["what's", "what"], &prev2)) && VERBS.contains(&k.as_str()) && !(1..=5).any(|b| i > b && ts[i - 1 - b..i - 1].iter().all(|t| !t.ends()) && has(&["did", "didn't", "does", "doesn't", "will", "won't", "would", "can", "could", "should", "shall", "must", "may", "might", "let", "make", "made", "makes", "help", "helped", "see", "saw", "watch", "watched", "hear", "heard", "suggest", "recommend", "insist", "and", "or", "if", "have", "had"], &ts[i - 1 - b].key())) {
            fixed = Some(more(&k));
        } else if k == "its" && (next.ends_with("ing") && next.len() > 4 && !has(&["building", "meaning", "meeting", "timing", "rating", "opening", "ending", "beginning", "wing", "setting", "pricing", "funding", "thing"], &next) || has(&["a", "the", "an", "not", "been", "very", "too", "so", "ok", "okay", "fine", "good", "great", "important", "urgent", "because", "just", "really", "my", "your", "our", "me", "you", "possible", "going", "about", "hot", "cold", "late"], &next)) {
            set("it's");
        } else if k == "your" && has(&["welcome", "going", "coming", "right", "wrong", "late", "doing", "not", "the", "a", "an", "so", "very", "getting", "making", "looking"], &next) && !(has(&["right", "wrong", "going", "coming"], &next) && ts.get(i + 2).is_some_and(|t| has(&["hand", "side", "leg", "eye", "foot", "arm", "number", "answer", "to"], &t.key()) && next != "going")) {
            set("you're");
        } else if k == "their" && has(&["is", "are", "was", "were", "will"], &next) {
            set("there");
        } else if k == "then" && (prev.ends_with("er") && prev.len() > 4 && !has(&["after", "however", "over", "together", "later", "never", "ever", "another", "remember", "whether", "order", "number", "under", "offer", "dinner", "river", "october", "september", "november", "december", "paper", "letter", "answer", "brother", "sister", "father", "mother"], &prev) || has(&["more", "less", "rather", "better", "worse"], &prev) && !next.is_empty()) {
            set("than");
        } else if k == "to" && has(&["much", "many"], &next) {
            set("too");
        } else if has(&["nothing", "nobody"], &k) && VERBS.contains(&prev.as_str()) && (prev2.ends_with("n't") || has(&["never", "not"], &prev2)) && !has(&["but", "to", "is", "was"], &next) {
            set(if k == "nothing" { "anything" } else { "anybody" });
        } else if k == "said" && has(&["me", "him", "us", "them"], &next) {
            set("told");
        } else if k == "did" && next == "a" && ts.get(i + 2).is_some_and(|t| t.key() == "mistake") {
            set("made");
        } else if k == "with" && prev == "married" {
            set("to");
        } else if k == "much" && has(&["people", "friends", "things", "times", "days", "questions", "problems"], &next) {
            set("many");
        } else if k == "to" && i > 1 && ts[i - 1].key().starts_with(|c: char| c.is_ascii_digit()) && prev2 == "between" {
            set("and");
        } else if COUNTED.contains(&k.as_str()) && i > 0 && ts[i - 1].post.is_empty() && !has(&["number", "step", "point"], &prev2) && !has(&["old", "long", "ago", "plan", "gap", "time"], &next) && !(next == "old") && (many(&prev) || i > 1 && has(&["my", "our", "your", "his", "her", "their", "the"], &prev) && i > 2 && prev2 == "of" && has(&["one", "some", "many", "few"], &ts[i - 3].key())) {
            fixed = Some(more(&k));
        } else if k == "since" && next.bytes().next().is_some_and(|b| b.is_ascii_digit()) && ts.get(i + 2).is_some_and(|t| has(&["years", "months", "days", "weeks", "hours", "minutes", "year", "month", "week"], &t.key())) && !ts.get(i + 3).is_some_and(|t| t.key() == "ago") {
            set("for");
        } else if has(&["a", "an"], &k) && !next.is_empty() && ts[i].core.len() == k.len() && !(k == "a" && next == "a") {
            if let Some(v) = vowel_sound(&ts[i + 1].core) {
                let w = if v { "an" } else { "a" };
                set(w);
            }
        }
        if let Some(w) = new {
            ts[i].core = same_case(&c, w);
        }
        if let Some(w) = fixed {
            ts[i].core = same_case(&c, &w);
        }
        // verbs that need a "to", and the ones that have one too many
        if has(&["me", "us", "him", "them"], &k) && has(&["reply", "explain", "explained", "replied"], &prev) {
            ts.insert(i, Tok::new("to"));
            i += 1;
        }
        if k == "able" && has(&["will", "won't", "should", "might", "must"], &prev) || k == "able" && prev == "not" && prev2 == "will" {
            ts.insert(i, Tok::new("be"));
            i += 1;
        }
        // "today morning", "yesterday night"
        if let Some(w) = match (prev.as_str(), k.as_str()) { ("today", "morning" | "afternoon" | "evening") => Some("this"), ("yesterday", "night") => Some("last"), _ => None } {
            ts[i - 1].core = same_case(&ts[i - 1].core.clone(), w);
        }
        // "Hi, Rahul, ..." and "follow upon the invoice"
        if has(&["hi", "hello", "hey", "dear"], &k) && ts[i].post == "," && ts.get(i + 1).is_some_and(|t| t.post == "," && t.core.starts_with(char::is_uppercase)) {
            ts[i].post.clear();
        }
        if k == "upon" && has(&["follow", "following", "followed"], &prev) {
            ts[i].core = "up".into();
            let post = std::mem::take(&mut ts[i].post);
            ts.insert(i + 1, Tok { post, ..Tok::new("on") });
        }
        let drop = (k == "about" && has(&["discuss", "discussed", "discussing"], &prev))
            || (k == "back" && prev == "revert")
            || (k == "more" && has(&["better", "easier", "faster", "cheaper", "bigger", "smaller"], &next))
            || (k == "am" && prev == "i" && next == "agree")
            || (k == "able" && has(&["can", "could", "cannot", "can't"], &prev) && next == "to")
            || (k == "to" && has(&["can", "could", "cannot", "can't"], &prev))
            || (k == "up" && has(&["cope", "coping"], &prev) && next == "with");
        if drop {
            let post = std::mem::take(&mut ts[i].post);
            ts.remove(i);
            if i > 0 {
                ts[i - 1].post.push_str(&post);
            }
            continue;
        }
        i += 1;
    }
    yesterday(ts);
    // "is waiting since two hours": it began in the past and goes on
    for i in 1..ts.len() {
        let (k, next) = (ts[i - 1].key(), ts[i].key());
        let be = has(&["am", "is", "are", "i'm", "he's", "she's", "it's", "we're", "you're", "they're"], &k);
        if !be || next == "going" && ts.get(i + 1).is_some_and(|t| t.key() == "to") || !next.ends_with("ing") || next.len() < 5 || !ts[i - 1].post.is_empty() {
            continue;
        }
        let end = (i..ts.len()).find(|j| ts[*j].pauses() || *j > i && has(&["that", "who", "which", "because", "if", "when", "can't", "will"], &ts[*j].key())).unwrap_or(ts.len() - 1);
        let long = (i + 1..end).any(|j| has(&["for", "since"], &ts[j].key()) && (ts.get(j + 2).filter(|_| j + 2 <= end).is_some_and(|t| UNITS.contains(&t.key().as_str())) && (many(&ts[j + 1].key()) || has(&["a", "an", "one", "1", "the", "last"], &ts[j + 1].key()) && !(has(&["a", "one"], &ts[j + 1].key()) && has(&["day", "while"], &ts[j + 2].key()))) || ts[j].key() == "since" && has(&["morning", "yesterday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "last"], &ts[j + 1].key())));
        if long {
            let w = match k.as_str() { "am" | "are" => "have been", "is" => "has been", "i'm" => "I've been", "we're" => "we've been", "you're" => "you've been", "they're" => "they've been", "he's" => "he's been", "she's" => "she's been", _ => "it's been" };
            ts[i - 1].core = same_case(&ts[i - 1].core.clone(), w);
        }
    }
}

/// "She go to school yesterday", "I have sent it last week": it is over, so it went and I sent.
fn yesterday(ts: &mut Vec<Tok>) {
    let mut i = 1;
    while i < ts.len() {
        let (who, k) = (ts[i - 1].key(), ts[i].key());
        let contracted = who.strip_suffix("'ve").map(str::to_string);
        let have = contracted.is_some() || has(&["have", "has"], &k);
        if !has(&["i", "you", "we", "they", "he", "she", "it"], contracted.as_deref().unwrap_or(&who)) || !ts[i - 1].post.is_empty() || !ts[i].post.is_empty() && !have && ts[i].ends() {
            i += 1;
            continue;
        }
        let end = (i..ts.len()).find(|j| ts[*j].pauses() || *j > i && has(&["and", "but", "because", "so", "that", "when", "if", "i", "you", "we", "they", "he", "she", "who", "which", "what", "to"], &ts[*j].key()) && ts[*j].key() != "to").unwrap_or(ts.len() - 1);
        let over = (i + 1..=end).any(|j| {
            let (b, w, n) = (ts[j - 1].key(), ts[j].key(), ts.get(j + 1).filter(|_| j < end).map(|t| t.key()).unwrap_or_default());
            !has(&["since", "from", "till", "until", "by", "before", "after", "of", "about", "like", "for"], &b) && (w == "yesterday" && !has(&["is", "was", "were", "will"], &n) || w == "last" && has(&["night", "week", "month", "year"], &n) || w == "ago")
        });
        let asked = (1..=5).any(|b| i > b && ts[i - 1 - b..i - 1].iter().all(|t| !t.ends()) && has(&["did", "didn't", "do", "does", "will", "would", "can", "could", "should", "must", "may", "might", "let", "make", "made", "help", "helped", "see", "saw", "watch", "hear", "heard", "if", "wish", "suggest", "have", "had", "has"], &ts[i - 1 - b].key()));
        if over && !asked {
            if have {
                let at = if contracted.is_some() { i } else { i + 1 };
                let v = ts.get(at).map(|t| t.key()).unwrap_or_default();
                let p = DONE.iter().find(|x| x.1 == v).map(|x| x.0.to_string()).or_else(|| (BASE.iter().any(|x| x.0 == v && v != "had") || v.ends_with("ed") && v.len() > 4).then(|| v.clone()));
                if let Some(p) = p {
                    ts[at].core = p;
                    match contracted {
                        Some(w) => ts[i - 1].core = if w == "i" { "I".into() } else { same_case(&ts[i - 1].core.clone(), &w) },
                        None => { ts.remove(i); }
                    }
                }
            } else if let Some(v) = VERBS.iter().find(|v| **v == k || more(v) == k).filter(|v| !has(&["know", "think", "believe", "have", "do", "seem"], v)) {
                ts[i].core = past(v);
            }
        }
        i += 1;
    }
}
fn past(v: &str) -> String {
    const ODD: &[(&str, &str)] = &[("speak", "spoke"), ("sleep", "slept"), ("teach", "taught"), ("feel", "felt"), ("keep", "kept"), ("sell", "sold"), ("pay", "paid"), ("drive", "drove"), ("drink", "drank"), ("wake", "woke"), ("sit", "sat"), ("read", "read")];
    if let Some(x) = BASE.iter().find(|x| x.1 == v) {
        return x.0.into();
    }
    match ODD.iter().find(|x| x.0 == v) {
        Some(x) => x.1.into(),
        None if v.ends_with('e') => format!("{v}d"),
        None if v.ends_with('y') && !v.ends_with("ay") => format!("{}ied", &v[..v.len() - 1]),
        None => format!("{v}ed"),
    }
}

const UNITS: &[&str] = &["years", "months", "days", "weeks", "hours", "minutes", "year", "month", "week", "hour", "day", "minute", "while"];
fn many(w: &str) -> bool {
    has(&["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "many", "several", "few"], w) || w.bytes().all(|b| b.is_ascii_digit()) && w.parse::<u64>().is_ok_and(|n| n > 1)
}
/// With an s: goes, tries, brothers.
fn more(w: &str) -> String {
    match w {
        "have" => "has".into(),
        _ if w.ends_with('y') && !w.ends_with(['a', 'e', 'o', 'u']) && !["ay", "ey", "oy", "uy"].iter().any(|e| w.ends_with(e)) => format!("{}ies", &w[..w.len() - 1]),
        _ if w.ends_with(['o', 's', 'x']) && w != "photo" || w.ends_with("ch") || w.ends_with("sh") => format!("{w}es"),
        _ => format!("{w}s"),
    }
}

/// Hindi slips the ear can't tell apart, but the sentence can: कि and की, में and मैं, है and हैं and हूँ.
pub fn hindi(ts: &mut [Tok]) {
    for t in ts.iter_mut().filter(|t| t.is_dev()) {
        t.core = t.core.split('-').map(crate::hindi::spell).collect::<Vec<_>>().join("-");
    }
    let mut a = 0;
    for i in 0..ts.len() {
        if ts[i].is_break() {
            a = i + 1;
            continue;
        }
        let k = ts[i].key();
        let prev = if i > a { ts[i - 1].key() } else { String::new() };
        let next = ts.get(i + 1).map(|t| t.key()).unwrap_or_default();
        if k == "की" && matches!(prev.as_str(), "है" | "हैं" | "हूं" | "था" | "थी" | "थे" | "कहा" | "बताया" | "लगता" | "लगा" | "सोचा" | "सुना" | "चाहता" | "चाहती" | "चाहते") && !next.is_empty() {
            ts[i].core = "कि".into();
        } else if k == "में" && i == a && !next.is_empty() {
            ts[i].core = "मैं".into();
        } else if k == "है" {
            let many = prev.ends_with("ते") && prev.chars().count() > 2 || matches!(prev.as_str(), "रहे" | "गए" | "वाले" | "चुके");
            let me = ts[a..i].iter().rposition(|t| t.key() == "मैं").filter(|p| ts[a + p..i].iter().all(|t| t.post.is_empty()) && !ts[a + p + 1..i].iter().any(|t| matches!(t.key().as_str(), "जो" | "कि" | "वो" | "वह" | "यह" | "ये" | "और" | "तो" | "जब")));
            let mine = me.is_some() && (matches!(prev.as_str(), "रहा" | "रही" | "गया" | "गई" | "चुका" | "चुकी") || (prev.ends_with("ता") || prev.ends_with("ती")) && prev.chars().count() > 2);
            if mine { ts[i].core = "हूँ".into() } else if many { ts[i].core = "हैं".into() }
        } else if matches!(k.as_str(), "हो" | "हैं" | "है") && matches!(prev.as_str(), "कैसे" | "कैसी" | "कैसा") && ts[i].post.is_empty() && !next.is_empty() && !matches!(next.as_str(), "जो" | "कि" | "तो" | "और" | "या" | "ना" | "न" | "यह" | "ये" | "जी" | "आप" | "तुम" | "भाई" | "यार" | "सकता" | "सकती" | "सकते" | "गया" | "गई" | "गए" | "रहा" | "रही" | "रहे" | "जाता" | "पाया" | "पाएगा") {
            // "how are you all well": two sentences
            ts[i].post = "?".into();
        }
        if ts[i].ends() {
            a = i + 1;
        }
    }
}

/// Whether a word starts with a vowel sound; None when it can't be told (numbers, symbols, Hindi).
fn vowel_sound(w: &str) -> Option<bool> {
    let k = w.to_lowercase();
    let f = k.chars().next()?;
    if !w.is_ascii() {
        return None;
    }
    if f.is_ascii_digit() {
        return Some(f == '8' || k == "11" || k == "18" || k.starts_with("11th") || k.starts_with("18th"));
    }
    if !f.is_ascii_alphabetic() {
        return None;
    }
    if w.contains('.') && w.chars().all(|c| c.is_ascii_uppercase() || c == '.') {
        return Some("AEFHILMNORSX".contains(w.chars().next()?));
    }
    if w.len() <= 4 && w.len() > 1 && w.chars().all(|c| c.is_ascii_uppercase()) {
        return Some("AEFHILMNORSX".contains(w.chars().next()?) && !matches!(w, "NASA" | "RAM" | "SIM" | "LAN" | "SAP" | "NEET" | "SAAS"));
    }
    if ["hour", "honest", "honou", "honor", "heir"].iter().any(|p| k.starts_with(p)) {
        return Some(true);
    }
    if ["uni", "use", "usu", "eu", "one", "once", "ubiq", "uto", "ura", "ufo"].iter().any(|p| k.starts_with(p)) && !k.starts_with("unin") && !k.starts_with("unim") && !k.starts_with("unid") {
        return Some(false);
    }
    Some("aeiou".contains(f))
}

pub fn proper_nouns(ts: &mut [Tok]) {
    let mut last = String::new();
    for t in ts {
        let before = std::mem::replace(&mut last, t.key());
        if !t.core.is_ascii() || t.core.contains(['@', '/']) {
            continue;
        }
        let k = t.key();
        let (stem, tail) = k.strip_suffix("'s").map_or((k.as_str(), ""), |s| (s, "'s"));
        // these are plain words more often than names
        if has(&["it", "us", "pan", "git", "ram", "excel", "surat", "ac", "notion", "ola", "react", "harsh", "karan", "slack", "flutter", "windows", "tv"], stem) && !t.core.chars().take(stem.len()).all(char::is_uppercase) || has(&["zoom", "outlook"], stem) && !has(&["on", "via", "in", "through", "over"], &before) && !t.core.chars().take(stem.len()).all(char::is_uppercase) {
            continue;
        }
        if has(&["march", "may"], stem) {
            continue;
        }
        if let Some(p) = proper().get(stem) {
            t.core = format!("{p}{tail}");
        }
    }
}

/// "in may", "march 5", "next march": the months that are words too.
pub fn months(ts: &mut [Tok]) {
    for i in 0..ts.len() {
        if has(&["may", "march"], &ts[i].key()) {
            let near = |t: Option<&Tok>| t.is_some_and(|t| t.core.starts_with(|c: char| c.is_ascii_digit()));
            let day = i > 0 && ts[i - 1].post.is_empty() && (near(ts.get(i - 1)) || has(&["in", "by", "since", "until", "till", "last", "next", "of", "from", "before", "after", "early", "late", "mid"], &ts[i - 1].key()));
            if day || ts[i].post.is_empty() && near(ts.get(i + 1)) {
                ts[i].core = cap(&ts[i].core);
            }
        }
    }
}

const PRON: &[&str] = &["i", "we", "you", "he", "she", "they", "it", "there", "this", "that"];

/// Commas a careful writer puts in: before but / so + a new subject, before लेकिन, क्योंकि, इसलिए and the तो of अगर.
pub fn commas(ts: &mut [Tok]) {
    let (mut start, mut cond) = (0, false);
    for i in 0..ts.len() {
        if i > 0 && ts[i - 1].pauses() {
            start = i;
        }
        if i > 0 && ts[i - 1].ends() {
            cond = false;
        }
        let k = ts[i].key();
        let next = ts.get(i + 1).map(|t| t.key()).unwrap_or_default();
        let n = i - start;
        let last = i + 1 == ts.len() || ts[i].ends();
        let before = if last { false } else {
            match k.as_str() {
                "लेकिन" | "मगर" | "क्योंकि" | "क्यूंकि" | "इसलिए" | "इसलिये" | "ताकि" | "वरना" | "बल्कि" => n >= 2,
                "तो" => cond && n >= 2,
                "but" => n >= 2 && has(PRON, &next),
                "so" => n >= 3 && has(PRON, &next) && next != "that",
                "and" => n >= 5 && has(&["i", "we", "he", "she", "they"], &next) && ts.len() - i > 3 && !ts[i - 1].core.starts_with(|c: char| c.is_ascii_uppercase()),
                _ => false,
            }
        };
        if before && ts[i - 1].post.is_empty() {
            ts[i - 1].post.push(',');
            start = i;
        }
        if n == 0 && matches!(k.as_str(), "अगर" | "जब" | "यदि") || matches!(k.as_str(), "अगर" | "यदि") {
            cond = true;
        }
        if k == "तो" {
            cond = false;
        }
        // openers: Actually, ... / यार, ... / नमस्ते, ...
        let first = i == 0 || ts[i - 1].ends();
        let opener = match k.as_str() {
            "actually" | "basically" | "honestly" | "however" | "meanwhile" | "therefore" | "unfortunately" | "fortunately" | "anyway" | "yes" | "okay" | "ok" | "bro" => true,
            "यार" | "नमस्ते" | "नमस्कार" | "हां" | "हेलो" | "हैलो" | "अच्छा" | "ब्रो" | "एक्चुअली" => !matches!(next.as_str(), "है" | "हुआ" | "जी" | "सुनो" | "यार" | "भाई" | "सर"),
            _ => false,
        };
        if first && opener && !last && ts[i].post.is_empty() && ts.len() - i > 3 {
            ts[i].post.push(',');
        }
    }
}

const AUX: &[&str] = &["can", "could", "would", "will", "should", "do", "does", "did", "is", "are", "am", "was", "were", "have", "has", "had", "may", "shall", "isn't", "aren't", "don't", "doesn't", "didn't", "can't", "couldn't", "won't", "wouldn't", "shouldn't", "haven't", "hasn't"];
const SUBJ: &[&str] = &["i", "you", "we", "they", "he", "she", "it", "this", "that", "these", "those", "there", "the", "my", "your", "his", "her", "our", "their", "anyone", "someone", "everyone", "everything"];
const ASK: &[&str] = &["क्या", "कब", "कहां", "कौन", "कैसे", "कैसा", "कैसी", "क्यों", "क्यूं", "कितना", "कितने", "कितनी", "किसने", "किसको", "किसका", "किसकी", "किसके", "किसे", "किधर", "कौनसा", "कौनसी"];

fn asks_en(s: &[Tok]) -> bool {
    // the last clause decides: "Hi Rahul, could you..."
    let from = s[..s.len() - 1].iter().rposition(|t| t.post.contains(',')).map_or(0, |p| p + 1);
    for start in [0, from] {
        let k: Vec<String> = s[start..].iter().map(|t| t.key()).collect();
        let k = &k[k.iter().take_while(|w| has(&["so", "and", "but", "hey", "hi", "hello", "please", "ok", "okay", "bro", "sir", "also", "then", "well"], w)).count()..];
        if k.len() < 2 {
            continue;
        }
        let (a, b) = (k[0].as_str(), k[1].as_str());
        let subj = |w: &str| if has(&["do", "have", "don't", "haven't"], a) { has(&["i", "you", "we", "they"], w) } else { has(SUBJ, w) };
        // "You, sir, are the …", "rarely, if ever, do they …", "Had she known it, she would …" ask nothing
        let tells = start > 0 && (has(&["is", "are", "was", "were", "have", "has", "had"], a) && has(&["the", "my", "our", "his", "her", "their"], b) || s[..start].iter().any(|t| has(&["rarely", "never", "seldom", "neither", "nor", "only"], &t.key())))
            || a == "had" && k.iter().any(|w| has(&["would", "wouldn't", "could", "might"], w)) || a == "would" && b == "that";
        if has(AUX, a) && subj(b) && k.len() > 2 && !tells {
            return true;
        }
        // "..., which is higher than..." describes; only an opening which / who / when asks
        if has(&["what", "why", "how", "when", "where", "who", "which", "whose"], a) && (start == 0 || has(&["what", "why", "how"], a)) {
            if has(AUX, b) && !(has(&["when", "where", "who", "which"], a) && has(SUBJ, b)) || matches!((a, b), ("why", "not") | ("how", "about") | ("what", "about") | ("how", "come")) {
                return true;
            }
            // what time is it, how many people do we need
            if !has(SUBJ, b) && (2..k.len().min(5)).any(|j| has(AUX, &k[j]) && k.get(j + 1).is_some_and(|w| has(SUBJ, w))) {
                return true;
            }
        }
        if has(&["what's", "who's", "where's", "how's", "when's"], a) {
            return true;
        }
    }
    let n = s.len();
    n > 2 && has(&["isn't", "aren't", "don't", "doesn't", "won't", "didn't", "can't"], &s[n - 2].key()) && has(&["it", "you", "we", "they", "he", "she"], &s[n - 1].key())
}

pub fn asks_hi(s: &[Tok]) -> bool {
    let k: Vec<String> = s.iter().map(|t| t.key()).collect();
    if k.len() >= 2 && matches!((k[k.len() - 2].as_str(), k[k.len() - 1].as_str()), ("है" | "हैं", "ना" | "न")) {
        return true;
    }
    let Some(p) = k.iter().position(|w| has(ASK, w)) else { return false };
    // "वह कहाँ गया मुझे पता नहीं", "जेब में क्या है दिखाओ": the end tells that it is no question
    let n = k.len();
    if p > 0 && p + 3 < n && (has(&["पता", "मालूम"], &k[n - 2]) && has(&["है", "नहीं"], &k[n - 1]) || has(&["दिखाओ", "बताओ", "बताइए", "दिखाइए"], &k[n - 1])) {
        return false;
    }
    // पता नहीं कब..., मुझे मालूम है कि कौन..., he told me how: a question inside a statement
    let told = k[..p].iter().any(|w| has(&["पता", "मालूम", "समझ", "देखते", "देखो", "देखना", "समझता", "समझती", "समझते", "जानता", "जानते", "जानती", "बताया", "बताऊंगा", "बताऊंगी", "सोच", "जो", "जैसे"], w)) && !k[..p].iter().any(|w| w == "तुम्हें" || w == "आपको");
    let any = matches!((k[p].as_str(), k.get(p + 1).map(|s| s.as_str())), ("कैसे", Some("भी")) | ("क्या", Some("बात")) | ("कब", Some("का" | "से")) | ("कितना" | "कितनी", Some("अच्छा" | "सुंदर" | "अच्छी")));
    !told && !any
}

/// Ends every sentence with the right mark. `danda`: Hindi sentences take ।
pub fn sentence_ends(ts: &mut [Tok], danda: bool) {
    let mut a = 0;
    for i in 0..ts.len() {
        if ts[i].is_break() {
            a = i + 1;
            continue;
        }
        let end = i + 1 == ts.len() || ts[i].ends() || ts[i + 1].is_break();
        if !end {
            continue;
        }
        let s = a..i + 1;
        let hindi = ts[s.clone()].iter().filter(|t| t.is_dev()).count() * 3 >= s.len();
        let ask = if hindi { asks_hi(&ts[s.clone()]) } else { asks_en(&ts[s.clone()]) };
        let line = ts[..i].iter().rposition(|t| t.is_break()).map_or(0, |p| p + 1);
        let words = i + 1 - line;
        let item = ts[line].pre.contains(['.', '•']);
        let ends_line = ts.get(i + 1).is_some_and(|t| t.is_break());
        let t = &mut ts[i];
        t.post = t.post.replace("...", "…").trim_end_matches('…').to_string();
        // an emoji, a short list item and a greeting on its own line ("Hi Rahul,") take no full stop
        let emoji = !t.core.chars().any(char::is_alphanumeric);
        if emoji || item && words <= 6 || ends_line && words <= 3 && !ask {
            while t.post.ends_with(['.', '।']) {
                t.post.pop();
            }
            a = i + 1;
            continue;
        }
        if !t.post.contains(['?', '!', '.', '।', ':']) {
            while t.post.ends_with([',', ';']) {
                t.post.pop();
            }
            t.post.push('.');
        }
        if ask {
            t.post = t.post.replace(['.', '।'], "?");
        }
        t.post = if hindi && danda { t.post.replace('.', "।") } else { t.post.replace('।', ".") };
        a = i + 1;
    }
}

pub fn capitals(ts: &mut [Tok]) {
    let mut start = true;
    for t in ts {
        if t.is_break() {
            start = true;
            continue;
        }
        if start && !t.core.contains('@') && !t.core.starts_with("http") && !t.core.chars().skip(1).any(char::is_uppercase) {
            t.core = cap(&t.core);
        }
        start = t.ends();
    }
}
