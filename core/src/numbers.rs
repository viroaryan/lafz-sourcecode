//! Numbers, money, percent, clock times and arithmetic signs.
use crate::token::*;

const HI: &[(&str, u64)] = &[
    ("शून्य", 0), ("एक", 1), ("दो", 2), ("तीन", 3), ("चार", 4), ("पांच", 5), ("छह", 6), ("छः", 6), ("छ", 6), ("सात", 7), ("आठ", 8), ("नौ", 9),
    ("दस", 10), ("ग्यारह", 11), ("बारह", 12), ("तेरह", 13), ("चौदह", 14), ("पंद्रह", 15), ("पन्द्रह", 15), ("सोलह", 16), ("सत्रह", 17), ("अठारह", 18), ("उन्नीस", 19),
    ("बीस", 20), ("इक्कीस", 21), ("बाईस", 22), ("तेईस", 23), ("चौबीस", 24), ("पच्चीस", 25), ("छब्बीस", 26), ("सत्ताईस", 27), ("अट्ठाईस", 28), ("उनतीस", 29),
    ("तीस", 30), ("इकतीस", 31), ("बत्तीस", 32), ("तैंतीस", 33), ("चौंतीस", 34), ("पैंतीस", 35), ("छत्तीस", 36), ("सैंतीस", 37), ("अड़तीस", 38), ("उनतालीस", 39),
    ("चालीस", 40), ("इकतालीस", 41), ("बयालीस", 42), ("तैंतालीस", 43), ("चवालीस", 44), ("पैंतालीस", 45), ("छियालीस", 46), ("सैंतालीस", 47), ("अड़तालीस", 48), ("उनचास", 49),
    ("पचास", 50), ("इक्यावन", 51), ("बावन", 52), ("तिरपन", 53), ("चौवन", 54), ("पचपन", 55), ("छप्पन", 56), ("सत्तावन", 57), ("अट्ठावन", 58), ("उनसठ", 59),
    ("साठ", 60), ("इकसठ", 61), ("बासठ", 62), ("तिरसठ", 63), ("चौंसठ", 64), ("पैंसठ", 65), ("छियासठ", 66), ("सड़सठ", 67), ("अड़सठ", 68), ("उनहत्तर", 69),
    ("सत्तर", 70), ("इकहत्तर", 71), ("बहत्तर", 72), ("तिहत्तर", 73), ("चौहत्तर", 74), ("पचहत्तर", 75), ("छिहत्तर", 76), ("सतहत्तर", 77), ("अठहत्तर", 78), ("उनासी", 79),
    ("अस्सी", 80), ("इक्यासी", 81), ("बयासी", 82), ("तिरासी", 83), ("चौरासी", 84), ("पचासी", 85), ("छियासी", 86), ("सत्तासी", 87), ("अट्ठासी", 88), ("नवासी", 89),
    ("नब्बे", 90), ("इक्यानवे", 91), ("बानवे", 92), ("तिरानवे", 93), ("चौरानवे", 94), ("पचानवे", 95), ("छियानवे", 96), ("सत्तानवे", 97), ("अट्ठानवे", 98), ("निन्यानवे", 99),
];
const EN: &[(&str, u64)] = &[
    ("zero", 0), ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7), ("eight", 8), ("nine", 9),
    ("ten", 10), ("eleven", 11), ("twelve", 12), ("thirteen", 13), ("fourteen", 14), ("fifteen", 15), ("sixteen", 16), ("seventeen", 17), ("eighteen", 18), ("nineteen", 19),
    ("twenty", 20), ("thirty", 30), ("forty", 40), ("fourty", 40), ("fifty", 50), ("sixty", 60), ("seventy", 70), ("eighty", 80), ("ninety", 90),
];
const RUPEE: &[&str] = &["rupees", "rupee", "रुपये", "रुपए", "रुपया", "रूपये", "रुपयों", "rs"];
const DOLLAR: &[&str] = &["dollars", "dollar", "डॉलर"];
const EURO: &[&str] = &["euros", "euro", "यूरो"];
const POUND: &[&str] = &["pounds", "पाउंड"];
const PERCENT: &[&str] = &["percent", "percentage", "प्रतिशत", "परसेंट", "फीसदी"];
const BIG: &[&str] = &["lakh", "lakhs", "crore", "crores", "million", "billion", "thousand", "लाख", "करोड", "हजार", "अरब"];
const CLOCK: &[&str] = &["बजे", "am", "pm", "a.m.", "p.m.", "o'clock"];

