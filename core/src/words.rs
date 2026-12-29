//! What the keyboard suggests: the rest of a word, the word that was meant, the word after it, and the word under a
//! finger that glides over the keys.
use crate::token::{is_dev, key, parse};
use crate::{devanagari, token};
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang { E, R, V, D }

struct Word {
    text: &'static str,
    next: &'static str,
    common: u8,
    lang: Lang,
    /// Another word written with the same letters (us, US; to in English, to in Hindi).
    twin: u32,
}
#[derive(Clone, Copy)]
struct Node { ch: char, child: u32, side: u32, word: u32, best: u8 }

/// Every word of one script, letter by letter.
struct Tree { words: Vec<Word>, nodes: Vec<Node> }

impl Tree {
    fn new(mut words: Vec<Word>) -> Tree {
        let mut order: Vec<(String, usize)> = words.iter().enumerate().map(|(i, w)| (w.text.to_lowercase(), i)).collect();
        order.sort();
        let mut nodes = vec![Node { ch: '\0', child: NONE, side: NONE, word: NONE, best: 0 }];
        let mut path: Vec<(char, usize)> = vec![];
        for (k, i) in order {
            let same = k.chars().zip(&path).take_while(|(a, b)| *a == b.0).count();
            path.truncate(same);
            for c in k.chars().skip(same) {
                let up = path.last().map_or(0, |p| p.1);
                let id = nodes.len();
                // the newest child comes first
                nodes.push(Node { ch: c, child: NONE, side: nodes[up].child, word: NONE, best: 0 });
                nodes[up].child = id as u32;
                path.push((c, id));
            }
            let Some(end) = path.last() else { continue };
            words[i].twin = nodes[end.1].word;
            nodes[end.1].word = i as u32;
            let c = words[i].common;
            for p in &path {
                nodes[p.1].best = nodes[p.1].best.max(c);
            }
        }
        Tree { words, nodes }
    }
    fn kids(&self, n: u32) -> impl Iterator<Item = (u32, Node)> + '_ {
        let mut k = self.nodes[n as usize].child;
        std::iter::from_fn(move || {
            let n = *self.nodes.get(k as usize)?;
            Some((std::mem::replace(&mut k, n.side), n))
        })
    }
    fn find(&self, w: &str) -> Option<u32> {
        let mut n = 0;
        for c in w.chars() {
            n = self.kids(n).find(|k| k.1.ch == c)?.0;
        }
        Some(n)
    }
    fn here(&self, n: u32) -> impl Iterator<Item = &Word> + '_ {
        let mut w = self.nodes[n as usize].word;
        std::iter::from_fn(move || {
            let x = self.words.get(w as usize)?;
            w = x.twin;
            Some(x)
        })
    }
}

struct Lists { latin: Tree, dev: Tree }
fn lists() -> &'static Lists {
    static L: OnceLock<Lists> = OnceLock::new();
    L.get_or_init(|| {
        let (mut a, mut d) = (Vec::with_capacity(110_000), Vec::with_capacity(30_000));
        for l in include_str!("../data/typing.tsv").lines() {
            let mut p = l.split('\t');
            let lang = match p.next() { Some("e") => Lang::E, Some("r") => Lang::R, Some("v") => Lang::V, _ => Lang::D };
            let (Some(text), Some(n)) = (p.next(), p.next()) else { continue };
            let w = Word { text, next: p.next().unwrap_or(""), common: n.parse().unwrap_or(0), lang, twin: NONE };
            if lang == Lang::D { d.push(w) } else { a.push(w) }
        }
        std::thread::scope(|s| {
            let d = s.spawn(|| Tree::new(d));
            Lists { latin: Tree::new(a), dev: d.join().expect("word list") }
        })
    })
}

/// Loads the lists before the first key is pressed.
pub fn warm() {
    lists();
    devanagari::as_hindi("");
}

/// How common a word is in English, 0 to 255; 0 when it is none.
pub fn as_english(w: &str) -> u8 {
    let t = &lists().latin;
    t.find(w).map_or(0, |n| t.here(n).filter(|w| w.lang == Lang::E).map(|w| w.common.max(1)).max().unwrap_or(0))
}

