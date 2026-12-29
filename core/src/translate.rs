//! Hindi to English and back, on the device. Runs the small translation models Mozilla makes for Firefox (Marian
//! transformers: 6 encoder layers, 2 decoder layers with a simple recurrent unit, 8-bit weights).
use crate::token::is_dev;
use std::collections::HashMap;
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

const D: usize = 256;
const HEADS: usize = 8;
const HEAD: usize = D / HEADS;

// ---- words into pieces (SentencePiece, unigram)

struct Vocab {
    pieces: Vec<String>,
    ids: HashMap<String, (u32, f32)>,
    longest: usize,
    unk: f32,
}

/// The fields of a protobuf message: (number, value). Lengths and varints are enough for this file.
fn fields(b: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
        let (mut v, mut s) = (0u64, 0);
        loop {
            let x = *b.get(*i)?;
            *i += 1;
            v |= ((x & 127) as u64) << s;
            if x < 128 {
                return Some(v);
            }
            s += 7;
            if s > 63 {
                return None;
            }
        }
    }
    let (mut i, mut o) = (0, vec![]);
    while i < b.len() {
        let t = varint(b, &mut i)?;
        let a = i;
        let (a, e) = match t & 7 {
            0 => { varint(b, &mut i)?; (a, i) }
            1 => (a, a + 8),
            2 => { let n = varint(b, &mut i)? as usize; (i, i.checked_add(n)?) }
            5 => (a, a + 4),
            _ => return None,
        };
        o.push((t >> 3, b.get(a..e)?));
        i = e;
    }
    Some(o)
}

impl Vocab {
    fn read(b: &[u8]) -> Option<Vocab> {
        let mut v = Vocab { pieces: vec![], ids: HashMap::new(), longest: 0, unk: 0.0 };
        for (n, m) in fields(b)? {
            if n != 1 {
                continue;
            }
            let (mut s, mut score, mut kind) = (String::new(), 0.0, 1);
            for (k, x) in fields(m)? {
                match k {
                    1 => s = String::from_utf8(x.to_vec()).ok()?,
                    2 => score = f32::from_le_bytes(x.try_into().ok()?),
                    3 => kind = *x.first()?,
                    _ => {}
                }
            }
            if kind == 1 || kind == 4 {
                v.longest = v.longest.max(s.len());
                v.unk = v.unk.min(score);
                v.ids.insert(s.clone(), (v.pieces.len() as u32, score));
            }
            v.pieces.push(s);
        }
        v.unk -= 10.0;
        (!v.pieces.is_empty()).then_some(v)
    }

    /// The most likely split of `text`, ending with `</s>` (0).
    fn encode(&self, text: &str) -> Vec<u32> {
        let clean: String = text.nfkc().collect();
        let s: String = clean.split_whitespace().map(|w| format!("▁{w}")).collect();
        let n = s.len();
        let mut best: Vec<(f32, usize, u32)> = vec![(f32::NEG_INFINITY, 0, 1); n + 1];
        best[0].0 = 0.0;
        for i in 0..n {
            if !s.is_char_boundary(i) || best[i].0 == f32::NEG_INFINITY {
                continue;
            }
            let one = s[i..].chars().next().map_or(1, char::len_utf8);
            for e in i + one..=(i + self.longest).min(n) {
                if !s.is_char_boundary(e) {
                    continue;
                }
                let hit = self.ids.get(&s[i..e]).copied().or((e == i + one).then_some((1, self.unk)));
                if let Some((id, sc)) = hit {
                    let t = best[i].0 + sc;
                    if t > best[e].0 {
                        best[e] = (t, i, id);
                    }
                }
            }
        }
        let (mut o, mut i) = (vec![0], n);
        while i > 0 {
            o.push(best[i].2);
            i = best[i].1;
        }
        o.reverse();
        o
    }

    fn decode(&self, ids: &[u32]) -> String {
        let s: String = ids.iter().filter(|i| **i > 1).filter_map(|i| self.pieces.get(*i as usize)).map(|s| s.as_str()).collect();
        s.replace('▁', " ").trim().to_string()
    }
}

// ---- numbers

/// `rows` outputs of `cols` inputs each; 8-bit weights, `scale` brings them back.
struct Mat {
    w: Vec<i8>,
    cols: usize,
    scale: f32,
}

