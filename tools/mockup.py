#!/usr/bin/env python3
"""Anteprima della vista Confronto, costruita dai veri risultati del motore.
Uso: python3 mockup.py <cmp.json> <cartella_png> <out.png>"""
import json, os, sys
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import FancyBboxPatch
from PIL import Image

data = json.load(open(sys.argv[1]))
pngdir, out = sys.argv[2], sys.argv[3]
BG, PANEL, TXT, DIM = "#121417", "#1c1f24", "#e8e8ea", "#8b8f98"
ALERT = {"clean": ("#2fbf71", "Nessun segno di conversione"),
         "low": ("#e2c044", "Qualche indizio: verifica a orecchio"),
         "medium": ("#f08a24", "Probabile conversione"),
         "high": ("#e5484d", "ALERT: quasi certamente un falso")}
SOURCE = {"lossless": "Lossless autentico (qualità CD)", "lossy_native": "MP3/AAC originale", "hires": "Hi-res autentico",
          "mp3_320": "Origine: MP3 320 / V0", "mp3_256": "Origine: MP3 ~256 kbps",
          "mp3_192_256": "Origine: MP3 ~192 kbps", "mp3_128": "Origine: MP3 128 kbps",
          "lossy_160_192": "Origine: MP3 160–192 / AAC 128"}
SOUND = {"sound_open": "Pieno e aperto, alti ariosi.\nIdeale per club e sound system grandi.",
         "sound_near_transparent": "Molto buono: differenze minime,\nudibili su impianti di alto livello.",
         "sound_soft_highs": "Alti un po' spenti: piatti e riverberi\nmeno ariosi, stereo più stretto.",
         "sound_dull": "Opaco: alti tagliati, hi-hat 'sabbiosi'.\nSi sente sul sound system del club.",
         "sound_poor": "Qualità scarsa, artefatti evidenti.\nSconsigliato per suonare."}
EV = {"lowpass_cutoff": "Taglio netto a {d}", "hf_holes": "Alti 'a buchi' ({d})",
      "upsampled": "Sovracampionato ({d})", "padded_bits": "Falso 24 bit ({d})",
      "lossy_upconverted": "Bitrate gonfiato ({d})"}
LABELS = ["A", "B", "C"]

fig = plt.figure(figsize=(16, 4.2 * len(data) + 1.4), dpi=100, facecolor=BG)
H = fig.get_figheight()
# barra superiore
fig.text(0.015, 1 - 0.38 / H, "Specktor", color=TXT, fontsize=20, weight="bold", va="center")
fig.text(0.105, 1 - 0.38 / H, "Confronto · " + str(len(data)) + " tracce", color=DIM, fontsize=13, va="center")
for i, (lbl, on) in enumerate([("Affiancate", True), ("Finestre separate", False), ("+ Aggiungi traccia", False)]):
    x = 0.60 + i * 0.13
    fig.patches.append(FancyBboxPatch((x, 1 - 0.58 / H), 0.115, 0.4 / H, boxstyle="round,pad=0.002,rounding_size=0.006",
                                      transform=fig.transFigure, fc="#2d6cdf" if on else PANEL, ec="#3a3f47"))
    fig.text(x + 0.0575, 1 - 0.38 / H, lbl, color=TXT, fontsize=11, ha="center", va="center")