/// Words the user taught the keyboard, with how often they came.
fn own() -> &'static RwLock<HashMap<String, u32>> {
    static O: OnceLock<RwLock<HashMap<String, u32>>> = OnceLock::new();
    O.get_or_init(Default::default)
}
pub fn learn(w: &str, times: u32) {
    if w.chars().count() > 1 {
        *own().write().unwrap().entry(w.to_string()).or_default() += times;
    }
}
pub fn forget() {
    own().write().unwrap().clear();
}

pub fn known(w: &str) -> bool {
    let k = w.to_lowercase();
    let l = lists();
    let t = if w.chars().any(is_dev) { &l.dev } else { &l.latin };
    t.find(&k).is_some_and(|n| t.here(n).next().is_some()) || own().read().unwrap().keys().any(|o| o.to_lowercase() == k)
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Suggestions {
    pub list: Vec<String>,
    /// The first of them takes the place of what was typed when the word ends.
    pub replace: bool,
}

/// Where a letter lies on the keys, in key widths; a row is 1.35 high.
fn spot(c: char) -> Option<(f32, f32)> {
    for (y, (row, x)) in [("qwertyuiop", 0.5), ("asdfghjkl", 1.0), ("zxcvbnm", 2.0)].iter().enumerate() {
        if let Some(i) = row.find(c) {
            return Some((x + i as f32, 1.35 * y as f32));
        }
    }
    None
}
fn far(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}
/// What it costs that `b` was meant and `a` was hit.
fn slip(a: char, b: char) -> f32 {
    if a == b {
        return 0.0;
    }
    let near: f32 = match (spot(a), spot(b)) { (Some(x), Some(y)) => { let d = far(x, y); if d < 1.2 { 0.85 } else if d < 1.6 { 1.1 } else { 2.2 } } _ => 2.2 };
    // letters that stand for the same sound
    let sound = matches!((a, b), ('i', 'e') | ('e', 'i') | ('w', 'v') | ('v', 'w') | ('z', 'j') | ('j', 'z') | ('a', 'e') | ('e', 'a') | ('o', 'u') | ('u', 'o') | ('c', 'k') | ('k', 'c') | ('s', 'c') | ('c', 's') | ('y', 'i') | ('i', 'y')) ||
        matches!((a, b), ('ि', 'ी') | ('ी', 'ि') | ('ु', 'ू') | ('ू', 'ु') | ('े', 'ै') | ('ै', 'े') | ('ो', 'ौ') | ('ौ', 'ो') | ('ं', 'ँ') | ('ँ', 'ं') | ('श', 'ष') | ('ष', 'श') | ('न', 'ण') | ('ण', 'न') | ('ब', 'व') | ('व', 'ब'));
    if sound { near.min(0.9) } else { near }
}

struct Search<'a> { t: &'a Tree, typed: Vec<char>, most: f32, hits: Vec<(u32, f32, usize)>, work: usize }
impl Search<'_> {
    fn go(&mut self, n: u32, i: usize, cost: f32, last: char) {
        self.work += 1;
        if self.work > 60_000 {
            return;
        }
        let node = self.t.nodes[n as usize];
        if i == self.typed.len() && node.word != NONE {
            self.hits.push((n, cost, 0));
        }
        let c = self.typed.get(i).copied();
        // a letter too many
        if c.is_some() && i > 0 && cost + 1.35 <= self.most {
            let twice = self.typed[i] == self.typed[i - 1];
            self.go(n, i + 1, cost + if twice { 0.6 } else { 1.35 }, last);
        }
        let t = self.t;
        for (k, kid) in t.kids(n) {
            if let Some(c) = c {
                let s = cost + slip(c, kid.ch) * if i == 0 { 1.5 } else { 1.0 };
                if s <= self.most {
                    self.go(k, i + 1, s, kid.ch);
                }
            }
            // a letter missing
            if i > 0 {
                let miss = match kid.ch { '\'' => 0.15, '\u{093c}' => 0.1, x if x == last => 0.6, 'a' | 'h' => 0.95, 'ं' | 'ँ' | '्' => 0.7, _ => 1.15 };
                if cost + miss <= self.most {
                    self.go(k, i, cost + miss, kid.ch);
                }
            }
            // two letters the wrong way round
            if let (Some(c), Some(&d)) = (c, self.typed.get(i + 1)) {
                if c != d && kid.ch == d && cost + 1.0 <= self.most {
                    if let Some((k2, _)) = t.kids(k).find(|x| x.1.ch == c) {
                        self.go(k2, i + 2, cost + 1.0, c);
                    }
                }
            }
        }
    }
    /// The most common words that go on from what was typed.
    fn rest(&mut self, n: u32, want: usize) {
        let mut open = vec![(self.t.nodes[n as usize].best, n, 0usize)];
        let mut got = 0;
        while let Some(at) = open.iter().enumerate().max_by_key(|(_, x)| (x.0, std::cmp::Reverse(x.2))).map(|x| x.0) {
            let (best, n, deep) = open.swap_remove(at);
            if got >= want || open.len() > 4000 {
                break;
            }
            for w in self.t.here(n).filter(|_| deep > 0) {
                if w.common == best {
                    self.hits.push((n, 0.0, deep));
                    got += 1;
                    break;
                }
            }
            open.extend(self.t.kids(n).map(|(k, x)| (x.best, k, deep + 1)));
        }
    }
}