/// Values as 11-bit whole numbers, and what one step is worth.
fn whole(x: &[f32], out: &mut Vec<i16>) -> f32 {
    let m = x.iter().fold(1e-9f32, |a, b| a.max(b.abs()));
    let k = 1023.0 / m;
    out.clear();
    out.extend(x.iter().map(|v| (v * k).round() as i16));
    1.0 / k
}
#[inline]
fn dot(a: &[i16], b: &[i8]) -> i32 {
    // whole numbers, so the compiler can use the wide registers of any phone
    a.iter().zip(b).map(|(x, y)| *x as i32 * *y as i16 as i32).sum()
}

impl Mat {
    /// o = x W + b, for one position
    fn run(&self, x: &[f32], b: &[f32], o: &mut [f32], q: &mut Vec<i16>) {
        let k = whole(x, q) * self.scale;
        for (j, o) in o.iter_mut().enumerate() {
            *o = dot(q, &self.w[j * self.cols..(j + 1) * self.cols]) as f32 * k + b.get(j).copied().unwrap_or(0.0);
        }
    }
    fn row(&self, i: usize) -> impl Iterator<Item = f32> + '_ {
        self.w[i * self.cols..(i + 1) * self.cols].iter().map(|v| *v as f32 * self.scale)
    }
}

struct Norm(Vec<f32>, Vec<f32>);
impl Norm {
    fn run(&self, x: &mut [f32]) {
        let m = x.iter().sum::<f32>() / x.len() as f32;
        let v = x.iter().map(|a| (a - m) * (a - m)).sum::<f32>() / x.len() as f32;
        let k = 1.0 / (v + 1e-6).sqrt();
        for ((a, s), b) in x.iter_mut().zip(&self.0).zip(&self.1) {
            *a = (*a - m) * k * s + b;
        }
    }
}
struct Lin(Mat, Vec<f32>);
struct Attention { q: Lin, k: Lin, v: Lin, o: Lin, norm: Norm }
struct Ffn { a: Lin, b: Lin, norm: Norm }
struct Encoder { att: Attention, ffn: Ffn }
struct Decoder { w: Mat, f: Lin, norm: Norm, att: Attention, ffn: Ffn }

struct Tensors(HashMap<String, (u64, Vec<usize>, Vec<u8>)>);
impl Tensors {
    /// Marian's binary model file.
    fn read(b: &[u8]) -> Option<Tensors> {
        let u = |i: usize| -> Option<usize> { Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?) as usize) };
        let n = u(8)?;
        if u(0)? != 1 || n > 10_000 {
            return None;
        }
        let head: Vec<[usize; 4]> = (0..n).map(|i| { let p = 16 + 32 * i; Some([u(p)?, u(p + 8)?, u(p + 16)?, u(p + 24)?]) }).collect::<Option<_>>()?;
        let mut p = 16 + 32 * n;
        let mut names = vec![];
        for h in &head {
            names.push(String::from_utf8_lossy(b.get(p..p + h[0].checked_sub(1)?)?).to_string());
            p += h[0];
        }
        let mut shapes = vec![];
        for h in &head {
            shapes.push((0..h[2]).map(|i| Some(i32::from_le_bytes(b.get(p + 4 * i..p + 4 * i + 4)?.try_into().ok()?) as usize)).collect::<Option<Vec<_>>>()?);
            p += 4 * h[2];
        }
        p += 8 + u(p)?;
        let mut o = HashMap::new();
        for ((h, name), shape) in head.iter().zip(names).zip(shapes) {
            o.insert(name, (h[1] as u64, shape, b.get(p..p + h[3])?.to_vec()));
            p += h[3];
        }
        Some(Tensors(o))
    }
    fn vec(&mut self, name: &str) -> Result<Vec<f32>, String> {
        let (_, s, b) = self.0.remove(name).ok_or(format!("no {name}"))?;
        Ok(b.chunks_exact(4).take(s.iter().product()).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect())
    }
    /// Weights are stored one output after the other already; the embedding one word after the other.
    fn mat(&mut self, name: &str) -> Result<Mat, String> {
        let (_, s, b) = self.0.remove(name).ok_or(format!("no {name}"))?;
        let n: usize = s.iter().product();
        let m = b.get(n..n + 4).ok_or(format!("{name} is cut off"))?;
        let cols = if name == "Wemb" { s[1] } else { s[0] };
        Ok(Mat { w: b[..n].iter().map(|v| *v as i8).collect(), cols, scale: 1.0 / f32::from_le_bytes([m[0], m[1], m[2], m[3]]) })
    }
    fn lin(&mut self, w: &str, b: &str) -> Result<Lin, String> {
        Ok(Lin(self.mat(w)?, self.vec(b)?))
    }
    fn norm(&mut self, p: &str) -> Result<Norm, String> {
        Ok(Norm(self.vec(&format!("{p}_ln_scale"))?, self.vec(&format!("{p}_ln_bias"))?))
    }
    fn att(&mut self, p: &str) -> Result<Attention, String> {
        let mut l = |x: &str| self.lin(&format!("{p}_W{x}"), &format!("{p}_b{x}"));
        let (q, k, v, o) = (l("q")?, l("k")?, l("v")?, l("o")?);
        Ok(Attention { q, k, v, o, norm: self.norm(&format!("{p}_Wo"))? })
    }
    fn ffn(&mut self, p: &str) -> Result<Ffn, String> {
        Ok(Ffn { a: self.lin(&format!("{p}_W1"), &format!("{p}_b1"))?, b: self.lin(&format!("{p}_W2"), &format!("{p}_b2"))?, norm: self.norm(&format!("{p}_ffn"))? })
    }
}

