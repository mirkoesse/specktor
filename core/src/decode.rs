//! Lettura metadati e decodifica.
//! - feature `native` (predefinita): `symphonia`, Rust puro, nessun programma esterno.
//! - feature `ffmpeg`: usa ffprobe/ffmpeg installati (formati extra: Opus, WMA...).
//! Con entrambe attive si prova prima `native` e, se fallisce, ffmpeg.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Backend {
    #[cfg(feature = "native")]
    #[default]
    Native,
    #[cfg(feature = "ffmpeg")]
    #[cfg_attr(not(feature = "native"), default)]
    Ffmpeg,
}

#[derive(Debug, Clone, Default)]
pub struct Probe {
    pub backend: Backend,
    pub path: String,
    pub container: String,
    pub codec: String,
    pub sample_rate: u32,
    pub channels: u32,
    /// Bit dichiarati dal file (None per formati lossy o float).
    pub bits: Option<u32>,
    pub is_float: bool,
    pub duration_s: f64,
    pub bitrate_kbps: Option<u32>,
}

impl Probe {
    /// Il codec del file è senza perdita (WAV, AIFF, FLAC, ALAC, WavPack, APE, DSD...).
    pub fn is_lossless_codec(&self) -> bool {
        let c = self.codec.as_str();
        c.starts_with("pcm_") || c.starts_with("dsd_")
            || matches!(c, "flac" | "alac" | "wavpack" | "ape" | "tta" | "mlp" | "truehd" | "wmalossless" | "shorten")
    }
}


#[cfg(not(any(feature = "native", feature = "ffmpeg")))]
compile_error!("attiva almeno una delle feature `native` o `ffmpeg`");

pub fn probe(path: &str) -> Result<Probe, String> {
    #[cfg(feature = "native")]
    {
        let r = crate::decode_native::probe(path);
        #[cfg(feature = "ffmpeg")]
        if r.is_err() {
            return crate::decode_ffmpeg::probe(path);
        }
        return r;
    }
    #[cfg(all(feature = "ffmpeg", not(feature = "native")))]
    return crate::decode_ffmpeg::probe(path);
}

/// Decodifica in blocchi di campioni interi a 32 bit, interlacciati.
/// I campioni a 16/24 bit arrivano allineati a sinistra (i bit bassi sono zero),
/// il che permette di verificare la profondità di bit reale.
pub fn stream_pcm(p: &Probe, sink: impl FnMut(&[i32])) -> Result<(), String> {
    match p.backend {
        #[cfg(feature = "native")]
        Backend::Native => crate::decode_native::stream_pcm(p, sink),
        #[cfg(feature = "ffmpeg")]
        Backend::Ffmpeg => crate::decode_ffmpeg::stream_pcm(p, sink),
    }
}
