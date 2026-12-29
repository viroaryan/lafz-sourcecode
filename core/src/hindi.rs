//! Hindi spelling: matras, the nasal dot and chandrabindu, the dot under a letter, joined letters.
use std::collections::HashMap;
use std::sync::OnceLock;

fn table() -> &'static HashMap<&'static str, &'static str> {
    static M: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    M.get_or_init(|| include_str!("../data/hindi_spelling.tsv").lines().filter_map(|l| l.split_once('\t')).collect())
}

/// Letter and dot as two characters, the way the lists have them; no invisible joiners; nothing doubled.
pub fn clean(w: &str) -> String {
    let mut o = String::with_capacity(w.len());
    for c in w.chars() {
        let two = match c { '\u{0958}' => Some('क'), '\u{0959}' => Some('ख'), '\u{095a}' => Some('ग'), '\u{095b}' => Some('ज'), '\u{095c}' => Some('ड'), '\u{095d}' => Some('ढ'), '\u{095e}' => Some('फ'), _ => None };
        match (two, c) {
            (Some(b), _) => { o.push(b); o.push('\u{093c}'); }
            (_, '\u{200b}' | '\u{feff}') => {}
            // a sign after a sign of the same kind is a slip of the finger
            (_, 'ा' | 'ि' | 'ी' | 'ु' | 'ू' | 'े' | 'ै' | 'ो' | 'ौ' | 'ं' | 'ँ' | '्' | '\u{093c}') if o.ends_with(c) => {}
            _ => o.push(c),
        }
    }
    // a matra typed on its own letter: अा is आ
    for (a, b) in [("अा", "आ"), ("अो", "ओ"), ("अौ", "औ"), ("आे", "ओ"), ("ाे", "ो"), ("ाै", "ौ"), ("एे", "ऐ"), ("इ्", "इ")] {
        if o.contains(a) { o = o.replace(a, b); }
    }
    o
}

/// The word as it is spelled in a book.
pub fn spell(w: &str) -> String {
    let w = clean(w);
    if let Some(r) = table().get(w.as_str()) {
        return r.to_string();
    }
    // जाउंगा, करुंगी, आऊंगा, करूंगा: the I-form of the future
    for (end, right) in [("उंगा", "ऊँगा"), ("उंगी", "ऊँगी"), ("उँगा", "ऊँगा"), ("उँगी", "ऊँगी"), ("ऊंगा", "ऊँगा"), ("ऊंगी", "ऊँगी"), ("ुंगा", "ूँगा"), ("ुंगी", "ूँगी"), ("ुँगा", "ूँगा"), ("ुँगी", "ूँगी"), ("ूंगा", "ूँगा"), ("ूंगी", "ूँगी"), ("ायेगा", "ाएगा"), ("ायेगी", "ाएगी"), ("ायेंगे", "ाएँगे"), ("ायेंगी", "ाएँगी"), ("ाएंगे", "ाएँगे"), ("ाएंगी", "ाएँगी"), ("ाउं", "ाऊँ"), ("ाऊं", "ाऊँ")] {
        if let Some(stem) = w.strip_suffix(end).filter(|s| !s.is_empty() && !(*s == "म" && end.starts_with(['ु', 'ू']))) {
            return format!("{stem}{right}");
        }
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spelling() {
        for (a, b) in [("नही", "नहीं"), ("मै", "मैं"), ("आउंगा", "आऊँगा"), ("करुंगी", "करूँगी"), ("जायेगा", "जाएगा"), ("अाप", "आप"), ("दफ्तर", "दफ़्तर"), ("गाड़ी", "गाड़ी"), ("कीी", "की"), ("मूंगा", "मूंगा"), ("पानी", "पानी")] {
            assert_eq!(spell(a), b, "{a}");
        }
    }
}