best = max(range(len(data)), key=lambda i: (data[i]["score"], -data[i]["fake_prob"]))
row_h = 4.2 / H
for i, r in enumerate(data):
    top = 1 - 0.85 / H - i * row_h
    ax = fig.add_axes([0.045, top - row_h + 0.55 / H, 0.60, row_h - 0.85 / H])
    img = Image.open(os.path.join(pngdir, os.path.basename(r["file"]) + ".png"))
    nyq = r["sample_rate"] / 2000
    ax.imshow(img, aspect="auto", extent=[0, r["duration_s"], 0, nyq])
    if r["brickwall"]:
        ax.axhline(r["cutoff_hz"] / 1000, color="#5fd3ff", lw=1.2, ls="--")
        ax.text(r["duration_s"] * 0.99, r["cutoff_hz"] / 1000 + nyq * 0.03, f"taglio {r['cutoff_hz']/1000:.1f} kHz",
                color="#5fd3ff", ha="right", fontsize=10, weight="bold")
    ax.set_facecolor("black")
    ax.tick_params(colors=DIM, labelsize=9)
    for s in ax.spines.values():
        s.set_color("#3a3f47")
    ax.set_ylabel("kHz", color=DIM, fontsize=9)
    ax.set_xlabel("secondi", color=DIM, fontsize=9)
    bits = f"{r['bits']} bit" if r["bits"] else f"{r['bitrate_kbps']} kbps"
    ax.set_title(f"{LABELS[i]}  {os.path.basename(r['file'])}    {r['codec']} · {r['sample_rate']/1000:g} kHz · {bits}",
                 color=TXT, fontsize=12, loc="left", pad=6)

    # scheda risultati
    x0, w = 0.67, 0.315
    y0, hh = top - row_h + 0.35 / H, row_h - 0.55 / H
    color, msg = ALERT[r["alert"]]
    fig.patches.append(FancyBboxPatch((x0, y0), w, hh, boxstyle="round,pad=0,rounding_size=0.01",
                                      transform=fig.transFigure, fc=PANEL, ec=color if r["alert"] != "clean" else "#3a3f47", lw=2))
    fig.text(x0 + 0.015, y0 + hh - 0.45 / H, r["grade"], color=TXT, fontsize=40, weight="bold", va="center")
    fig.text(x0 + 0.075, y0 + hh - 0.30 / H, f"{r['score']}/100" + ("   ★ migliore" if i == best else ""), color=TXT, fontsize=13, va="center")
    fig.text(x0 + 0.075, y0 + hh - 0.62 / H, SOURCE.get(r["source"], r["source"]), color=DIM, fontsize=11, va="center")
    # badge alert + barra probabilità
    by = y0 + hh - 1.25 / H
    fig.patches.append(FancyBboxPatch((x0 + 0.015, by), w - 0.03, 0.42 / H, boxstyle="round,pad=0,rounding_size=0.006",
                                      transform=fig.transFigure, fc=color, ec="none", alpha=0.18))
    fig.text(x0 + 0.025, by + 0.21 / H, f"●  {msg}", color=color, fontsize=12, weight="bold", va="center")
    py = by - 0.42 / H
    fig.text(x0 + 0.015, py + 0.08 / H, "Probabilità di conversione", color=DIM, fontsize=10, va="center")
    fig.text(x0 + w - 0.015, py + 0.08 / H, f"{r['fake_prob']*100:.0f}%", color=color, fontsize=13, weight="bold", ha="right", va="center")
    fig.patches.append(FancyBboxPatch((x0 + 0.015, py - 0.2 / H), w - 0.03, 0.09 / H, transform=fig.transFigure,
                                      boxstyle="round,pad=0,rounding_size=0.003", fc="#2a2e35", ec="none"))
    fig.patches.append(FancyBboxPatch((x0 + 0.015, py - 0.2 / H), max((w - 0.03) * r["fake_prob"], 0.002), 0.09 / H,
                                      transform=fig.transFigure, boxstyle="round,pad=0,rounding_size=0.003", fc=color, ec="none"))
    ty = py - 0.48 / H
    for e in r["evidence"][:3]:
        fig.text(x0 + 0.02, ty, "• " + EV[e["code"]].format(d=e["detail"]), color=TXT, fontsize=10.5, va="center")
        ty -= 0.27 / H
    fig.text(x0 + 0.015, y0 + 0.42 / H, "Come suona: " + SOUND[r["sound"]].replace("\n", "\n"), color=TXT, fontsize=10.5, va="center")

fig.savefig(out, facecolor=BG)
print(out)
