//! Diagnosi: taglio di frequenza, origine lossy probabile, falso hi-res,
//! voto di qualità e probabilità di transcodifica.

use crate::analysis::{Features, BAND_HZ};
use crate::decode::Probe;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Alert {
    /// Nessun indizio rilevante.
    Clean,
    /// Qualche indizio, da verificare a orecchio.
    Low,
    /// Indizi forti.
    Medium,
    /// Quasi certamente un falso.
    High,
}

impl Alert {
    pub fn code(self) -> &'static str {
        match self {
            Alert::Clean => "clean",
            Alert::Low => "low",
            Alert::Medium => "medium",
            Alert::High => "high",
        }
    }
}

/// Indizio trovato, con codice stabile (per le traduzioni) e peso.
#[derive(Debug, Clone)]
pub struct Evidence {
    pub code: &'static str,
    pub prob: f32,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub cutoff_hz: f32,
    pub nyquist_hz: f32,
    /// Calo in dB nei ~1000 Hz attorno al taglio: alto = taglio netto (filtro di un codec).
    pub cutoff_drop_db: f32,
    pub brickwall: bool,
    /// Frazione massima di "buchi" temporali nelle bande alte (tipico di MP3/OGG).
    pub hf_holes: f32,
    /// Origine stimata, codice stabile: "lossless", "mp3_128", "mp3_320"...
    pub source_code: &'static str,
    /// Frequenza di campionamento reale stimata, se il file è stato sovracampionato.
    pub true_rate_hz: Option<u32>,
    pub effective_bits: Option<u32>,
    pub padded_bits: bool,
    /// Probabilità (0..1) che il file sia stato ricavato da una sorgente di qualità inferiore.
    pub fake_prob: f32,
    pub alert: Alert,
    pub evidence: Vec<Evidence>,
    /// Voto 0..100 e lettera.
    pub score: u8,
    pub grade: &'static str,
    /// Codice della descrizione "come suona".
    pub sound_code: &'static str,
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub clip_ratio: f32,
}

fn smooth(v: &[f32], k: usize) -> Vec<f32> {
    // media mobile in potenza, restituita in dB
    let lin: Vec<f64> = v.iter().map(|&d| 10f64.powf(d as f64 / 10.0)).collect();
    let mut pre = vec![0f64; lin.len() + 1];
    for i in 0..lin.len() {
        pre[i + 1] = pre[i] + lin[i];
    }
    (0..lin.len())
        .map(|i| {
            let a = i.saturating_sub(k / 2);
            let b = (i + k / 2 + 1).min(lin.len());
            (10.0 * ((pre[b] - pre[a]) / (b - a) as f64 + 1e-20).log10()) as f32
        })
        .collect()
}

fn median(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return f32::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Origine lossy stimata dalla frequenza di taglio (sorgenti 44,1/48 kHz).
fn source_from_cutoff(fc: f32) -> &'static str {
    match fc {
        f if f < 11_500.0 => "lossy_le96",
        f if f < 15_500.0 => "lossy_112",
        f if f < 17_200.0 => "mp3_128",
        f if f < 18_500.0 => "lossy_160_192",
        f if f < 19_300.0 => "mp3_192_256",
        f if f < 19_950.0 => "mp3_256",
        _ => "mp3_320",
    }
}

/// Voto massimo raggiungibile per una data origine.
fn source_score(code: &str) -> u8 {
    match code {
        "hires" => 100,
        "lossless" => 92,
        "mp3_320" => 78,
        "mp3_256" => 72,
        "mp3_192_256" => 66,
        "lossy_160_192" => 58,
        "mp3_128" => 46,
        "lossy_112" => 38,
        _ => 28,
    }
}