/// The words of the sentence so far, and how much of it is Hindi in Roman letters (0 to 1; .5 when there is none yet).
fn setting(before: &str) -> (String, f32) {
    let from = before.rfind(['.', '?', '!', '।', '\n']).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
    let ts = parse(&before[from..]);
    let last = ts.last().filter(|t| t.post.is_empty()).map(|t| t.core.clone()).unwrap_or_default();
    let ts = &ts[ts.len().saturating_sub(6)..];
    let h = devanagari::hindi_words(ts);
    let share = (h.iter().filter(|x| **x).count() as f32 + 0.8) / (h.len() as f32 + 1.6);
    (last, share)
}

fn dress(typed: &str, w: &str) -> String {
    let mut c = typed.chars();
    if !c.next().is_some_and(char::is_uppercase) {
        return w.to_string();
    }
    if typed.chars().count() > 1 && c.all(|x| !x.is_lowercase()) { w.to_uppercase() } else { crate::grammar::cap(w) }
}

const SHORT: &[(&str, &str)] = &[("i", "I"), ("im", "I'm"), ("ive", "I've"), ("dont", "don't"), ("cant", "can't"), ("wont", "won't"), ("didnt", "didn't"), ("doesnt", "doesn't"), ("isnt", "isn't"), ("thats", "that's"), ("whats", "what's"), ("youre", "you're"), ("theyre", "they're"), ("lets", "let's"), ("wasnt", "wasn't"), ("couldnt", "couldn't"), ("wouldnt", "wouldn't"), ("shouldnt", "shouldn't"), ("havent", "haven't"), ("hasnt", "hasn't"), ("arent", "aren't"), ("teh", "the"), ("recieve", "receive"), ("alot", "a lot")];

