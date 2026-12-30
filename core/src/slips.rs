//! Slips that people make when they speak a second language, where the whole sentence shows what was meant: word order
//! in questions, verbs that do not agree, "suggested me to go".
use crate::grammar::cap;
use crate::token::*;

fn has(l: &[&str], k: &str) -> bool {
    l.contains(&k)
}
const BE: &[&str] = &["is", "are", "was", "were"];
const PRON: &[&str] = &["i", "we", "he", "she", "they", "it", "you"];
const OWNER: &[&str] = &["my", "your", "his", "her", "our", "their", "the"];
const MASS: &[&str] = &["news", "information", "advice", "furniture", "equipment", "luggage", "homework", "software", "money", "weather", "traffic", "knowledge", "feedback"];
const EACH: &[&str] = &["everyone", "everybody", "everything", "someone", "somebody", "something", "nobody", "nothing", "anyone"];
const OWN: &[&str] = &["brother", "brothers", "sister", "sisters", "son", "sons", "daughter", "daughters", "child", "children", "wife", "husband", "car", "cars", "house", "bike", "doubt", "doubts", "idea", "ideas", "phone", "laptop", "dog", "cat", "job"];
const COMPARED: &[&str] = &["taller", "shorter", "older", "younger", "stronger", "weaker", "higher", "lower", "longer", "worse", "better", "easier", "faster", "slower", "cheaper", "bigger", "smaller", "larger", "richer", "smarter", "happier", "busier", "hotter", "colder", "nicer", "safer", "harder", "simpler", "heavier", "lighter"];
const OVER: &[(&str, &str)] = &[("seen", "saw"), ("done", "did")];

fn gerund(v: &str) -> Option<String> {
    Some(match v {
        "meet" | "work" | "hear" | "see" | "speak" | "talk" | "know" | "learn" | "join" | "visit" | "connect" | "catch" | "watch" | "play" | "read" | "go" | "do" | "discuss" | "start" => format!("{v}ing"),
        "get" => "getting".into(),
        "come" | "receive" | "collaborate" | "have" | "welcome" | "make" | "celebrate" => format!("{}ing", &v[..v.len() - 1]),
        _ => return None,
    })
}

pub fn english(ts: &mut Vec<Tok>) {
    let mut a = 0;
    while a < ts.len() {
        if ts[a].is_break() {
            a += 1;
            continue;
        }
        let mut b = (a..ts.len()).find(|j| ts[*j].ends() || ts.get(j + 1).is_none_or(|t| t.is_break())).unwrap_or(ts.len() - 1);
        if ts[a..=b].iter().all(|t| !t.is_dev()) {
            let was = ts.len();
            sentence(ts, a, b);
            b = b + ts.len() - was;
        }
        a = b + 1;
    }
}

