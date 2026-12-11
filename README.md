# Specktor

Analizzatore di spettro per DJ, sulla scia di Spek, con in più:

- **confronto** di 2–3 tracce, disposte in verticale o in orizzontale, con cursore sincronizzato;
- **download dello spettro** in PNG (singola traccia o tutto il confronto);
- **voto di qualità** (A+…F) e descrizione di **come suona** la traccia;
- **alert anti-truffa** (es. "Possibile conversione da MP3 320 a WAV"): probabilità che un WAV/FLAC/AIFF sia in realtà un MP3/AAC/OGG riconvertito, un falso hi-res (sovracampionato) o un falso 24 bit;
- nativo per **Apple Silicon** e Intel, **Windows**; interfaccia in 12 lingue.

## Download

Le app si scaricano dalla pagina **Releases** del repository. Le versioni di prova di ogni modifica sono in **Actions → App desktop → Artifacts**. Le istruzioni per il primo avvio senza firma Apple sono in [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md).

## Struttura

| Cartella | Contenuto |
|---|---|
| `core/` | Motore di analisi in Rust: decodifica (symphonia), FFT, spettrogramma, rilevamento. Include `specktor-cli`. |
| `app/src-tauri/` | App desktop (Tauri 2): trascinamento file, salvataggio PNG, comandi verso il motore. |
| `app/ui/` | Interfaccia: HTML/CSS/JS senza framework, spettrogramma su canvas, traduzioni in `i18n.js`. |
| `tools/` | Corpus di test (`make_corpus.py`), verifica del rilevatore (`eval.py`), anteprime (`mockup.py`). |

## Sviluppo

```
# motore + riga di comando
cargo build --release --manifest-path core/Cargo.toml
core/target/release/specktor-cli --lang it traccia1.flac traccia2.wav

# app desktop (serve Node e la CLI di Tauri: npm i -g @tauri-apps/cli@^2)
cd app && tauri dev
```

## Come funziona il rilevamento

| Indizio | Cosa rivela |
|---|---|
| Calo ripido (≥ 20 dB in 500 Hz) sotto i ~21 kHz, con nulla sopra | Origine lossy; la frequenza del taglio indica il bitrate |
| Bande alte che "si bucano" rispetto ai medio-alti nello stesso istante | Artefatti tipici di MP3/OGG |
| Nessun contenuto oltre i 26 kHz in un file a 88,2–192 kHz | Falso hi-res (sovracampionato) |
| File da 24 bit con gli 8 bit bassi sempre a zero | Falso 24 bit |
| MP3 "320" con la banda di un 128 | Bitrate gonfiato |

Gli indizi si combinano in un'unica probabilità. È una stima, non una prova: un master filtrato di proposito può dare un falso allarme, e un AAC 256 o un encoder a banda piena possono sfuggire. La CI verifica a ogni modifica che il rilevatore classifichi correttamente almeno 18 file su 19 del corpus di test.