/// Up to three words for what is being typed. `before`: the text in front of the word.
pub fn suggest(before: &str, typed: &str) -> Suggestions {
    let l = lists();
    let hindi = typed.chars().any(is_dev) || typed.is_empty() && before.trim_end().chars().next_back().is_some_and(is_dev);
    let t = if hindi { &l.dev } else { &l.latin };
    let (last, share) = setting(before);
    let k = typed.to_lowercase();
    let prior = |w: &Word| match w.lang { Lang::E => -46.0 * (share - 0.5).max(0.0) * 2.0, Lang::R => -46.0 * (0.5 - share).max(0.0) * 2.0, _ => 0.0 };
    let nexts: Vec<&str> = t.find(&last.to_lowercase()).map(|n| {
        let mut v: Vec<&Word> = t.here(n).collect();
        v.sort_by_key(|w| -(w.common as i32 + prior(w) as i32));
        v.iter().flat_map(|w| w.next.split(' ')).filter(|s| !s.is_empty()).collect()
    }).unwrap_or_default();
    if typed.is_empty() {
        let first: &[&str] = if hindi { &["मैं", "आप", "यह"] } else if share > 0.55 { &["hai", "main", "aur"] } else { &["I", "the", "Hi"] };
        let mut list: Vec<String> = vec![];
        for w in nexts.iter().copied().chain(first.iter().copied().filter(|_| last.is_empty())) {
            if !list.iter().any(|x| x == w) && list.len() < 3 {
                list.push(w.to_string());
            }
        }
        return Suggestions { list, replace: false };
    }
    let n = k.chars().count();
    let mut s = Search { t, typed: k.chars().collect(), most: match n { 1 => 0.0, 2 => 0.9, 3 => 1.4, 4..=5 => 2.0, _ => 2.6 }, hits: vec![], work: 0 };
    s.go(0, 0, 0.0, '\0');
    if let Some(at) = t.find(&k) {
        s.rest(at, 12);
    } else if n >= 4 {
        // go on from the best near miss: "tomorr" typed as "tomorow"
        let cut: String = k.chars().take(n - 1).collect();
        if let Some(at) = t.find(&cut) {
            s.rest(at, 4);
        }
    }
    struct C { text: String, score: f32, cost: f32, more: usize, common: u8, lang: Lang }
    let mut c: Vec<C> = vec![];
    for (n, cost, more) in &s.hits {
        for w in t.here(*n) {
            if w.common == 0 && (*cost > 0.0 || *more > 0) {
                continue;
            }
            let follows = if nexts.iter().any(|x| x.eq_ignore_ascii_case(w.text)) { 34.0 } else { 0.0 };
            let score = w.common as f32 + prior(w) + follows - cost * 58.0 - if *more > 0 { 14.0 + 3.0 * *more as f32 } else { 0.0 };
            c.push(C { text: dress(typed, w.text), score, cost: *cost, more: *more, common: w.common, lang: w.lang });
        }
    }
    for (w, times) in own().read().unwrap().iter() {
        let x = w.to_lowercase();
        if x.starts_with(&k) {
            let more = x.chars().count() - n;
            c.push(C { text: dress(typed, w), score: 120.0 + 12.0 * (*times as f32).ln_1p() * 2.0 - 3.0 * more as f32, cost: 0.0, more, common: 200, lang: Lang::V });
        }
    }
    c.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut list: Vec<String> = vec![];
    // as typed, when it is a word: shown first, never changed
    let is_word = known(typed);
    let fixed = SHORT.iter().find(|x| x.0 == k && !(x.0 == "i" && share > 0.8)).map(|x| if typed == "I" { "I".into() } else { dress(typed, x.1) });
    let mine = own().read().unwrap().contains_key(typed);
    let typed_common = c.iter().filter(|x| x.cost == 0.0 && x.more == 0).map(|x| x.common).max().unwrap_or(0);
    let mut replace = false;
    let book = if hindi { crate::hindi::spell(typed) } else { typed.to_string() };
    if hindi && book != typed && !mine {
        replace = true;
        list.push(book);
    } else if let Some(f) = fixed.filter(|_| !mine && !hindi) {
        replace = f != typed;
        list.push(f);
    } else if let Some(b) = c.iter().find(|x| x.more == 0 && x.cost > 0.0) {
        let odd = typed.chars().skip(1).any(char::is_uppercase) || typed.chars().any(|x| x.is_ascii_digit());
        // Hindi has no one spelling in Roman letters, so only a clear slip is put right there
        let sure = if share > 0.62 && !hindi { b.cost <= 1.15 && b.common >= 140 && n >= 4 && b.lang != Lang::V } else { b.common as f32 - b.cost * 34.0 > 46.0 };
        let rare = is_word && !hindi && typed_common < 70 && b.cost <= 1.1 && b.common > typed_common.saturating_add(85) && n >= 3 && share < 0.5;
        if !odd && !mine && n >= 2 && sure && (!is_word || rare) {
            replace = true;
            list.push(b.text.clone());
        }
    }
    if !replace && list.is_empty() {
        // the way the lists write it: monday, Monday
        let own_case = c.iter().filter(|x| x.cost == 0.0 && x.more == 0).max_by(|a, b| a.score.total_cmp(&b.score)).map(|x| x.text.clone()).filter(|x| !typed.chars().any(char::is_uppercase) && x.to_lowercase() == k);
        if let Some(w) = own_case {
            replace = w != typed;
            list.push(w);
        } else {
            list.push(typed.to_string());
        }
    }
    for w in c {
        if list.len() >= if replace { 2 } else { 3 } {
            break;
        }
        if !list.contains(&w.text) && w.text != typed {
            list.push(w.text);
        }
    }
    if replace && !list.contains(&typed.to_string()) {
        list.push(typed.to_string());
    }
    Suggestions { list, replace }
}