/// Keys and values of a sentence, ready to be looked at.
struct Seen { k: Vec<f32>, v: Vec<f32>, n: usize }

impl Attention {
    fn see(&self, x: &[f32]) -> Seen {
        let n = x.len() / D;
        let (mut k, mut v, mut q) = (vec![0.0; n * D], vec![0.0; n * D], vec![]);
        for t in 0..n {
            self.k.0.run(&x[t * D..][..D], &self.k.1, &mut k[t * D..][..D], &mut q);
            self.v.0.run(&x[t * D..][..D], &self.v.1, &mut v[t * D..][..D], &mut q);
        }
        Seen { k, v, n }
    }
    /// x + attention, normed, in place
    fn run(&self, x: &mut [f32], s: &Seen) {
        let (mut qv, mut mix, mut out, mut q) = (vec![0.0; D], vec![0.0; D], vec![0.0; D], vec![]);
        let mut w = vec![0.0; s.n];
        for x in x.chunks_exact_mut(D) {
            self.q.0.run(x, &self.q.1, &mut qv, &mut q);
            mix.fill(0.0);
            for h in (0..D).step_by(HEAD) {
                let a = &qv[h..h + HEAD];
                let mut top = f32::NEG_INFINITY;
                for (t, w) in w.iter_mut().enumerate() {
                    *w = a.iter().zip(&s.k[t * D + h..][..HEAD]).map(|(a, b)| a * b).sum::<f32>() / (HEAD as f32).sqrt();
                    top = top.max(*w);
                }
                let mut sum = 0.0;
                for w in &mut w {
                    *w = (*w - top).exp();
                    sum += *w;
                }
                for (t, w) in w.iter().enumerate() {
                    let w = w / sum;
                    for (m, v) in mix[h..h + HEAD].iter_mut().zip(&s.v[t * D + h..][..HEAD]) {
                        *m += w * v;
                    }
                }
            }
            self.o.0.run(&mix, &self.o.1, &mut out, &mut q);
            for (a, b) in x.iter_mut().zip(&out) {
                *a += b;
            }
            self.norm.run(x);
        }
    }
}
impl Ffn {
    fn run(&self, x: &mut [f32]) {
        let (mut h, mut o, mut q) = (vec![0.0; self.a.1.len()], vec![0.0; D], vec![]);
        for x in x.chunks_exact_mut(D) {
            self.a.0.run(x, &self.a.1, &mut h, &mut q);
            h.iter_mut().for_each(|v| *v = v.max(0.0));
            self.b.0.run(&h, &self.b.1, &mut o, &mut q);
            for (a, b) in x.iter_mut().zip(&o) {
                *a += b;
            }
            self.norm.run(x);
        }
    }
}

pub struct Model {
    vocab: Vocab,
    emb: Mat,
    enc: Vec<Encoder>,
    dec: Vec<Decoder>,
    bias: Vec<f32>,
}

impl Model {
    pub fn load(model: &Path, vocab: &Path) -> Result<Model, String> {
        let rd = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
        let mut t = Tensors::read(&rd(model)?).ok_or("the translation model can't be read")?;
        let vocab = Vocab::read(&rd(vocab)?).ok_or("the word list can't be read")?;
        let enc = (1..=6).map(|i| { let p = format!("encoder_l{i}"); Ok(Encoder { att: t.att(&format!("{p}_self"))?, ffn: t.ffn(&format!("{p}_ffn"))? }) }).collect::<Result<_, String>>()?;
        let dec = (1..=2).map(|i| {
            let p = format!("decoder_l{i}");
            Ok(Decoder { w: t.mat(&format!("{p}_rnn_W"))?, f: t.lin(&format!("{p}_rnn_Wf"), &format!("{p}_rnn_bf"))?, norm: t.norm(&format!("{p}_rnn_ffn"))?, att: t.att(&format!("{p}_context"))?, ffn: t.ffn(&format!("{p}_ffn"))? })
        }).collect::<Result<_, String>>()?;
        Ok(Model { vocab, emb: t.mat("Wemb")?, enc, dec, bias: t.vec("decoder_ff_logit_out_b")? })
    }

