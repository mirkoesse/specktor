//! Specktor desktop: ponte tra il motore di analisi (specktor-core) e l'interfaccia.

use base64::Engine;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

/// Colonne massime inviate all'interfaccia (lo spettrogramma viene ridotto prendendo il massimo).
const MAX_COLS: usize = 2400;

#[derive(Serialize)]
struct SpecDto {
    cols: usize,
    rows: usize,
    /// Valori 0..255 (= -130..0 dBFS), colonna per colonna, in base64.
    data: String,
    seconds_per_col: f32,
    db_min: f32,
}

#[derive(Serialize)]
struct AnalysisDto {
    report: serde_json::Value,
    spectrogram: SpecDto,
}

fn reduce(sg: &specktor_core::Spectrogram) -> SpecDto {
    let rows = sg.rows;
    let cols = sg.cols.min(MAX_COLS).max(1);
    let mut out = vec![0u8; cols * rows];
    for x in 0..cols {
        let c0 = x * sg.cols / cols;
        let c1 = (((x + 1) * sg.cols) / cols).max(c0 + 1).min(sg.cols);
        for c in c0..c1 {
            for r in 0..rows {
                let v = sg.db[c * rows + r];
                let o = &mut out[x * rows + r];
                if v > *o {
                    *o = v;
                }
            }
        }
    }
    SpecDto {
        cols,
        rows,
        data: base64::engine::general_purpose::STANDARD.encode(&out),
        seconds_per_col: sg.seconds_per_col * sg.cols as f32 / cols as f32,
        db_min: specktor_core::analysis::SPEC_DB_MIN,
    }
}

/// Analizza un file in un thread separato, senza bloccare l'interfaccia.
#[tauri::command]
async fn analyze(path: String) -> Result<AnalysisDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let a = specktor_core::analyze(&path)?;
        let report = serde_json::from_str(&specktor_core::report_json(&a)).map_err(|e| e.to_string())?;
        Ok(AnalysisDto { report, spectrogram: reduce(&a.spectrogram) })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Default)]
struct Pending(Mutex<HashMap<String, Vec<String>>>);

static NEXT_WINDOW: AtomicUsize = AtomicUsize::new(1);

/// Apre una nuova finestra con i file indicati (modalità "finestre separate").
#[tauri::command]
fn open_window(app: tauri::AppHandle, files: Vec<String>) -> Result<(), String> {
    let n = NEXT_WINDOW.fetch_add(1, Ordering::SeqCst);
    let label = format!("track{n}");
    let title = files
        .first()
        .and_then(|f| std::path::Path::new(f).file_name())
        .map(|s| format!("Specktor — {}", s.to_string_lossy()))
        .unwrap_or_else(|| "Specktor".into());
    app.state::<Pending>().0.lock().unwrap().insert(label.clone(), files);
    WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(1100.0, 640.0)
        .min_inner_size(800.0, 480.0)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Una finestra appena aperta chiede quali file deve mostrare.
#[tauri::command]
fn pending_files(window: tauri::Window, state: tauri::State<Pending>) -> Vec<String> {
    state.0.lock().unwrap().remove(window.label()).unwrap_or_default()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Pending::default())
        .invoke_handler(tauri::generate_handler![analyze, open_window, pending_files])
        .run(tauri::generate_context!())
        .expect("errore all'avvio di Specktor");
}
