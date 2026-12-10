//! Rendering dello spettrogramma in PNG (senza dipendenze), palette in stile Spek.

use crate::analysis::Spectrogram;

/// Palette: nero → blu → viola → rosso → arancio → giallo → bianco.
pub fn palette() -> [[u8; 3]; 256] {
    let stops: [(f32, [f32; 3]); 7] = [
        (0.00, [0.0, 0.0, 0.0]),
        (0.20, [0.0, 0.0, 0.55]),
        (0.40, [0.55, 0.0, 0.65]),
        (0.60, [0.90, 0.05, 0.15]),
        (0.78, [1.0, 0.55, 0.0]),
        (0.92, [1.0, 0.95, 0.15]),
        (1.00, [1.0, 1.0, 1.0]),
    ];
    let mut pal = [[0u8; 3]; 256];
    for (i, px) in pal.iter_mut().enumerate() {
        let t = i as f32 / 255.0;
        let j = stops.iter().rposition(|s| s.0 <= t).unwrap().min(stops.len() - 2);
        let (t0, c0) = stops[j];
        let (t1, c1) = stops[j + 1];
        let u = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
        for c in 0..3 {
            px[c] = ((c0[c] + (c1[c] - c0[c]) * u) * 255.0) as u8;
        }
    }
    pal
}

/// Ridimensiona lo spettrogramma a `width` colonne (massimo per gruppo) e
/// restituisce pixel RGB, riga 0 = frequenza più alta.
/// `max_hz` limita l'asse verticale (None = fino a Nyquist).
pub fn render_rgb(sg: &Spectrogram, width: usize, height: usize, nyquist: f32, max_hz: Option<f32>) -> Vec<u8> {
    let pal = palette();
    let top_hz = max_hz.unwrap_or(nyquist).min(nyquist);
    let mut rgb = vec![0u8; width * height * 3];
    for x in 0..width {
        let c0 = x * sg.cols / width;
        let c1 = (((x + 1) * sg.cols) / width).max(c0 + 1).min(sg.cols);
        for y in 0..height {
            let hz = top_hz * (height - 1 - y) as f32 / (height - 1) as f32;
            let r = ((hz / nyquist) * (sg.rows - 1) as f32).round() as usize;
            let mut v = 0u8;
            for c in c0..c1 {
                v = v.max(sg.db[c * sg.rows + r]);
            }
            let o = (y * width + x) * 3;
            rgb[o..o + 3].copy_from_slice(&pal[v as usize]);
        }
    }
    rgb
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut c = kind.to_vec();
    c.extend_from_slice(data);
    out.extend_from_slice(&c);
    out.extend_from_slice(&crc32(&c).to_be_bytes());
}

/// Codifica RGB in PNG (deflate "stored", nessuna compressione).
pub fn encode_png(rgb: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width * 3 + 1) * height);
    for y in 0..height {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * width * 3..(y + 1) * width * 3]);
    }
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