fn sentence(ts: &mut Vec<Tok>, a: usize, b: usize) {
    let n = ts.len();
    let mut i = a;
    // the sentence may get longer or shorter as it is put right
    while i <= b + ts.len() - n {
        let b = b + ts.len() - n;
        let k = ts[i].key();
        let word = |j: usize| if j <= b { ts[j].key() } else { String::new() };
        // the words after this one, as long as no mark stands between
        let next = |d: usize| if (i..i + d).all(|j| j < b && ts[j].post.is_empty()) { word(i + d) } else { String::new() };
        let prev = |d: usize| if i >= a + d && (i - d..i).all(|j| ts[j].post.is_empty()) { ts[i - d].key() } else { String::new() };
        let put = |ts: &mut Vec<Tok>, j: usize, w: &str| ts[j].core = if ts[j].core.chars().next().is_some_and(char::is_uppercase) { cap(w) } else { w.into() };
        let (n1, n2, p1, p2) = (next(1), next(2), prev(1), prev(2));

        // the news are: the news is
        if has(&["are", "were", "have"], &k) && (has(MASS, &p1) && !has(&["of", "and", "or"], &p2) || has(EACH, &p1) && !(1..=4).any(|d| has(&["do", "does", "did", "can", "will", "would", "should", "could", "let", "make", "must", "may", "of", "and"], &prev(d + 1))) && !(p1 == "nothing" && k == "have")) {
            put(ts, i, match k.as_str() { "are" => "is", "were" => "was", _ => "has" });
        }
        // there is many, this are
        else if has(&["is", "was"], &k) && p1 == "there" && has(&["many", "several", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"], &n1) {
            put(ts, i, if k == "is" { "are" } else { "were" });
        } else if has(&["are", "were"], &k) && p1 == "there" && has(&["a", "an", "one"], &n1) && !has(&["lot", "few", "couple", "number", "bunch", "hundred", "thousand", "million", "or", "dozen"], &n2) {
            put(ts, i, if k == "are" { "is" } else { "was" });
        } else if k == "this" && i == a && has(&["are", "were"], &n1) {
            put(ts, i, "these");
        }
        // I seen him: I saw him
        else if let Some(x) = OVER.iter().find(|x| x.0 == k).filter(|_| i == a + 1 && has(PRON, &p1)) {
            put(ts, i, x.1);
        }
        // more taller, can to
        else if k == "more" && has(COMPARED, &n1) {
            ts.remove(i);
            continue;
        } else if k == "to" && has(&["must", "should"], &p1) && !n1.is_empty() {
            ts.remove(i);
            continue;
        }
        // look forward to meet you
        else if k == "to" && p1 == "forward" && has(&["look", "looking", "looks", "looked"], &p2) {
            if let Some(g) = gerund(&n1) {
                ts[i + 1].core = g;
            }
        }
        // he told that: he said that
        else if k == "told" && n1 == "that" && !n2.is_empty() && has(&["i", "he", "she", "they", "we", "you"], &p1) && !has(&["was", "were", "been"], &p2) {
            put(ts, i, "said");
        }
        // he suggested me to go: he suggested that I go
        else if has(&["suggested", "recommended"], &k) && n2 == "to" && !next(3).is_empty() {
            if let Some(who) = match n1.as_str() { "me" => Some("I"), "him" => Some("he"), "her" => Some("she"), "us" => Some("we"), "them" => Some("they"), _ => None } {
                ts[i + 1].core = "that".into();
                ts[i + 2].core = who.into();
            }
        }
        // I am having two brothers: I have
        else if k == "having" && has(&["am", "is", "are", "i'm", "he's", "she's", "we're", "they're"], &p1) && (has(OWN, &n1) || has(OWN, &n2) || has(OWN, &next(3)) && !has(&["with", "in", "at", "for", "and"], &n2)) {
            let whole = has(&["am", "is", "are"], &p1);
            if !whole || has(PRON, &p2) {
                if whole {
                    ts[i].core = if p1 == "is" { "has" } else { "have" }.into();
                    ts.remove(i - 1);
                } else {
                    let who = p1.split('\'').next().unwrap_or_default().to_string();
                    ts[i].core = if has(&["he", "she"], &who) { "has" } else { "have" }.into();
                    ts[i - 1].core = if who == "i" { "I".into() } else if i - 1 == a { cap(&who) } else { who };
                }
                continue;
            }
        }
        // living here from 2015: since 2015
        else if k == "from" && (a..i).any(|j| has(&["have", "has", "i've", "we've", "they've", "he's", "she's"], &word(j))) && (a..i).any(|j| word(j) == "been") && (n1.len() == 4 && n1.bytes().all(|c| c.is_ascii_digit()) || has(&["childhood", "yesterday", "morning", "monday", "last"], &n1)) && !(i + 1..=b).any(|j| has(&["to", "till", "until"], &word(j))) {
            put(ts, i, "since");
        }
        // it is a best place: the best
        else if k == "a" && has(&["best", "worst", "biggest", "most"], &n1) && !has(&["friend", "friends", "practice", "case", "seller", "guess", "western"], &n2) && !(n1 == "most" && n2.is_empty()) {
            put(ts, i, "the");
        }
        // each of the students have: has
        else if k == "have" && has(&["each", "one"], &prev(4)) && prev(3) == "of" && !(a..i).any(|j| has(&["do", "does", "did", "will", "can", "should"], &word(j))) {
            put(ts, i, "has");
        }
        // I don't know what is he doing: what he is doing
        else if has(BE, &k) && has(&["what", "where", "who", "when", "why", "how"], &p1) && i >= a + 2 && knows(ts, a, i - 1) {
            if has(PRON, &n1) {
                let (x, y) = (ts[i].core.clone(), ts[i + 1].core.clone());
                (ts[i].core, ts[i + 1].core) = (y, x);
                i += 1;
            } else if has(OWNER, &n1) && !n2.is_empty() && i + 2 == b && !(n1 == "the" && has(&["best", "same", "right"], &n2)) {
                let be = ts.remove(i);
                let post = std::mem::take(&mut ts[i + 1].post);
                ts.insert(i + 2, Tok { post, ..be });
                i += 2;
            }
        }
        // what you are doing: what are you doing
        else if i == a && has(&["what", "where", "why", "when", "how"], &k) && has(PRON, &n1) && has(&["are", "is", "am", "was", "were"], &n2) {
            let rest = b - i - 2;
            let v = if next(3) == "not" { next(4) } else { next(3) };
            let tail = rest - if next(3) == "not" { 1 } else { 0 };
            if v.ends_with("ing") && v.len() > 4 && (tail == 1 || tail == 2 && has(&["now", "today", "tomorrow", "tonight", "here", "there", "bro", "sir", "man", "yaar"], &word(b))) {
                let (x, y) = (ts[i + 1].core.clone(), ts[i + 2].core.clone());
                (ts[i + 1].core, ts[i + 2].core) = (y, x);
                i += 2;
            }
        }
        // me and Rahul went: Rahul and I went
        else if i == a && k == "me" && n1 == "and" && !n2.is_empty() {
            let own = has(OWNER, &n2);
            let (v, last) = if own { (next(4), i + 3) } else { (next(3), i + 2) };
            if has(&["went", "are", "were", "will", "have", "had", "can", "met", "saw", "came", "want", "need", "decided", "did", "do", "go", "played", "ate", "live", "work", "worked", "started", "was", "is"], &v) {
                let mut w: Vec<Tok> = ts.drain(i..=last).collect();
                let (me, and) = (w.remove(0), w.remove(0));
                w[0].core = cap(&w[0].core);
                w.push(and);
                w.push(Tok { core: "I".into(), ..me });
                ts.splice(i..i, w);
                match v.as_str() { "was" => ts[last + 1].core = "were".into(), "is" => ts[last + 1].core = "are".into(), _ => {} }
                i = last;
            }
        }
        i += 1;
    }
}
/// "do you know …", "tell me …": what comes after is no question of its own.
fn knows(ts: &[Tok], a: usize, i: usize) -> bool {
    if (a..i).any(|j| ts[j].pauses()) {
        return false;
    }
    let w = |d: usize| if i >= a + d { ts[i - d].key() } else { String::new() };
    let asked = |v: &str| has(&["tell", "ask", "show", "explain", "told", "asked"], v);
    has(&["know", "understand", "wonder", "remember", "tell", "guess", "forgot"], &w(1)) || asked(&w(2)) && has(&["me", "him", "her", "us", "them", "you"], &w(1)) || w(1) == "idea" && w(2) == "no"
}

/// हम जा रहा है: हम जा रहे हैं. The verb goes with who it is about.
pub fn hindi(ts: &mut Vec<Tok>) {
    // मेरे को: मुझे
    let mut i = 1;
    while i < ts.len() {
        if ts[i].key() == "को" && ts[i - 1].post.is_empty() {
            if let Some(w) = match ts[i - 1].key().as_str() { "मेरे" => Some("मुझे"), "तेरे" => Some("तुझे"), _ => None } {
                ts[i - 1].core = w.into();
                ts[i - 1].post = std::mem::take(&mut ts[i].post);
                ts.remove(i);
                continue;
            }
        }
        i += 1;
    }
    let mut a = 0;
    for b in 0..ts.len() {
        if !(ts[b].pauses() || b + 1 == ts.len() || ts[b + 1].is_break()) {
            continue;
        }
        let s = a..b + 1;
        a = b + 1;
        let k: Vec<String> = ts[s.clone()].iter().map(Tok::key).collect();
        let from = k.iter().take_while(|w| has(&["और", "तो", "फिर", "लेकिन", "पर", "क्या", "अगर", "जब", "कि", "क्योंकि", "इसलिए"], w)).count();
        let Some(who) = k.get(from) else { continue };
        let folk = k.get(from + 1).is_some_and(|w| w == "लोग" || w == "दोनों" || w == "सब");
        let be = match who.as_str() { "तुम" => "हो", "हम" | "आप" => "हैं", "ये" | "वो" | "वे" if folk => "हैं", _ => continue };
        let n = k.len();
        if n < from + 3 || k.get(from + 1).is_some_and(|w| has(&["को", "से", "का", "की", "के", "में", "पर", "ने"], w)) || !matches!(k[n - 1].as_str(), "है" | "हैं" | "हो") {
            continue;
        }
        // another one who does something, or another verb, may be meant
        if k[from + 1..n - 1].iter().any(|w| has(&["मैं", "तुम", "आप", "वो", "वह", "यह", "ये", "कौन", "जो", "कि", "ने", "है", "हैं", "हो", "और", "मुझे", "तुम्हें", "आपको", "हमें", "कोई"], w)) {
            continue;
        }
        let v = k[n - 2].as_str();
        let new = match v { "रहा" | "रहे" => "रहे", "रही" => "रही", "गया" | "गए" => "गए", _ if v.chars().count() > 2 && (v.ends_with("ता") || v.ends_with("ते")) => "", _ => continue };
        let (v, last) = (s.start + n - 2, s.start + n - 1);
        if new.is_empty() {
            let w = ts[v].core.clone();
            if w.ends_with('ा') { ts[v].core = w[..w.len() - 'ा'.len_utf8()].to_string() + "े"; }
        } else {
            ts[v].core = new.into();
        }
        ts[last].core = be.into();
    }
}