    fn place(x: &mut [f32], t: usize) {
        for i in 0..D / 2 {
            let a = t as f32 / 10000f32.powf(2.0 * i as f32 / D as f32);
            x[i] += a.sin();
            x[D / 2 + i] += a.cos();
        }
    }
    fn embed(&self, id: u32, x: &mut [f32]) {
        let k = (D as f32).sqrt();
        x.iter_mut().zip(self.emb.row(id as usize)).for_each(|(x, e)| *x = e * k);
    }

    /// One sentence.
    pub fn sentence(&self, s: &str) -> String {
        let src = self.vocab.encode(s);
        let mut x = vec![0.0; src.len() * D];
        for (t, (x, id)) in x.chunks_exact_mut(D).zip(&src).enumerate() {
            self.embed(*id, x);
            Self::place(x, t);
        }
        for l in &self.enc {
            let s = l.att.see(&x);
            l.att.run(&mut x, &s);
            l.ffn.run(&mut x);
        }
        let seen: Vec<Seen> = self.dec.iter().map(|l| l.att.see(&x)).collect();
        let mut cell = vec![vec![0.0f32; D]; self.dec.len()];
        let (mut out, mut q) = (vec![], vec![]);
        let (mut y, mut a, mut f) = (vec![0.0; D], vec![0.0; D], vec![0.0; D]);
        for t in 0..src.len() * 3 + 8 {
            match out.last() {
                Some(id) => self.embed(*id, &mut y),
                None => y.fill(0.0),
            }
            Self::place(&mut y, t);
            for ((l, c), s) in self.dec.iter().zip(&mut cell).zip(&seen) {
                l.w.run(&y, &[], &mut a, &mut q);
                l.f.0.run(&y, &l.f.1, &mut f, &mut q);
                for i in 0..D {
                    let g = 1.0 / (1.0 + (-f[i]).exp());
                    c[i] = g * c[i] + (1.0 - g) * a[i];
                    y[i] += c[i].max(0.0);
                }
                l.norm.run(&mut y);
                l.att.run(&mut y, s);
                l.ffn.run(&mut y);
            }
            let k = whole(&y, &mut q) * self.emb.scale;
            let mut best = (f32::NEG_INFINITY, 0);
            for (id, b) in self.bias.iter().enumerate() {
                let v = dot(&q, &self.emb.w[id * D..(id + 1) * D]) as f32 * k + b;
                if v > best.0 && id != 1 {
                    best = (v, id as u32);
                }
            }
            if best.1 == 0 {
                break;
            }
            out.push(best.1);
            // a small model sometimes gets stuck on a word
            let n = out.len();
            if n >= 9 && out[n - 3..] == out[n - 6..n - 3] && out[n - 6..n - 3] == out[n - 9..n - 6] || n >= 4 && out[n - 4..].iter().all(|x| *x == best.1) {
                break;
            }
        }
        self.vocab.decode(&out)
    }

    /// Any text: sentence by sentence, with its lines kept.
    pub fn text(&self, s: &str) -> String {
        s.split('\n').map(|l| split(l).iter().map(|s| self.sentence(s)).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
    }
}

/// Sentences of a line. A dot inside a number, an address or an abbreviation does not end one.
pub fn split(l: &str) -> Vec<String> {
    let mut o: Vec<String> = vec![];
    let mut cur = String::new();
    let words: Vec<&str> = l.split_whitespace().collect();
    for (i, w) in words.iter().enumerate() {
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
        let bare = w.trim_end_matches(['"', ')', '\'', '”', '’']);
        let short = matches!(bare.to_lowercase().as_str(), "mr." | "mrs." | "ms." | "dr." | "st." | "vs." | "no." | "rs." | "e.g." | "i.e." | "prof.") || bare.ends_with('.') && bare.chars().count() == 2;
        let next_opens = words.get(i + 1).is_none_or(|n| n.chars().next().is_some_and(|c| c.is_uppercase() || is_dev(c) || !c.is_alphabetic()));
        if bare.ends_with(['.', '?', '!', '।']) && !short && next_opens || cur.len() > 600 && w.ends_with(',') {
            o.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        o.push(cur);
    }
    o
}
