//! Transcribes 16 kHz mono wav files the way the app does: probe <models dir> <auto|english|hinglish|hindi> files...
use lafz_core::{asr::Engine, format::*};
use std::time::Instant;

fn wav(p: &str) -> Vec<f32> {
    let mut r = hound::WavReader::open(p).expect(p);
    let s = r.spec();
    assert_eq!((s.sample_rate, s.channels), (16000, 1), "{p}");
    match s.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().map(|x| x.unwrap()).collect(),
        _ => r.samples::<i16>().map(|x| x.unwrap() as f32 / 32768.0).collect(),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let script = match a[1].as_str() { "english" => Script::English, "hinglish" => Script::Hinglish, "hindi" => Script::Hindi, _ => Script::Auto };
    let t = Instant::now();
    let e = Engine::load(a[0].as_ref(), 4).unwrap();
    lafz_core::translit::warm();
    eprintln!("loaded in {:?}", t.elapsed());
    for f in &a[2..] {
        let x = wav(f);
        let mut d = e.start(script, &[]).unwrap();
        // as from a microphone, except that the time between chunks is not waited for
        let t = Instant::now();
        for c in x.chunks(1600) {
            d.push(c);
        }
        let live = t.elapsed();
        let t = Instant::now();
        let h = d.finish();
        let w = format(&h.text, &Options { script, ..Default::default() });
        println!("== {}\t{}\t{:.1}s\tlive {}ms\tend {}ms\n raw {}\n out {}", f.rsplit('/').next().unwrap(), h.lang, h.seconds, live.as_millis(), t.elapsed().as_millis(), h.text, w.text.replace('\n', "\\n"));
    }
}
