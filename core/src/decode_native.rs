//! Decodifica nativa con `symphonia` (Rust puro): WAV, AIFF, FLAC, ALAC,
//! MP3, AAC/M4A, OGG Vorbis, MKV/WebM. Nessun programma esterno.

use crate::decode::{Backend, Probe};
use std::fs::File;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CodecParameters, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

fn open(path: &str) -> Result<Box<dyn FormatReader>, String> {
    let file = File::open(path).map_err(|e| format!("file non leggibile: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("formato non supportato: {e}"))?;
    Ok(probed.format)
}

fn audio_track(format: &dyn FormatReader) -> Result<(u32, CodecParameters), String> {
    format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .map(|t| (t.id, t.codec_params.clone()))
        .ok_or_else(|| "nessuna traccia audio trovata".to_string())
}

pub fn probe(path: &str) -> Result<Probe, String> {
    let format = open(path)?;
    let (_, params) = audio_track(format.as_ref())?;
    let codec = symphonia::default::get_codecs()
        .get_codec(params.codec)
        .map(|d| d.short_name.to_string())
        .unwrap_or_else(|| "?".into());
    let sample_rate = params.sample_rate.unwrap_or(0);
    let channels = params.channels.map(|c| c.count() as u32).unwrap_or(0);
    let duration_s = match (params.n_frames, sample_rate) {
        (Some(n), sr) if sr > 0 => n as f64 / sr as f64,
        _ => 0.0,
    };
    let container = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("?")
        .to_lowercase();
    let is_float = codec.starts_with("pcm_f");
    let mut p = Probe {
        backend: Backend::Native,
        path: path.to_string(),
        container,
        codec,
        sample_rate,
        channels,
        bits: None,
        is_float,
        duration_s,
        bitrate_kbps: None,
    };
    if p.is_lossless_codec() && !is_float {
        p.bits = params.bits_per_sample.or(params.bits_per_coded_sample);
    }
    fill_bitrate(&mut p);
    if p.sample_rate == 0 || p.channels == 0 {
        return Err("nessuna traccia audio trovata".into());
    }
    Ok(p)
}

/// Bitrate medio dal peso del file. Per i lossy si arrotonda al valore
/// standard inferiore, perché copertina e tag gonfiano il peso.
pub fn fill_bitrate(p: &mut Probe) {
    const STD: [u32; 14] = [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    if p.duration_s > 0.5 {
        if let Ok(m) = std::fs::metadata(&p.path) {
            let est = (m.len() as f64 * 8.0 / p.duration_s / 1000.0) as u32;
            p.bitrate_kbps = Some(if p.is_lossless_codec() {
                est
            } else {
                STD.iter().rev().find(|&&b| b <= est + est / 50).copied().unwrap_or(est)
            });
        }
    }
}

pub fn stream_pcm(p: &Probe, mut sink: impl FnMut(&[i32])) -> Result<(), String> {
    let mut format = open(&p.path)?;
    let (track_id, params) = audio_track(format.as_ref())?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&params, &DecoderOptions::default())
        .map_err(|e| format!("codec non supportato: {e}"))?;
    let mut buf: Option<SampleBuffer<i32>> = None;
    loop {
        let packet = match format.next_packet() {
            Ok(pk) => pk,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("errore di lettura: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(audio) => {
                let spec = *audio.spec();
                let cap = audio.capacity() as u64;
                if buf.as_ref().map_or(true, |b| b.capacity() < audio.capacity()) {
                    buf = Some(SampleBuffer::<i32>::new(cap, spec));
                }
                let b = buf.as_mut().unwrap();
                b.copy_interleaved_ref(audio);
                sink(b.samples());
            }
            // pacchetto corrotto: si salta, come fanno i lettori
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("errore di decodifica: {e}")),
        }
    }
    Ok(())
}