/// Hindi typed in English letters: the Devanagari it can be, best first, and words it can grow into.
pub fn suggest_hindi(typed: &str) -> Suggestions {
    let mut list = devanagari::candidates(typed);
    list.truncate(2);
    let l = lists();
    if let Some(at) = l.latin.find(&typed.to_lowercase()) {
        let mut s = Search { t: &l.latin, typed: vec![], most: 0.0, hits: vec![], work: 0 };
        s.rest(at, 10);
        for (n, _, _) in s.hits {
            for w in l.latin.here(n).filter(|w| w.lang == Lang::R) {
                if let Some(d) = devanagari::candidates(w.text).into_iter().next().filter(|d| !list.contains(d)) {
                    list.push(d);
                }
            }
        }
    }
    list.truncate(3);
    Suggestions { replace: !list.is_empty(), list }
}

const DOTS: usize = 32;
fn even(p: &[(f32, f32)]) -> ([(f32, f32); DOTS], f32) {
    let all: f32 = p.windows(2).map(|w| far(w[0], w[1])).sum();
    let mut o = [p[0]; DOTS];
    let step = all / (DOTS - 1) as f32;
    let (mut k, mut gone) = (1, 0.0);
    for w in p.windows(2) {
        let d = far(w[0], w[1]);
        while k < DOTS && step > 0.0 && gone + d >= step * k as f32 - 1e-4 && d > 0.0 {
            let f = ((step * k as f32 - gone) / d).clamp(0.0, 1.0);
            o[k] = (w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f);
            k += 1;
        }
        gone += d;
    }
    for x in o.iter_mut().skip(k) {
        *x = p[p.len() - 1];
    }
    (o, all)
}