fn look(t: &[(&str, u64)], k: &str) -> Option<u64> {
    t.iter().find(|x| key(x.0) == k).map(|x| x.1)
}
fn scale(k: &str) -> Option<u64> {
    Some(match k {
        "hundred" | "सौ" => 100,
        "thousand" | "हजार" => 1_000,
        "lakh" | "lakhs" | "लाख" => 100_000,
        "million" => 1_000_000,
        "crore" | "crores" | "करोड" => 10_000_000,
        "billion" => 1_000_000_000,
        _ => return None,
    })
}
fn is(list: &[&str], t: Option<&Tok>) -> bool {
    t.is_some_and(|t| { let k = t.key(); list.iter().any(|x| key(x) == k) })
}
/// 5300, 5,300, 2.5
fn digits(t: &Tok) -> Option<f64> {
    let s = t.core.replace(',', "");
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b == b'.') && s.as_bytes()[0] != b'.').then(|| s.parse().ok()).flatten()
}

/// 1234567 as 12,34,567 or 1,234,567.
pub fn group(n: u64, indian: bool) -> String {
    let s = n.to_string();
    if s.len() <= 3 {
        return s;
    }
    let (head, tail) = s.split_at(s.len() - 3);
    let step = if indian { 2 } else { 3 };
    let mut h = String::new();
    for (i, c) in head.chars().enumerate() {
        if i > 0 && (head.len() - i) % step == 0 {
            h.push(',');
        }
        h.push(c);
    }
    format!("{h},{tail}")
}

/// Number words from `i`: how many words, their value, and whether it is worth digits (not a lone "one", एक, सौ).
fn spoken(ts: &[Tok], i: usize) -> Option<(usize, u64, bool)> {
    let (mut total, mut cur, mut n, mut units) = (0u64, 0u64, 0, 0);
    let mut last_small: Option<u64> = None;
    while let Some(t) = ts.get(i + n) {
        let k = t.key();
        let en = look(EN, &k);
        // "twenty-five"
        let hy = k.split_once('-').and_then(|(a, b)| Some(look(EN, a)? + look(EN, b)?));
        if let Some(v) = hy.or(en).or_else(|| look(HI, &k)) {
            let ok = match last_small {
                None => true,
                Some(p) => en.is_some() && p >= 20 && p % 10 == 0 && v > 0 && v < 10,
            };
            if !ok {
                // digits said one by one (nine eight seven) are not a sum
                return None;
            }
            cur += v;
            last_small = Some(v);
            units += 1;
        } else if let Some(s) = scale(&k) {
            if n == 0 {
                return None;
            }
            if s == 100 {
                cur = cur.max(1) * 100;
            } else {
                total += cur.max(1) * s;
                cur = 0;
            }
            last_small = None;
            units += 1;
        } else if k == "and" && n > 0 && scale(&ts[i + n - 1].key()) == Some(100) && ts.get(i + n + 1).is_some_and(|t| look(EN, &t.key()).is_some()) {
        } else {
            break;
        }
        n += 1;
        if !t.post.is_empty() {
            break;
        }
    }
    (n > 0).then(|| (n, total + cur, units > 1 || total + cur >= 11))
}

/// "nine eight seven six five…": a telephone number, said digit by digit.
fn call_numbers(ts: &mut Vec<Tok>) {
    let one = |t: &Tok| { let k = t.key(); look(EN, &k).or_else(|| look(HI, &k)).filter(|v| *v < 10).or_else(|| (k.len() == 1).then(|| k.parse().ok()).flatten()) };
    let mut i = 0;
    while i < ts.len() {
        let (mut s, mut n, mut said) = (String::new(), 0, 0);
        while let Some(t) = ts.get(i + n) {
            let times = match t.key().as_str() { "double" | "डबल" => 2, "triple" | "ट्रिपल" => 3, _ => 1 };
            let Some(v) = (if times > 1 { ts.get(i + n + 1) } else { Some(t) }).and_then(one) else { break };
            s.push_str(&v.to_string().repeat(times));
            n += if times > 1 { 2 } else { 1 };
            said += 1;
            if !ts[i + n - 1].post.is_empty() {
                break;
            }
        }
        // one two three four five is counting
        let b = s.as_bytes();
        if said >= 5 && b.len() >= 6 && !b.windows(2).all(|w| w[1] == w[0] + 1) {
            merge(ts, i, n, s);
        }
        i += n.max(1);
        if n > 1 && said < 5 {
            i -= n - 1;
        }
    }
}

