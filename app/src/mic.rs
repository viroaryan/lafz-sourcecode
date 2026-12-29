//! The microphone, open only while the user is talking.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use crate::worker::Msg;

pub struct Mic {
    _stream: Option<cpal::Stream>,
    pub rate: u32,
}

pub fn list() -> Vec<String> {
    let host = cpal::default_host();
    host.input_devices().map(|d| d.map(|d| d.to_string()).collect()).unwrap_or_default()
}

impl Mic {
    /// `id` marks the chunks of this recording; `level` gets the loudness now, 0 to 1, as f32 bits.
    pub fn open(name: &str, id: u64, tx: Sender<Msg>, level: Arc<AtomicU32>) -> Result<Mic, String> {
        #[cfg(feature = "test-mic")]
        if let Ok(wav) = std::env::var("LAFZ_TEST_WAV") {
            return Ok(from_file(&wav, id, tx, level));
        }
        let host = cpal::default_host();
        let named = (!name.is_empty()).then(|| host.input_devices().ok()?.find(|d| d.to_string() == name)).flatten();
        let dev = named.or_else(|| host.default_input_device()).ok_or("No microphone found. Plug one in, or turn it on in Windows sound settings.")?;
        let no = |e: cpal::Error| format!("The microphone could not be opened. Check that Windows privacy settings let desktop apps use it. ({e})");
        let conf = dev.default_input_config().map_err(no)?;
        let (rate, ch) = (conf.sample_rate(), conf.channels() as usize);
        let fmt = conf.sample_format();
        let stream = match fmt {
            SampleFormat::F32 => build::<f32>(&dev, conf.into(), ch, id, tx, level),
            SampleFormat::I16 => build::<i16>(&dev, conf.into(), ch, id, tx, level),
            SampleFormat::I32 => build::<i32>(&dev, conf.into(), ch, id, tx, level),
            SampleFormat::U8 => build::<u8>(&dev, conf.into(), ch, id, tx, level),
            f => return Err(format!("This microphone uses a sound format Lafz can't read ({f}). Choose another one in Settings.")),
        }
        .map_err(no)?;
        stream.play().map_err(no)?;
        Ok(Mic { _stream: Some(stream), rate })
    }
}

fn build<T: SizedSample>(dev: &cpal::Device, conf: cpal::StreamConfig, ch: usize, id: u64, tx: Sender<Msg>, level: Arc<AtomicU32>) -> Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let bad = tx.clone();
    dev.build_input_stream(
        conf,
        move |data: &[T], _: &_| {
            let mono: Vec<f32> = data.chunks(ch).map(|f| f.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / ch as f32).collect();
            let rms = (mono.iter().map(|x| x * x).sum::<f32>() / mono.len().max(1) as f32).sqrt();
            // -55 dB is silence, -15 dB is a loud voice
            let db = 20.0 * rms.max(1e-6).log10();
            level.store((((db + 55.0) / 40.0).clamp(0.0, 1.0)).to_bits(), Ordering::Relaxed);
            let _ = tx.send(Msg::Audio(id, mono));
        },
        move |e| {
            if !matches!(e.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied | cpal::ErrorKind::DeviceChanged) {
                let _ = bad.send(Msg::MicLost(id));
            }
        },
        None,
    )
}

/// For testing the whole app: a WAV file spoken into it at the speed of speech, then silence.
#[cfg(feature = "test-mic")]
fn from_file(path: &str, id: u64, tx: Sender<Msg>, level: Arc<AtomicU32>) -> Mic {
    let mut r = hound::WavReader::open(path).expect("LAFZ_TEST_WAV");
    let rate = r.spec().sample_rate;
    let x: Vec<f32> = r.samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect();
    std::thread::spawn(move || {
        let n = rate as usize / 100;
        let t = std::time::Instant::now();
        for i in 0..6000 {
            let mut c: Vec<f32> = x.iter().skip(i * n).take(n).copied().collect();
            c.resize(n, 0.0);
            let rms = (c.iter().map(|x| x * x).sum::<f32>() / n as f32).sqrt();
            level.store(((20.0 * rms.max(1e-6).log10() + 55.0) / 40.0).clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
            if tx.send(Msg::Audio(id, c)).is_err() {
                return;
            }
            let due = std::time::Duration::from_millis(10 * (i as u64 + 1));
            std::thread::sleep(due.saturating_sub(t.elapsed()));
        }
    });
    Mic { _stream: None, rate }
}