/// The word a finger drew. `path`: x, y, x, y… in key widths from the top left of the letters.
pub fn glide(before: &str, path: &[f32]) -> Vec<String> {
    let p: Vec<(f32, f32)> = path.chunks_exact(2).map(|c| (c[0], c[1])).collect();
    if p.len() < 3 {
        return vec![];
    }
    let t = &lists().latin;
    let (last, share) = setting(before);
    let nexts: Vec<&str> = t.find(&last.to_lowercase()).map(|n| t.here(n).flat_map(|w| w.next.split(' ')).collect()).unwrap_or_default();
    let (drawn, long) = even(&p);
    let (a, z) = (p[0], p[p.len() - 1]);
    let mut best: Vec<(f32, u32)> = vec![];
    // every word that starts and ends near where the finger did
    fn walk(t: &Tree, n: u32, pts: &mut Vec<(f32, f32)>, f: &mut dyn FnMut(u32, &[(f32, f32)])) {
        for (k, x) in t.kids(n) {
            let s = spot(x.ch);
            if s.is_none() && x.ch != '\'' {
                continue;
            }
            if let Some(s) = s { pts.push(s) }
            if x.word != NONE && pts.len() > 1 {
                f(k, pts);
            }
            walk(t, k, pts, f);
            if s.is_some() { pts.pop(); }
        }
    }
    let mut score = |n: u32, w: &[(f32, f32)]| {
        if far(w[w.len() - 1], z) > 1.5 {
            return;
        }
        let ideal: f32 = w.windows(2).map(|x| far(x[0], x[1])).sum();
        if ideal > long * 1.5 + 1.0 || ideal < long * 0.55 - 1.0 {
            return;
        }
        let (e, _) = even(w);
        let d = e.iter().zip(&drawn).map(|(a, b)| far(*a, *b)).sum::<f32>() / DOTS as f32;
        if d < 1.1 {
            best.push((-d * 150.0 - 14.0 * far(w[0], a) - 14.0 * far(w[w.len() - 1], z), n));
        }
    };
    for (k, x) in t.kids(0) {
        if let Some(s) = spot(x.ch).filter(|s| far(*s, a) < 1.5) {
            let mut pts = vec![s];
            walk(t, k, &mut pts, &mut score);
        }
    }
    let nexts = &nexts;
    let mut o: Vec<(f32, &str)> = best.iter().flat_map(|&(s, n)| t.here(n).filter(|w| w.common > 0).map(move |w| {
        let lang = match w.lang { Lang::E => (share - 0.5).max(0.0), _ => (0.5 - share).max(0.0) } * 80.0;
        (s + w.common as f32 * 0.55 - lang + if nexts.contains(&w.text) { 20.0 } else { 0.0 }, w.text)
    })).collect();
    o.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut l: Vec<String> = vec![];
    for (_, w) in o {
        if !l.iter().any(|x| key(x) == token::key(w)) {
            l.push(w.to_string());
        }
        if l.len() == 3 {
            break;
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slips_are_put_right() {
        let mut bad = vec![];
        for (before, typed, want) in [
            ("", "teh", "the"), ("I will see you ", "tomorow", "tomorrow"), ("please ", "confrim", "confirm"), ("i ", "dont", "don't"), ("the ", "meetinf", "meeting"), ("", "i", "I"), ("see you on ", "monday", "Monday"),
            ("thank ", "yoi", "you"), ("I ", "recieved", "received"), ("it is ", "definately", "definitely"), ("very ", "beautifull", "beautiful"), ("मैं कल ", "आउंगा", "आऊँगा"), ("मुझे ", "नहि", "नहीं"),
        ] {
            let s = suggest(before, typed);
            if !(s.replace && s.list[0] == want) { bad.push(format!("{typed}: {s:?}, not {want}")); }
        }
        // right as they are, in one language or the other
        for (before, typed) in [("main kal ", "nahi"), ("mujhe ", "pata"), ("kya ", "kar"), ("kal ", "milte"), ("the ", "cat"), ("yaar ", "sun"), ("mai ", "nhi"), ("kya hua ", "bhai"), ("I am ", "going"), ("", "Rahul"), ("bhai ", "tu"), ("yeh ", "wala"), ("kal ", "aaunga"), ("tum ", "kaha"), ("mera ", "kaam"), ("", "OTP"), ("हम ", "नहीं")] {
            let s = suggest(before, typed);
            if s.replace { bad.push(format!("{typed} was changed: {s:?}")); }
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
    #[test]
    fn gliding() {
        let mut bad = vec![];
        for (before, w) in [("", "hello"), ("how are ", "you"), ("see you ", "tomorrow"), ("the ", "meeting"), ("main ", "nahi"), ("mujhe ", "chahiye"), ("kya kar ", "rahe"), ("very ", "good"), ("please ", "send"), ("aap ", "kaise"), ("thank you so ", "much"), ("kal ", "milte")] {
            // a hand that is a little off, and cuts the corners
            let k: Vec<(f32, f32)> = w.chars().filter_map(spot).collect();
            let mut p = vec![];
            for (i, s) in k.windows(2).enumerate() {
                for j in 0..8 { let f = j as f32 / 8.0; p.extend([s[0].0 + (s[1].0 - s[0].0) * f + 0.18 * ((i * 8 + j) as f32).sin(), s[0].1 + (s[1].1 - s[0].1) * f + 0.2]); }
            }
            let e = k[k.len() - 1];
            p.extend([e.0 + 0.2, e.1 + 0.1]);
            let g = glide(before, &p);
            if g.first().is_none_or(|x| x != w) { bad.push(format!("{w}: {g:?}")); }
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
}