fn merge(ts: &mut Vec<Tok>, i: usize, n: usize, core: String) {
    let post = ts[i + n - 1].post.clone();
    ts.drain(i + 1..i + n);
    ts[i].core = core;
    ts[i].post = post;
}

pub fn run(ts: &mut Vec<Tok>, indian: bool) {
    // Devanagari digits
    for t in ts.iter_mut() {
        if t.core.chars().any(|c| ('०'..='९').contains(&c)) {
            t.core = t.core.chars().map(|c| if ('०'..='९').contains(&c) { (b'0' + (c as u32 - '०' as u32) as u8) as char } else { c }).collect();
        }
    }
    call_numbers(ts);
    for t in ts.iter_mut() {
        // the recognizer swallows one of three zeros: 50,00 was 50,000
        let g: Vec<&str> = t.core.split(',').collect();
        if g.len() > 1 && g[g.len() - 1] == "00" && g.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit())) && g[0].len() <= 3 {
            t.core.push('0');
        }
    }
    // quarter times: सवा, साढ़े, पौने + hour + बजे
    let mut i = 0;
    while i + 1 < ts.len() {
        let q = match ts[i].key().as_str() { "सवा" => 15i64, "साढे" => 30, "पौने" => -15, _ => 0 };
        if q != 0 && is(&["बजे"], ts.get(i + 2)) {
            if let Some(h) = digits(&ts[i + 1]).map(|x| x as i64).or_else(|| look(HI, &ts[i + 1].key()).map(|x| x as i64)).filter(|h| (1..=12).contains(h)) {
                let (h, m) = if q < 0 { (if h == 1 { 12 } else { h - 1 }, 45) } else { (h, q) };
                merge(ts, i, 2, format!("{h}:{m:02}"));
            }
        }
        i += 1;
    }
    // words to digits
    let mut i = 0;
    while i < ts.len() {
        if let Some((n, v, worth)) = spoken(ts, i) {
            let next = ts.get(i + n);
            let unit = ts[i + n - 1].post.is_empty() && [RUPEE, DOLLAR, EURO, POUND, PERCENT, CLOCK].iter().any(|l| is(l, next));
            // the scale stays a word when the number before it is small: 2 lakh, 5 crore
            let last = ts[i + n - 1].key();
            if n == 2 && BIG[..6].iter().chain(&BIG[7..9]).any(|b| *b == last) && last != "thousand" {
                if let Some(a) = look(EN, &ts[i].key()).or_else(|| look(HI, &ts[i].key())) {
                    ts[i].core = a.to_string();
                    i += 2;
                    continue;
                }
            }
            if worth || unit {
                let year = (1900..2100).contains(&v);
                let s = if v >= 1000 && !year { group(v, indian) } else { v.to_string() };
                merge(ts, i, n, s);
            } else {
                i += n - 1;
            }
        }
        i += 1;
    }
    // "25 हजार" that came with its digits: 25,000. "2 लाख 50 हजार" stays as said
    let mut i = 0;
    while i + 1 < ts.len() {
        let after_big = i > 0 && is(BIG, ts.get(i - 1)) && ts[i - 1].post.is_empty();
        if !after_big && ts[i].post.is_empty() && is(&["हजार", "thousand"], ts.get(i + 1)) {
            if let Some(v) = digits(&ts[i]).map(|v| v * 1000.0).filter(|v| (1000.0..1e6).contains(v) && v.fract() == 0.0) {
                let rest = ts.get(i + 2).filter(|_| ts[i + 1].post.is_empty()).and_then(digits).filter(|r| (1.0..1000.0).contains(r) && r.fract() == 0.0);
                merge(ts, i, if rest.is_some() { 3 } else { 2 }, group((v + rest.unwrap_or(0.0)) as u64, indian));
            }
        }
        i += 1;
    }
    // money, percent, degrees
    let mut i = 0;
    while i + 1 < ts.len() {
        let free = ts[i].post.is_empty();
        if let Some(v) = digits(&ts[i]).filter(|_| free) {
            let big = is(BIG, ts.get(i + 1)) && ts[i + 1].post.is_empty();
            let u = if big { i + 2 } else { i + 1 };
            let sign = if is(RUPEE, ts.get(u)) { "₹" } else if is(DOLLAR, ts.get(u)) { "$" } else if is(EURO, ts.get(u)) { "€" } else if is(POUND, ts.get(u)) { "£" } else { "" };
            if !sign.is_empty() {
                let num = if ts[i].core.contains('.') || v < 1000.0 { ts[i].core.clone() } else { group(v as u64, sign == "₹") };
                if big {
                    ts[i].core = format!("{sign}{num}");
                    ts[u - 1].post = ts[u].post.clone();
                    ts.remove(u);
                } else {
                    merge(ts, i, 2, format!("{sign}{num}"));
                }
            } else if !big && is(PERCENT, ts.get(i + 1)) {
                let c = format!("{}%", ts[i].core);
                merge(ts, i, 2, c);
            } else if at(ts, i + 1, "degree celsius").or(at(ts, i + 1, "degrees celsius")).is_some() {
                let c = format!("{}°C", ts[i].core);
                merge(ts, i, 3, c);
            }
        }
        i += 1;
    }
    clock(ts);
    signs(ts);
}

