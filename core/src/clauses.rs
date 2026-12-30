//! People talk on without a stop. This finds where one sentence is over and the next begins, and puts the greeting,
//! the "sorry" and the "if" part apart, as in a written text. It only acts where the words leave no doubt.
use crate::token::*;

fn has(l: &[&str], k: &str) -> bool {
    l.contains(&k)
}

const PRON: &[&str] = &["i", "we", "he", "she", "they", "it", "you"];
const SHORT: &[&str] = &["i'm", "i'll", "i've", "i'd", "it's", "it'll", "he's", "he'll", "she's", "she'll", "we're", "we'll", "we've", "they're", "they'll", "they've", "you're", "you'll", "you've", "that's", "there's", "let's"];
const AUX: &[&str] = &["am", "is", "are", "was", "were", "will", "can", "could", "would", "should", "have", "has", "had", "do", "does", "did", "may", "might", "must", "won't", "can't", "couldn't", "wouldn't", "shouldn't", "don't", "doesn't", "didn't", "isn't", "aren't", "wasn't", "weren't", "haven't", "hasn't", "cannot"];
const VERB: &[&str] = &["need", "want", "wanted", "think", "thought", "know", "knew", "hope", "like", "love", "appreciate", "got", "went", "came", "saw", "said", "told", "made", "took", "sent", "called", "tried", "forgot", "missed", "live", "work", "lost", "found", "felt", "feel", "left", "met", "bought", "looks", "sounds", "works", "costs", "went", "asked", "needed", "started", "finished", "seems"];
const ADVERB: &[&str] = &["just", "really", "also", "still", "only", "already", "never", "always", "actually", "even", "probably", "definitely", "totally"];
/// Words that a sentence often ends with, and that no other clause hangs on.
const CLOSE: &[&str] = &["tonight", "today", "tomorrow", "yesterday", "now", "soon", "later", "again", "well", "too", "fine", "busy", "late", "ready", "done", "tired", "sick", "hungry", "terrible", "amazing", "awesome", "perfect", "home", "here", "there", "much", "am", "pm", "already", "yet", "anymore", "together",
    "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "morning", "evening", "night", "afternoon", "week", "weekend", "month"];
/// What may stand before a closing word and still belongs to it: on Monday, next week, very late, 5 PM.
const LEAD: &[&str] = &["on", "next", "this", "last", "by", "at", "in", "until", "till", "very", "so", "too", "right", "almost", "for", "really", "from", "back", "good", "to", "tomorrow", "today", "yesterday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
/// After these the next clause is a part of this one: I think tomorrow we…, he said I…
const HOLD: &[&str] = &["think", "thought", "know", "knew", "say", "says", "said", "hope", "guess", "believe", "feel", "that", "because", "and", "but", "so", "if", "when", "or", "maybe", "sure", "me", "him", "her", "us", "them", "than", "as", "what", "how", "where", "who", "which", "why", "while", "until", "since", "before", "after", "the", "a", "an", "one", "every", "any", "each", "first", "to", "not", "neither", "nor", "then", "told", "heard", "means", "wish", "see", "glad", "happy", "sorry", "whether", "though", "although", "except"];
const UNDER: &[&str] = &["if", "when", "whenever", "once", "after", "before", "although", "though", "while", "unless", "because", "since"];
const ORDER: &[&str] = &["call", "text", "let", "please", "tell", "send", "ask", "message", "come", "don't", "just", "give", "bring", "wait", "click", "press", "check", "ping", "email", "remind", "take", "try", "meet"];
const WH: &[&str] = &["what", "how", "where", "who", "which", "why", "when", "whom", "whose"];

/// "i was", "we just need", "it's": a clause of its own begins.
fn begins(k: &[String], i: usize) -> bool {
    let w = |n: usize| k.get(i + n).map(String::as_str).unwrap_or("");
    has(SHORT, w(0)) && !w(1).is_empty() || has(PRON, w(0)) && {
        let v = if has(ADVERB, w(1)) { w(2) } else { w(1) };
        (has(AUX, v) || has(VERB, v)) && !(w(0) == "you" && v == "know" && w(2).is_empty())
    }
}
/// "do you", "is it": a question begins.
fn asks(k: &[String], i: usize) -> bool {
    let w = |n: usize| k.get(i + n).map(String::as_str).unwrap_or("");
    has(&["do", "did", "can", "could", "will", "would", "should", "are", "is", "does"], w(0)) && has(PRON, w(1)) && !w(2).is_empty() && !(w(1) == "it" && has(&["do", "did"], w(0)))
}
fn whole(k: &[String]) -> bool {
    (0..k.len()).any(|i| begins(k, i) || asks(k, i) || has(AUX, &k[i]) && i > 0 && !has(HOLD, &k[i - 1]))
}

enum Cut { Stop, Comma }

/// Where the first sentence of an English run ends: the index of the word that begins the next one.
fn english(k: &[String]) -> Option<(usize, Cut)> {
    let n = k.len();
    // Hey, … / Sorry, … / Good morning everyone, …
    if let Some(j) = greeting(k) {
        return Some((j, Cut::Comma));
    }
    let from = k.iter().take_while(|w| has(&["so", "and", "but", "also", "then", "please", "well"], w)).count();
    let under = k.get(from).is_some_and(|w| has(UNDER, w));
    for i in from + 2..n.saturating_sub(1) {
        let (p, w) = (k[i - 1].as_str(), k[i].as_str());
        if under {
            // "if you need anything call me", "when it rains we will stay"
            let free = i >= from + 3 && !has(HOLD, p) && !has(AUX, p) && !has(PRON, p) && !has(ADVERB, p) && !p.ends_with("n't") && !SHORT.contains(&p) && !has(&["a", "an", "my", "your", "his", "our", "their", "please", "of", "with", "for", "in", "on", "at", "from", "phone", "want", "gonna"], p);
            let noun = i >= 2 && has(&["the", "a", "an", "any", "this", "that", "my", "your"], &k[i - 2]) && !has(&["after", "before"], &k[from]);
            let clause = begins(k, i) && (!noun || has(&["will", "can", "would", "won't", "can't"], &k[i + 1]) || w.ends_with("'ll"));
            if free && !k[from..i].iter().skip(1).any(|x| has(&["and", "or", "that"], x)) && (has(ORDER, w) && !(noun && !has(&["please", "let", "don't", "tell"], w)) || clause || asks(k, i)) {
                return Some((i, Cut::Comma));
            }
            continue;
        }
        // "how are you i am fine"
        if i >= 3 && k[i - 3..i] == ["how", "are", "you"] && begins(k, i) {
            return Some((i, Cut::Stop));
        }
        if !whole(&k[..i]) {
            // "thanks for your help i really appreciate it"
            if k[from] == "thanks" || k[from] == "thank" {
                if i > from + 2 && w == "i" && has(&["really", "appreciate", "will", "am", "owe"], &k[i + 1]) || i > from + 2 && has(&["i'll", "i'm", "it's"], w) {
                    return Some((i, Cut::Stop));
                }
            }
            continue;
        }
        if has(CLOSE, p) && (begins(k, i) || asks(k, i) || has(WH, w) && asks(k, i + 1)) {
            // "I think on Monday we will go": what stands before the time decides
            let mut b = i - 1;
            while b > 0 && (has(LEAD, &k[b - 1]) || k[b - 1].bytes().all(|c| c.is_ascii_digit() || c == b':')) {
                b -= 1;
            }
            // "so tired he couldn't", "since he isn't well he will": what follows belongs to it
            let tied = has(&["so", "too"], &k[i - 2]) && !has(&["am", "pm"], p) || p == "yet" && !k[..i].iter().any(|x| x.ends_with("n't") || x == "not") || k[..i].iter().any(|x| has(&["if", "when", "since", "because", "while", "although", "though", "until", "whether"], x));
            if b > from && !has(HOLD, &k[b - 1]) && !tied {
                return Some((i, Cut::Stop));
            }
        }
        // "sorry I'm late traffic was terrible"
        if has(&["late", "busy", "tired", "sick", "fine"], p) && has(&["was", "is", "were"], &k[i + 1]) && !has(HOLD, w) && !has(WH, w) && !has(AUX, w) && w.len() > 3 && (has(SHORT, &k[i - 2]) || has(&["am", "was"], &k[i - 2])) && i + 2 < n {
            return Some((i, Cut::Stop));
        }
        // "I am going out do you need anything"
        if asks(k, i) && !has(HOLD, p) && !has(AUX, p) && !has(PRON, p) && !has(SHORT, p) && !p.ends_with("'d") && !has(ADVERB, p) && p != "ever" && !k[..i].iter().any(|x| has(WH, x) || has(&["neither", "nor", "only", "how", "than", "as"], x)) {
            return Some((i, Cut::Stop));
        }
        if w == "please" && i >= from + 4 && has(&["check", "find", "let", "send", "call", "confirm", "reply", "do", "don't", "make", "help", "share", "give", "tell", "wait", "review", "see", "come", "note"], &k[i + 1]) && !has(HOLD, p) && !has(AUX, p) && !has(PRON, p) {
            return Some((i, Cut::Stop));
        }
        if w == "neither" && k[i + 1] == "do" {
            return Some((i, Cut::Comma));
        }
    }
    None
}

/// How many words greet, call or react before the sentence itself begins; None when there is nothing after them.
fn greeting(k: &[String]) -> Option<usize> {
    const WHO: &[&str] = &["sir", "ma'am", "madam", "everyone", "everybody", "all", "guys", "team", "friends", "bro", "dear", "यार", "भाई", "सर", "मैडम", "दोस्त", "दोस्तों", "जी", "ब्रो", "yaar", "bhai"];
    const NEXT: &[&str] = &["कल", "आज", "अभी", "मैं", "मैंने", "हम", "तुम", "तुमने", "तू", "आप", "आपने", "मुझे", "मेरा", "मेरी", "मेरे", "क्या", "कब", "कहां", "कैसे", "क्यों", "वो", "वह", "यह", "ये", "सुनो", "please", "प्लीज", "फिर", "ठीक", "सब", "इधर"];
    let w = |n: usize| k.get(n).map(String::as_str).unwrap_or("");
    let mut j = match (w(0), w(1)) {
        ("good", "morning" | "evening" | "afternoon" | "night") => 2,
        ("गुड", "मॉर्निंग" | "इवनिंग" | "नाइट" | "आफ्टरनून") => 2,
        ("oh", "my") if w(2) == "god" => 3,
        ("oh", "no") | ("happy", "birthday") | ("no", "problem") => 2,
        ("अच्छा", "सुनो") | ("अरे", "वाह" | "यार" | "भाई") => 2,
        ("hi" | "hello" | "hey" | "sorry" | "wow" | "oh" | "no" | "yeah" | "yep" | "nope" | "sure" | "congratulations" | "सॉरी" | "हेलो" | "हैलो" | "हाय" | "नमस्ते" | "वाह" | "सुनो" | "देखो" | "नहीं" | "भाई" | "यार", _) => 1,
        _ => return None,
    };
    let (first, called) = (w(0).to_string(), j);
    while has(WHO, w(j)) {
        j += 1;
    }
    let next = w(j);
    // a clause must follow, and more than a word of it
    if k.len() < j + 2 || next == "to" || next == "and" || next == "from" {
        return None;
    }
    let clause = begins(k, j) || asks(k, j) || has(NEXT, next);
    let ok = match first.as_str() {
        "good" | "गुड" | "happy" => clause || has(&["hope", "how", "have", "let", "just", "many", "please", "this", "thank", "thanks", "what"], next),
        "hi" | "hello" | "hey" | "हेलो" | "हैलो" | "हाय" | "नमस्ते" => clause || has(&["how", "what", "where", "when", "why", "this", "please", "just", "thanks", "thank"], next) || j > called,
        "भाई" | "यार" | "सुनो" | "देखो" | "नहीं" => has(NEXT, next) && !(has(&["सुनो", "देखो"], &first) && next == "मेरी"),
        "अच्छा" | "अरे" | "वाह" => next != "है",
        "oh" if called == 1 => clause || has(&["what", "really", "okay", "yes"], next),
        "no" if called == 1 => clause || has(&["not", "thanks", "thank", "wait"], next),
        _ => clause || has(&["this", "how", "what", "the", "my"], next) && has(&["wow", "sorry"], &first),
    };
    ok.then_some(j)
}

const START: &[&str] = &["मैं", "मैंने", "मुझे", "मेरा", "मेरी", "हम", "हमने", "हमें", "हमारा", "तुम", "तुमने", "तुम्हें", "आप", "आपने", "आपको", "वो", "वह", "उसने", "उसे", "उन्होंने", "उन्हें", "यह", "ये", "sorry", "please", "प्लीज"];
const TELLS: &[&str] = &["लगता", "लगा", "पता", "मालूम", "सोचता", "सोचती", "सोचा", "कहा", "कहता", "कहती", "बोला", "बोली", "बोलता", "बताया", "उम्मीद", "सकता", "मतलब", "यकीन", "चाहता", "चाहती", "चाहते", "सुना", "देखा", "याद", "जानता", "जानती", "जानते", "समझता", "समझती", "समझते", "लग", "सोच", "कह", "बोल", "पूछा"];
const RELATIVE: &[&str] = &["जो", "जब", "जहां", "जैसे", "जितना", "जितने", "जितनी", "जिसने", "जिसको", "जिसका", "जिसकी", "जिसके", "जिसे", "जिस", "जिन", "जिन्हें", "जिन्होंने", "जिनके", "जिनका", "जिनकी", "जिनको", "अगर", "यदि", "चाहे"];

/// A verb a Hindi sentence can end with.
fn ends_hi(k: &[String], i: usize) -> bool {
    let w = k[i].as_str();
    let stem = i > 0 && !k[i - 1].bytes().all(|b| b.is_ascii_digit()) && has(&["कर", "दे", "भेज", "बता", "ले", "रख", "छोड", "आ", "जा", "मार", "बोल", "send", "call"], &k[i - 1]);
    matches!(w, "है" | "हैं" | "हूं" | "था" | "थी" | "थे" | "आओ" | "जाओ" | "करो" | "बताओ" | "रुको" | "दीजिए" | "कीजिए" | "लीजिए" | "आइए" | "चाहिए") || stem && matches!(w, "दो" | "लो" | "देना")
        || w.chars().count() > 3 && ["ूंगा", "ूंगी", "ऊंगा", "ऊंगी", "एगा", "एगी", "ेगा", "ेगी", "ेंगे", "ेंगी", "एंगे", "एंगी", "ओगे", "ोगे", "ओगी", "ोगी"].iter().any(|e| w.ends_with(e))
}

fn hindi(k: &[String]) -> Option<(usize, Cut)> {
    if let Some(j) = greeting(k) {
        return Some((j, Cut::Comma));
    }
    if k.len() > 3 && k[0] == "क्या" && k[1] == "हुआ" && has(&["सब", "तुम", "आप", "मुझे", "कुछ"], &k[2]) {
        return Some((2, Cut::Stop));
    }
    for i in 1..k.len().saturating_sub(1) {
        let w = k[i].as_str();
        let left = k.len() - i;
        let relative = k[..i].iter().any(|x| has(RELATIVE, x));
        // "जब तुम free हो तब call करना"
        if relative && i >= 3 && matches!(w, "तब" | "वहां" | "वैसे" | "उतना" | "उतने") {
            return Some((i, Cut::Comma));
        }
        if !ends_hi(k, i - 1) {
            continue;
        }
        // "…किया था पर तुमने…": after a verb it is "but", not "on"
        if w == "पर" && left > 2 {
            return Some((i, Cut::Comma));
        }
        let told = k[i.saturating_sub(3)..i].iter().any(|x| has(TELLS, x)) || has(&["बताओ", "बताइए", "देखो"], &k[i - 1]) && k[i..].iter().any(|x| has(&["क्या", "कब", "कहां", "कौन", "कैसे", "क्यों", "कितना", "कितने", "किसने", "कौनसी", "कौनसा"], x)) || w == "वो" && k[i + 1] == "जो";
        // "कहां हो तुम": who it is about can come last
        if !has(START, w) || left < 3 || told {
            continue;
        }
        return Some((i, if relative || i <= 6 { Cut::Comma } else { Cut::Stop }));
    }
    None
}

pub fn run(ts: &mut Vec<Tok>) {
    although(ts);
    let mut a = 0;
    while a < ts.len() {
        if ts[a].is_break() {
            a += 1;
            continue;
        }
        let b = (a..ts.len()).find(|j| ts[*j].pauses() || ts.get(j + 1).is_none_or(|t| t.is_break())).unwrap_or(ts.len() - 1);
        let k: Vec<String> = ts[a..=b].iter().map(Tok::key).collect();
        let dev = ts[a..=b].iter().filter(|t| t.is_dev()).count();
        let fresh = a == 0 || ts[a - 1].ends();
        let cut = if dev * 3 >= k.len() { hindi(&k) } else if dev == 0 { english(&k) } else { greeting(&k).map(|j| (j, Cut::Comma)) };
        // a greeting greets only at the beginning
        let cut = cut.filter(|c| fresh || greeting(&k) != Some(c.0));
        if let Some((n, c)) = cut {
            let asked = matches!(c, Cut::Comma) && dev * 3 >= k.len() && n > 2 && greeting(&k) != Some(n) && (crate::grammar::asks_hi(&ts[a..a + n]) || crate::grammar::asks_hi(&ts[a + n..=b])) && !k[..n].iter().any(|x| has(RELATIVE, x));
            ts[a + n - 1].post.push(if asked || matches!(c, Cut::Stop) { '.' } else { ',' });
            a += n;
            continue;
        }
        a = b + 1;
    }
    thanks(ts);
}

/// "…, but" after "although" says it twice.
fn although(ts: &mut Vec<Tok>) {
    let mut i = 0;
    while i < ts.len() {
        if has(&["although", "though"], &ts[i].key()) && (i == 0 || ts[i - 1].ends()) {
            let end = (i..ts.len()).find(|j| ts[*j].ends()).unwrap_or(ts.len());
            if let Some(j) = (i + 3..end).find(|j| ts[*j].key() == "but") {
                ts.remove(j);
                if ts[j - 1].post.is_empty() {
                    ts[j - 1].post.push(',');
                }
            }
        }
        i += 1;
    }
}

/// "… कर दीजिए thank you": thanks at the end are a sentence of their own.
fn thanks(ts: &mut [Tok]) {
    for i in 3..ts.len() {
        let k = ts[i].key();
        let end = |j: usize| j + 1 == ts.len() || ts[j].ends() || ts[j + 1].is_break();
        let mut s = match k.as_str() {
            "thanks" | "धन्यवाद" | "शुक्रिया" | "थैंक्स" if end(i) => i,
            "you" if end(i) && ts[i - 1].key() == "thank" && ts[i - 1].post.is_empty() => i - 1,
            "यू" if end(i) && ts[i - 1].key() == "थैंक" => i - 1,
            _ => continue,
        };
        while s > 0 && ts[s - 1].post.is_empty() && has(&["बहुत", "बहुत-बहुत", "आपका", "many"], &ts[s - 1].key()) {
            s -= 1;
        }
        if s < 3 || ts[s - 1].pauses() || ts[s - 1].is_break() || has(&["say", "saying", "said", "to", "a", "my", "your", "and", "of", "with", "no", "big", "को", "का", "और", "से", "लिए", "लिये", "लिया", "पर", "पे", "के", "wanted", "just", "the"], &ts[s - 1].key()) {
            continue;
        }
        ts[s - 1].post.push('.');
    }
}
