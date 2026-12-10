//! Estrazione delle caratteristiche: STFT, spettro medio, bande per frame,
//! profondità di bit effettiva, picchi e clipping.

use crate::decode::{self, Probe};
use crate::fft::Fft;

/// Larghezza delle bande usate per l'analisi temporale dell'alta frequenza.
pub const BAND_HZ: f32 = 250.0;
/// Righe dello spettrogramma salvato (asse frequenza, lineare 0..Nyquist).
pub const SPEC_ROWS: usize = 512;
/// Intervallo di dB mappato su 0..255 nello spettrogramma.
pub const SPEC_DB_MIN: f32 = -130.0;

pub struct Spectrogram {
    pub cols: usize,
    pub rows: usize,
    /// Colonna per colonna: `db[col * rows + row]`, riga 0 = 0 Hz.
    pub db: Vec<u8>,
    pub seconds_per_col: f32,
}

pub struct Features {
    pub bin_hz: f32,
    /// Spettro medio (dBFS) sui frame attivi, risoluzione piena.
    pub avg_db: Vec<f32>,
    /// Per ogni frame attivo, energia (dB) di ogni banda da BAND_HZ.
    pub frame_bands: Vec<Vec<f32>>,
    /// Bit effettivamente usati dai campioni (None se sorgente float o silenzio).
    pub effective_bits: Option<u32>,
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
    /// Frazione di campioni al fondo scala (clipping).
    pub clip_ratio: f32,
    pub active_frames: usize,
    pub total_frames: usize,
    /// Campioni per canale effettivamente decodificati.
    pub samples_per_channel: u64,
}

fn fft_size(sr: u32) -> usize {
    match sr {
        0..=50_000 => 4096,
        50_001..=100_000 => 8192,
        _ => 16384,
    }
}

pub fn extract(p: &Probe) -> Result<(Features, Spectrogram), String> {
    let n = fft_size(p.sample_rate);
    let hop = n / 2;
    let half = n / 2;
    let fft = Fft::new(n);
    let window: Vec<f32> = (0..n)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos())
        .collect();
    let wsum: f32 = window.iter().sum();
    let scale = (2.0 / wsum).powi(2);
    let bin_hz = p.sample_rate as f32 / n as f32;
    let n_bands = ((p.sample_rate as f32 / 2.0) / BAND_HZ).floor() as usize;
    let ch = p.channels as usize;

    let mut mono: Vec<f32> = Vec::with_capacity(n * 4);
    let mut pos = 0usize;
    let mut re = vec![0f32; n];
    let mut im = vec![0f32; n];
    let mut power = vec![0f32; half];
    let mut sum_power = vec![0f64; half];
    let mut frame_bands: Vec<Vec<f32>> = Vec::new();
    let mut spec: Vec<u8> = Vec::new();
    let mut active = 0usize;
    let mut total = 0usize;
    let mut or_bits: u32 = 0;
    let mut peak: f32 = 0.0;
    let mut sumsq: f64 = 0.0;
    let mut count: u64 = 0;
    let mut clipped: u64 = 0;

    let process = |frame: &[f32],
                       power: &mut [f32],
                       re: &mut [f32],
                       im: &mut [f32],
                       sum_power: &mut [f64],
                       frame_bands: &mut Vec<Vec<f32>>,
                       spec: &mut Vec<u8>,
                       active: &mut usize,
                       total: &mut usize| {
        let mut e = 0f32;
        for i in 0..n {
            e += frame[i] * frame[i];
            re[i] = frame[i] * window[i];
            im[i] = 0.0;
        }
        let rms_db = 10.0 * ((e / n as f32) + 1e-20).log10();
        fft.run(re, im);
        for k in 0..half {
            power[k] = (re[k] * re[k] + im[k] * im[k]) * scale;
        }
        // spettrogramma: massimo per riga
        for r in 0..SPEC_ROWS {
            let a = r * half / SPEC_ROWS;
            let b = ((r + 1) * half / SPEC_ROWS).max(a + 1);
            let m = power[a..b].iter().cloned().fold(0f32, f32::max);
            let db = 10.0 * (m + 1e-20).log10();
            let v = ((db - SPEC_DB_MIN) / -SPEC_DB_MIN * 255.0).clamp(0.0, 255.0);
            spec.push(v as u8);
        }
        *total += 1;
        if rms_db > -55.0 {
            *active += 1;
            for k in 0..half {
                sum_power[k] += power[k] as f64;
            }
            let mut bands = vec![0f32; n_bands];
            for k in 0..half {
                let b = ((k as f32 * bin_hz) / BAND_HZ) as usize;
                if b < n_bands {
                    bands[b] += power[k];
                }
            }
            frame_bands.push(bands.into_iter().map(|v| 10.0 * (v + 1e-20).log10()).collect());
        }
    };

    decode::stream_pcm(p, |chunk| {
        for f in chunk.chunks_exact(ch) {
            let mut s = 0f32;
            for &v in f {
                or_bits |= v as u32;
                let x = v as f32 / 2147483648.0;
                let a = x.abs();
                if a > peak {
                    peak = a;
                }
                if a >= 0.9999 {
                    clipped += 1;
                }
                sumsq += (x * x) as f64;
                count += 1;
                s += x;
            }
            mono.push(s / ch as f32);
        }
        while mono.len() - pos >= n {
            let frame = mono[pos..pos + n].to_vec();
            process(&frame, &mut power, &mut re, &mut im, &mut sum_power, &mut frame_bands, &mut spec, &mut active, &mut total);
            pos += hop;
        }
        if pos > n * 64 {
            mono.drain(..pos);
            pos = 0;
        }
    })?;

    if total == 0 {
        return Err("traccia troppo corta".into());
    }
    let denom = active.max(1) as f64;
    let avg_db = sum_power.iter().map(|&v| (10.0 * (v / denom + 1e-20).log10()) as f32).collect();
    let effective_bits = if p.is_float || or_bits == 0 { None } else { Some(32 - or_bits.trailing_zeros()) };
    let feats = Features {
        bin_hz,
        avg_db,
        frame_bands,
        effective_bits,
        peak_dbfs: 20.0 * (peak + 1e-12).log10(),
        rms_dbfs: 10.0 * ((sumsq / count.max(1) as f64) + 1e-20).log10() as f32,
        clip_ratio: clipped as f32 / count.max(1) as f32,
        active_frames: active,
        total_frames: total,
        samples_per_channel: count / ch.max(1) as u64,
    };
    let sg = Spectrogram { cols: total, rows: SPEC_ROWS, db: spec, seconds_per_col: hop as f32 / p.sample_rate as f32 };
    Ok((feats, sg))
}