/// 5 pm, 5 p.m., 5 30 pm: 5 PM, 5:30 PM.
fn clock(ts: &mut Vec<Tok>) {
    let mut i = 1;
    while i < ts.len() {
        let k = ts[i].key();
        let two = matches!(k.as_str(), "a" | "p") && ts.get(i + 1).is_some_and(|t| t.key() == "m");
        let m = match k.trim_end_matches('.') { "am" | "a.m" => "AM", "pm" | "p.m" => "PM", "a" if two => "AM", "p" if two => "PM", _ => "" };
        // "5 30 pm" and "five 30 pm": the hour before the minutes
        let hour = |t: &Tok| digits(t).or_else(|| look(EN, &t.key()).map(|v| v as f64)).filter(|v| t.post.is_empty() && (1.0..=12.0).contains(v) && v.fract() == 0.0);
        let timed = ts[i - 1].post.is_empty() && ts[i - 1].core.split_once(':').is_some_and(|(h, m)| h.len() <= 2 && m.len() == 2 && (h.to_owned() + m).bytes().all(|b| b.is_ascii_digit()));
        if !m.is_empty() && (timed || digits(&ts[i - 1]).is_some_and(|v| v <= 59.0) && ts[i - 1].post.is_empty()) {
            if two {
                merge(ts, i, 2, m.into());
            }
            ts[i].core = m.into();
            if let Some(h) = (i >= 2 && ts[i - 1].core.len() == 2 && digits(&ts[i - 1]).is_some_and(|v| v <= 59.0)).then(|| hour(&ts[i - 2])).flatten() {
                let c = format!("{h}:{}", ts[i - 1].core);
                merge(ts, i - 2, 2, c);
                i -= 1;
            }
        }
        i += 1;
    }
}

/// 5 plus 3 equals 8: 5 + 3 = 8. Only between numbers.
fn signs(ts: &mut Vec<Tok>) {
    const S: &[(&str, &str)] = &[("plus", "+"), ("minus", "-"), ("times", "×"), ("into", "×"), ("multiplied by", "×"), ("divided by", "÷"), ("equals", "="), ("equal to", "="), ("is equal to", "="), ("प्लस", "+"), ("माइनस", "-"), ("इंटू", "×")];
    let mut i = 1;
    while i + 1 < ts.len() {
        if ts[i - 1].post.is_empty() && digits(&ts[i - 1]).is_some() {
            if let Some((n, s)) = S.iter().filter_map(|(w, s)| at(ts, i, w).map(|n| (n, *s))).max_by_key(|x| x.0) {
                if ts.get(i + n).is_some_and(|t| digits(t).is_some()) {
                    merge(ts, i, n, s.into());
                }
            }
        }
        i += 1;
    }
}
