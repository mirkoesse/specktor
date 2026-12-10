//! Decodifica tramite ffprobe/ffmpeg installati nel sistema.

use crate::decode::{Backend, Probe};
use std::io::Read;
use std::process::{Command, Stdio};

fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "N/A")
}

pub fn probe(path: &str) -> Result<Probe, String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "a:0", "-show_entries",
               "stream=codec_name,sample_rate,channels,bits_per_raw_sample,bits_per_sample,sample_fmt,bit_rate:format=format_name,duration,bit_rate",
               "-of", "default=noprint_wrappers=1", path])
        .output()
        .map_err(|e| format!("ffprobe non disponibile: {e}"))?;
    if !out.status.success() {
        return Err(format!("file non leggibile: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let t = String::from_utf8_lossy(&out.stdout).to_string();
    let codec = field(&t, "codec_name").unwrap_or("?").to_string();
    let sample_fmt = field(&t, "sample_fmt").unwrap_or("");
    let is_float = sample_fmt.starts_with("flt") || sample_fmt.starts_with("dbl") || codec.starts_with("pcm_f");
    let mut p = Probe {
        backend: Backend::Ffmpeg,
        path: path.to_string(),
        container: field(&t, "format_name").unwrap_or("?").to_string(),
        sample_rate: field(&t, "sample_rate").and_then(|v| v.parse().ok()).unwrap_or(0),
        channels: field(&t, "channels").and_then(|v| v.parse().ok()).unwrap_or(0),
        duration_s: field(&t, "duration").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        bitrate_kbps: t.lines().filter_map(|l| l.strip_prefix("bit_rate=")).filter_map(|v| v.trim().parse::<u64>().ok()).next().map(|b| (b / 1000) as u32),
        is_float,
        codec,
        bits: None,
    };
    if p.is_lossless_codec() && !is_float {
        let raw = field(&t, "bits_per_raw_sample").and_then(|v| v.parse::<u32>().ok()).filter(|&b| b > 0);
        let bps = field(&t, "bits_per_sample").and_then(|v| v.parse::<u32>().ok()).filter(|&b| b > 0);
        p.bits = raw.or(bps).or(match sample_fmt {
            "s16" | "s16p" => Some(16),
            "s32" | "s32p" => Some(24),
            _ => None,
        });
    }
    if p.sample_rate == 0 || p.channels == 0 {
        return Err("nessuna traccia audio trovata".into());
    }
    Ok(p)
}

pub fn stream_pcm(p: &Probe, mut sink: impl FnMut(&[i32])) -> Result<(), String> {
    let mut child = Command::new("ffmpeg")
        .args(["-v", "error", "-i", &p.path, "-map", "0:a:0", "-f", "s32le", "-acodec", "pcm_s32le", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("ffmpeg non disponibile: {e}"))?;
    let mut so = child.stdout.take().unwrap();
    let ch = p.channels as usize;
    let mut buf = vec![0u8; 4 * ch * 16384];
    let mut carry: Vec<u8> = Vec::new();
    let mut samples: Vec<i32> = Vec::new();
    loop {
        let n = so.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        carry.extend_from_slice(&buf[..n]);
        let usable = carry.len() / (4 * ch) * (4 * ch);
        samples.clear();
        samples.extend(carry[..usable].chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        carry.drain(..usable);
        sink(&samples);
    }
    child.wait().map_err(|e| e.to_string())?;
    Ok(())
}
