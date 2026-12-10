//! Specktor core: analisi spettrale e rilevamento di tracce convertite
//! (MP3 → WAV/FLAC, falso hi-res, falso 24 bit).

pub mod analysis;
pub mod decode;
#[cfg(feature = "ffmpeg")]
pub mod decode_ffmpeg;
#[cfg(feature = "native")]
pub mod decode_native;
pub mod detect;
pub mod fft;
pub mod i18n;
pub mod png;

pub use analysis::{Features, Spectrogram};
pub use decode::Probe;
pub use detect::{Alert, Report};

pub struct Analysis {
    pub probe: Probe,
    pub features: Features,
    pub spectrogram: Spectrogram,
    pub report: Report,
}

/// Analisi completa di un file.
pub fn analyze(path: &str) -> Result<Analysis, String> {
    let mut probe = decode::probe(path)?;
    let (features, spectrogram) = analysis::extract(&probe)?;
    // durata e bitrate reali, se l'intestazione non li riportava
    if features.samples_per_channel > 0 {
        let real = features.samples_per_channel as f64 / probe.sample_rate as f64;
        if probe.duration_s <= 0.0 || (probe.duration_s - real).abs() > 1.0 {
            probe.duration_s = real;
            #[cfg(feature = "native")]
            if probe.backend == decode::Backend::Native {
                decode_native::fill_bitrate(&mut probe);
            }
        }
    }
    let report = detect::diagnose(&probe, &features);
    Ok(Analysis { probe, features, spectrogram, report })
}

/// Stringa JSON con escape corretto.
fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Rapporto in JSON (codici stabili, da tradurre nell'interfaccia).
pub fn report_json(a: &Analysis) -> String {
    let (p, r) = (&a.probe, &a.report);
    let opt = |v: Option<u32>| v.map(|x| x.to_string()).unwrap_or_else(|| "null".into());
    let ev: Vec<String> = r
        .evidence
        .iter()
        .map(|e| format!("{{\"code\":\"{}\",\"prob\":{:.2},\"detail\":{}}}", e.code, e.prob, js(&e.detail)))
        .collect();
    format!(
        concat!(
            "{{\"file\":{},\"codec\":{},\"container\":{},\"sample_rate\":{},\"channels\":{},",
            "\"bits\":{},\"effective_bits\":{},\"bitrate_kbps\":{},\"duration_s\":{:.2},",
            "\"cutoff_hz\":{:.0},\"cutoff_drop_db\":{:.1},\"brickwall\":{},\"hf_holes\":{:.3},",
            "\"source\":\"{}\",\"true_rate_hz\":{},\"fake_prob\":{:.3},\"alert\":\"{}\",",
            "\"score\":{},\"grade\":\"{}\",\"sound\":\"{}\",\"peak_dbfs\":{:.2},\"rms_dbfs\":{:.2},",
            "\"clip_ratio\":{:.6},\"evidence\":[{}]}}"
        ),
        js(&p.path), js(&p.codec), js(&p.container), p.sample_rate, p.channels,
        opt(p.bits), opt(r.effective_bits), opt(p.bitrate_kbps), p.duration_s,
        r.cutoff_hz, r.cutoff_drop_db, r.brickwall, r.hf_holes,
        r.source_code, opt(r.true_rate_hz), r.fake_prob, r.alert.code(),
        r.score, r.grade, r.sound_code, r.peak_dbfs, r.rms_dbfs, r.clip_ratio, ev.join(",")
    )
}
