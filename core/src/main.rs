//! specktor-cli: analizza 1–3 tracce, stampa il confronto, salva JSON e PNG.
//! Uso: specktor-cli [--lang it|en] [--json] [--png CARTELLA] file1 [file2 file3]

use specktor_core::{analyze, i18n::t, png, report_json, Analysis};

fn main() {
    let mut lang = std::env::var("LANG").unwrap_or_else(|_| "en".into());
    let mut json = false;
    let mut png_dir: Option<String> = None;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--lang" => lang = args.next().unwrap_or_default(),
            "--json" => json = true,
            "--png" => png_dir = args.next(),
            _ => files.push(a),
        }
    }
    if files.is_empty() {
        eprintln!("uso: specktor-cli [--lang it|en] [--json] [--png CARTELLA] file1 [file2 file3]");
        std::process::exit(2);
    }
    let results: Vec<(String, Result<Analysis, String>)> = files.iter().map(|f| (f.clone(), analyze(f))).collect();

    if let Some(dir) = &png_dir {
        for (f, r) in &results {
            if let Ok(a) = r {
                let name = std::path::Path::new(f).file_name().unwrap().to_string_lossy();
                let (w, h) = (1000, 400);
                let rgb = png::render_rgb(&a.spectrogram, w, h, a.report.nyquist_hz, None);
                std::fs::write(format!("{dir}/{name}.png"), png::encode_png(&rgb, w, h)).expect("scrittura PNG");
            }
        }
    }

    if json {
        let items: Vec<String> = results
            .iter()
            .map(|(f, r)| match r {
                Ok(a) => report_json(a),
                Err(e) => format!("{{\"file\":{:?},\"error\":{:?}}}", f, e),
            })
            .collect();
        println!("[{}]", items.join(",\n"));
        return;
    }

    for (f, r) in &results {
        let name = std::path::Path::new(f).file_name().unwrap().to_string_lossy();
        println!("━━ {name}");
        let a = match r {
            Ok(a) => a,
            Err(e) => {
                println!("   errore: {e}\n");
                continue;
            }
        };
        let (p, rep) = (&a.probe, &a.report);
        let bits = p.bits.map(|b| format!("{b} bit")).unwrap_or_else(|| format!("{} kbps", p.bitrate_kbps.unwrap_or(0)));
        println!("   {} · {} Hz · {} · {}ch · {:.0}s", p.codec, p.sample_rate, bits, p.channels, p.duration_s);
        println!("   {}: {}  ({}/100)  — {}", t(&lang, "lbl.grade"), rep.grade, rep.score, t(&lang, &format!("source.{}", rep.source_code)));
        let cut = if !rep.brickwall { t(&lang, "lbl.full").to_string() } else { format!("{:.1} kHz", rep.cutoff_hz / 1000.0) };
        println!("   {}: {}", t(&lang, "lbl.cutoff"), cut);
        println!("   {}: {:.0}%  {}", t(&lang, "lbl.fake"), rep.fake_prob * 100.0, t(&lang, &format!("alert.{}", rep.alert.code())));
        for e in &rep.evidence {
            println!("     • {} ({})", t(&lang, &format!("ev.{}", e.code)), e.detail);
        }
        println!("   🎧 {}", t(&lang, &format!("sound.{}", rep.sound_code)));
        if rep.clip_ratio > 1e-5 {
            println!("   ⚠ {}: {:.3}%", t(&lang, "lbl.clip"), rep.clip_ratio * 100.0);
        }
        println!();
    }

    let ok: Vec<(&String, &Analysis)> = results.iter().filter_map(|(f, r)| r.as_ref().ok().map(|a| (f, a))).collect();
    if ok.len() >= 2 {
        let best = ok.iter().max_by_key(|(_, a)| (a.report.score, (100.0 - a.report.fake_prob * 100.0) as u32, a.probe.is_lossless_codec())).unwrap();
        let name = std::path::Path::new(best.0).file_name().unwrap().to_string_lossy();
        println!("🏆 {}: {} ({} · {}/100)", t(&lang, "lbl.best"), name, best.1.report.grade, best.1.report.score);
    }
}