pub fn diagnose(p: &Probe, f: &Features) -> Report {
    let nyq = p.sample_rate as f32 / 2.0;
    let bin = f.bin_hz;
    let s = smooth(&f.avg_db, ((150.0 / bin) as usize).max(3));
    let idx = |hz: f32| ((hz / bin) as usize).min(s.len() - 1);
    let at = |hz: f32| s[idx(hz)];

    // --- frequenza di taglio ---
    let reference = median(s[idx(2000.0)..idx(8000.0)].to_vec());
    let threshold = reference - 40.0;
    // hi-res reale: deve esserci contenuto ben oltre i 26 kHz
    let hires_content = p.sample_rate > 50_000
        && median(s[idx(26_000.0)..idx((nyq * 0.95).min(40_000.0))].to_vec()) > reference - 55.0;
    let scan_top_hz = if p.sample_rate > 50_000 && !hires_content { 22_050.0 } else { nyq * 0.995 };
    let top = idx(nyq * 0.995);
    let mut ci = idx(scan_top_hz);
    while ci > idx(1000.0) && s[ci] < threshold {
        ci -= 1;
    }
    let mut cutoff = if hires_content { nyq } else { ci as f32 * bin };
    // ricerca del "precipizio": il punto con il calo più ripido in 500 Hz.
    // Un codec lossy taglia di netto; la musica vera scende in modo graduale.
    let mut drop = 0.0f32;
    let mut brickwall = false;
    if !hires_content {
        let k = ((250.0 / bin) as usize).max(1);
        let lo = idx(11_000.0);
        let hi = idx(scan_top_hz.min(22_050.0) * 0.985).saturating_sub(k);
        let (mut best_d, mut best_i) = (0f32, 0usize);
        for i in lo.max(k)..hi {
            let d = s[i - k] - s[i + k];
            if d > best_d {
                best_d = d;
                best_i = i;
            }
        }
        if best_i > 0 {
            let after = median(s[best_i + k..=idx(scan_top_hz.min(22_050.0) * 0.985).max(best_i + k)].to_vec());
            let before = s[best_i.saturating_sub(4 * k)];
            if best_d >= 20.0 && after < before - 25.0 {
                brickwall = true;
                drop = best_d;
                cutoff = best_i as f32 * bin;
            }
        }
    }

    // --- buchi temporali nelle bande alte ---
    let nb = f.frame_bands.first().map(|v| v.len()).unwrap_or(0);
    let floor = s[idx(1000.0)..=top].iter().cloned().fold(f32::INFINITY, f32::min);
    let mut hf_holes = 0f32;
    if f.frame_bands.len() >= 20 {
        let lo = (12_000.0 / BAND_HZ) as usize;
        let hi = ((cutoff.min(22_000.0)) / BAND_HZ) as usize;
        for b in lo..hi.min(nb) {
            // relativo a una banda di riferimento (8–11 kHz) nello stesso frame:
            // nei break la musica toglie gli alti insieme ai medio-alti,
            // un codec lossy invece "buca" solo le bande più alte.
            let col: Vec<f32> = f
                .frame_bands
                .iter()
                .map(|r| {
                    let (a, z) = ((8_000.0 / BAND_HZ) as usize, (11_000.0 / BAND_HZ) as usize);
                    let refp: f32 = r[a..z].iter().map(|d| 10f32.powf(d / 10.0)).sum::<f32>() / (z - a) as f32;
                    r[b] - 10.0 * (refp + 1e-20).log10()
                })
                .collect();
            let abs_med = median(f.frame_bands.iter().map(|r| r[b]).collect());
            if abs_med < floor + 12.0 {
                continue;
            }
            let m = median(col.clone());
            let holes = col.iter().filter(|&&v| v < m - 15.0).count() as f32 / col.len() as f32;
            hf_holes = hf_holes.max(holes);
        }
    }

    let mut ev: Vec<Evidence> = Vec::new();
    let lossless = p.is_lossless_codec();
    let audible_nyq = nyq.min(22_050.0);

    // --- origine stimata ---
    let mut source = if hires_content { "hires" } else { "lossless" };
    let mut true_rate = None;

    if brickwall && cutoff < audible_nyq * 0.955 {
        source = source_from_cutoff(cutoff);
    }
    if lossless && brickwall && cutoff < audible_nyq * 0.955 {
        let pr = match cutoff {
            c if c < 17_000.0 => 0.97,
            c if c < 19_600.0 => 0.93,
            c if c < 20_600.0 => 0.82,
            _ => 0.6,
        };
        ev.push(Evidence { code: "lowpass_cutoff", prob: pr, detail: format!("{:.1} kHz, -{:.0} dB", cutoff / 1000.0, drop) });
    }
    if lossless && hf_holes >= 0.03 {
        let pr = (0.45 + (hf_holes - 0.03) * 6.0).min(0.9);
        ev.push(Evidence { code: "hf_holes", prob: pr, detail: format!("{:.0}%", hf_holes * 100.0) });
        if source == "lossless" {
            source = "mp3_320";
        }
    }
    if lossless && p.sample_rate > 50_000 && !hires_content {
        let r = if p.sample_rate % 48_000 == 0 && at(23_200.0) > threshold { 48_000 } else { 44_100 };
        true_rate = Some(r);
        ev.push(Evidence { code: "upsampled", prob: 0.9, detail: format!("{} → {} Hz", r, p.sample_rate) });
    }
    let padded = matches!((p.bits, f.effective_bits), (Some(d), Some(e)) if d > 16 && e <= 16);
    if padded {
        ev.push(Evidence { code: "padded_bits", prob: 0.95, detail: format!("{} → {} bit", f.effective_bits.unwrap(), p.bits.unwrap()) });
    }
    // file lossy dichiarato ad alto bitrate ma con banda da bitrate basso
    if !lossless {
        if let Some(br) = p.bitrate_kbps {
            let est = source_score(source);
            if br >= 256 && est <= 58 {
                ev.push(Evidence { code: "lossy_upconverted", prob: 0.9, detail: format!("{} kbps", br) });
            }
        }
        if source == "lossless" || source == "hires" {
            source = "lossy_native";
        }
    }

    // probabilità combinata (OR rumoroso)
    let fake_prob = 1.0 - ev.iter().fold(1.0, |acc, e| acc * (1.0 - e.prob));
    let alert = match fake_prob {
        x if x >= 0.8 => Alert::High,
        x if x >= 0.5 => Alert::Medium,
        x if x >= 0.25 => Alert::Low,
        _ => Alert::Clean,
    };

    // --- voto ---
    let mut score = match source {
        "lossy_native" => {
            let br = p.bitrate_kbps.unwrap_or(128);
            match br {
                b if b >= 300 => 78,
                b if b >= 240 => 72,
                b if b >= 180 => 64,
                b if b >= 120 => 50,
                _ => 34,
            }
        }
        s => source_score(s),
    } as f32;
    if source == "lossless" && p.sample_rate > 50_000 {
        score = 92.0; // dichiarato hi-res ma senza contenuto oltre i 22 kHz
    }
    if source == "lossless" && cutoff < audible_nyq * 0.97 && !brickwall {
        score -= 3.0; // registrazione naturalmente scura: non è un falso
    }
    if f.clip_ratio > 1e-5 {
        score -= (5.0 + (f.clip_ratio * 1e4).min(10.0)).min(15.0);
    }
    let score = score.clamp(0.0, 100.0).round() as u8;
    let grade = match score {
        95..=100 => "A+",
        85..=94 => "A",
        72..=84 => "B",
        58..=71 => "C",
        42..=57 => "D",
        _ => "F",
    };
    let sound_code = match score {
        90..=100 => "sound_open",
        76..=89 => "sound_near_transparent",
        64..=75 => "sound_soft_highs",
        44..=63 => "sound_dull",
        _ => "sound_poor",
    };

    Report {
        cutoff_hz: cutoff,
        nyquist_hz: nyq,
        cutoff_drop_db: drop,
        brickwall,
        hf_holes,
        source_code: source,
        true_rate_hz: true_rate,
        effective_bits: f.effective_bits,
        padded_bits: padded,
        fake_prob,
        alert,
        evidence: ev,
        score,
        grade,
        sound_code,
        peak_dbfs: f.peak_dbfs,
        rms_dbfs: f.rms_dbfs,
        clip_ratio: f.clip_ratio,
    }
}
