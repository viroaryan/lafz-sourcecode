//! Words with their punctuation held apart, so every rule can look at bare words.

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tok {
    /// Opening marks before the word: `"`, `(`.
    pub pre: String,
    pub core: String,
    /// Marks after the word: `,` `.` `?` `)`.
    pub post: String,
    /// Written against the previous word, with no space.
    pub join: bool,
}

pub const ENDS: [char; 5] = ['.', '?', '!', '।', '…'];

impl Tok {
    pub fn new(core: impl Into<String>) -> Tok {
        Tok { core: core.into(), ..Default::default() }
    }
    pub fn is_break(&self) -> bool {
        self.core.starts_with('\n')
    }
    pub fn key(&self) -> String {
        key(&self.core)
    }
    pub fn ends(&self) -> bool {
        self.is_break() || self.post.contains(ENDS)
    }
    pub fn pauses(&self) -> bool {
        self.ends() || self.post.contains([',', ';', ':'])
    }
    pub fn is_dev(&self) -> bool {
        self.core.chars().any(is_dev)
    }
}

pub fn is_dev(c: char) -> bool {
    ('\u{0900}'..='\u{097f}').contains(&c) && c != '।' && c != '॥'
}

/// One lookup key per word however it was typed: lower case, nukta dropped, chandrabindu as anusvara, plain apostrophe.
pub fn key(w: &str) -> String {
    let mut o = String::with_capacity(w.len());
    for c in w.chars() {
        match c {
            '\u{093c}' | '\u{200c}' | '\u{200d}' => {}
            '\u{0901}' => o.push('\u{0902}'),
            // precomposed nukta letters
            '\u{0958}' => o.push('क'),
            '\u{0959}' => o.push('ख'),
            '\u{095a}' => o.push('ग'),
            '\u{095b}' => o.push('ज'),
            '\u{095c}' => o.push('ड'),
            '\u{095d}' => o.push('ढ'),
            '\u{095e}' => o.push('फ'),
            '\u{095f}' => o.push('य'),
            '’' => o.push('\''),
            c => o.extend(c.to_lowercase()),
        }
    }
    o
}

pub fn parse(text: &str) -> Vec<Tok> {
    let mut out: Vec<Tok> = vec![];
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            match out.last_mut() {
                Some(t) if t.is_break() => t.core.push('\n'),
                _ => out.push(Tok::new("\n")),
            }
        }
        for w in line.split_whitespace() {
            let w: String = w.chars().map(|c| if matches!(c, '“' | '”') { '"' } else { c }).collect();
            let start = w.find(|c: char| !matches!(c, '"' | '(' | '[' | '\'')).unwrap_or(w.len());
            let (pre, rest) = w.split_at(start);
            let mut end = rest.trim_end_matches(|c: char| matches!(c, ',' | '.' | '?' | '!' | ';' | ':' | '"' | ')' | ']' | '।' | '…' | '\'')).len();
            // a.m., p.m., U.S., Mr.: the last dot belongs to the word
            if matches!(&rest[..end], "Mr" | "Mrs" | "Ms" | "Dr" | "Prof" | "St" | "Jr" | "Sr") && rest[end..].starts_with('.') || rest[..end].contains('.') && rest[end..].starts_with('.') && rest[..end].split('.').all(|p| p.chars().count() == 1) {
                end += 1;
            }
            let (core, post) = rest.split_at(end);
            if core.is_empty() {
                // stray punctuation goes to the word before it
                if let Some(t) = out.last_mut().filter(|t| !t.is_break()) {
                    t.post.push_str(post);
                }
                continue;
            }
            out.push(Tok { pre: pre.into(), core: core.into(), post: post.into(), join: false });
        }
    }
    out
}

pub fn render(ts: &[Tok]) -> String {
    let mut s = String::new();
    for t in ts {
        if t.is_break() {
            while s.ends_with(' ') {
                s.pop();
            }
            s.push_str(&t.core);
            continue;
        }
        if !(s.is_empty() || t.join || s.ends_with('\n')) {
            s.push(' ');
        }
        s.push_str(&t.pre);
        s.push_str(&t.core);
        s.push_str(&t.post);
    }
    s.trim_matches(|c: char| c == ' ' ).trim_end().to_string()
}

/// Whether the words at `i` are `phrase` (keys, separated by spaces), with no sentence end inside it.
pub fn at(ts: &[Tok], i: usize, phrase: &str) -> Option<usize> {
    let mut n = 0;
    for p in phrase.split(' ') {
        let t = ts.get(i + n)?;
        if n > 0 && ts[i + n - 1].ends() || t.key() != p {
            return None;
        }
        n += 1;
    }
    Some(n)
}

/// The longest of `list` at `i`.
pub fn any_at<'a>(ts: &[Tok], i: usize, list: &[&'a str]) -> Option<(usize, &'a str)> {
    list.iter().filter_map(|p| at(ts, i, p).map(|n| (n, *p))).max_by_key(|x| x.0)
}
