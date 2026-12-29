//! Microphone audio at any rate to the 16 kHz the models hear, chunk by chunk.

const TAPS: usize = 32; // zero crossings of the filter, both sides together

pub struct Resampler {
    step: f64,
    cutoff: f64,
    half: usize,
    pos: f64,
    buf: Vec<f32>,
}

impl Resampler {
    pub fn new(from: u32) -> Resampler {
        let step = from as f64 / 16_000.0;
        let cutoff = 0.95 / step.max(1.0);
        let half = ((TAPS / 2) as f64 / cutoff).ceil() as usize;
        Resampler { step, cutoff, half, pos: half as f64, buf: vec![0.0; half] }
    }

    pub fn push(&mut self, x: &[f32]) -> Vec<f32> {
        if self.step == 1.0 {
            return x.to_vec();
        }
        self.buf.extend_from_slice(x);
        let mut out = Vec::with_capacity((x.len() as f64 / self.step) as usize + 1);
        while (self.pos as usize) + self.half + 1 < self.buf.len() {
            let c = self.pos as usize;
            let mut s = 0.0;
            for i in c + 1 - self.half..=c + self.half {
                let t = i as f64 - self.pos;
                let w = 0.5 + 0.5 * (std::f64::consts::PI * t / self.half as f64).cos();
                let a = std::f64::consts::PI * t * self.cutoff;
                let sinc = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
                s += self.buf[i] as f64 * sinc * w;
            }
            out.push((s * self.cutoff) as f32);
            self.pos += self.step;
        }
        let drop = (self.pos as usize).saturating_sub(self.half + 1);
        self.buf.drain(..drop.min(self.buf.len()));
        self.pos -= drop as f64;
        out
    }

    /// The last samples, still inside the filter.
    pub fn finish(&mut self) -> Vec<f32> {
        if self.step == 1.0 { vec![] } else { self.push(&vec![0.0; self.half + 2]) }
    }
}

/// Brings a quiet voice (a far or weak microphone) up to the loudness that the speech detector expects. Works half a
/// second behind, so that the first word is raised too.
#[derive(Clone, Default)]
pub struct Lift {
    held: Vec<f32>,
    level: f32,
    gain: f32,
}

const BLOCK: usize = 1600;
const AHEAD: usize = 5;
/// The loudest tenth of a second of an ordinary voice.
const VOICE: f32 = 0.1;
const MOST: f32 = 64.0;

impl Lift {
    pub fn push(&mut self, x: &[f32]) -> Vec<f32> {
        let mut out = vec![];
        for c in x.chunks(BLOCK) {
            let from = self.held.len() / BLOCK;
            self.held.extend_from_slice(c);
            for k in from..self.held.len() / BLOCK {
                self.hear(k);
            }
            while self.held.len() >= (AHEAD + 1) * BLOCK {
                self.raise(BLOCK, &mut out);
            }
        }
        out
    }
    pub fn finish(&mut self) -> Vec<f32> {
        let mut out = vec![];
        while !self.held.is_empty() {
            self.raise(self.held.len().min(BLOCK), &mut out);
        }
        out
    }
    /// How much the voice is raised by now.
    pub fn gain(&self) -> f32 {
        (VOICE / self.level.max(1e-6)).clamp(1.0, MOST)
    }
    fn hear(&mut self, k: usize) {
        let b = &self.held[k * BLOCK..(k + 1) * BLOCK];
        let rms = (b.iter().map(|x| x * x).sum::<f32>() / BLOCK as f32).sqrt();
        // a knock on the table is forgotten as the talking goes on; a pause forgets nothing
        if rms > self.level * 0.1 {
            self.level *= 0.98;
        }
        self.level = self.level.max(rms);
    }
    fn raise(&mut self, n: usize, out: &mut Vec<f32>) {
        let to = self.gain();
        let from = if self.gain == 0.0 { to } else { self.gain };
        out.extend(self.held.drain(..n).enumerate().map(|(i, x)| (x * (from + (to - from) * i as f32 / n as f32)).clamp(-1.0, 1.0)));
        self.gain = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(rate: u32, hz: f64, n: usize) -> Vec<f32> {
        (0..n).map(|i| (std::f64::consts::TAU * hz * i as f64 / rate as f64).sin() as f32).collect()
    }
    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }
    #[test]
    fn keeps_speech_and_drops_aliases() {
        for rate in [48_000, 44_100, 8_000] {
            let mut r = Resampler::new(rate);
            let mut out = vec![];
            for c in tone(rate, 1000.0, rate as usize).chunks(480) {
                out.extend(r.push(c));
            }
            out.extend(r.finish());
            assert!((out.len() as i64 - 16_000).abs() < 40, "{rate}: {}", out.len());
            let want = tone(16_000, 1000.0, out.len());
            let err: Vec<f32> = out.iter().zip(&want).map(|(a, b)| a - b).collect();
            assert!(rms(&err[200..15_000]) < 0.02, "{rate}: {}", rms(&err[200..15_000]));
        }
        let mut r = Resampler::new(48_000);
        assert!(rms(&r.push(&tone(48_000, 12_000.0, 48_000))[200..]) < 0.01);
    }

    #[test]
    fn lifts_quiet_voices_only() {
        let voice = |a: f32| (0..48_000).map(|i| a * (i as f32 * 0.09).sin()).collect::<Vec<f32>>();
        let run = |x: &[f32]| {
            let mut l = Lift::default();
            let mut y: Vec<f32> = x.chunks(777).flat_map(|c| l.push(c)).collect();
            y.extend(l.finish());
            y
        };
        let peak = |x: &[f32]| x.iter().fold(0f32, |a, b| a.max(b.abs()));
        let loud = voice(0.3);
        assert_eq!(run(&loud), loud);
        let y = run(&voice(0.004));
        assert_eq!(y.len(), 48_000);
        assert!((0.12..0.2).contains(&peak(&y[..1600])) && (0.12..0.2).contains(&peak(&y[40_000..])), "{}", peak(&y));
        assert!(peak(&run(&voice(0.00001))) < 0.001);
    }
}
