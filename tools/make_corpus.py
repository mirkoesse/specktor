#!/usr/bin/env python3
"""Genera un corpus di test: tracce "originali" a banda piena e versioni
transcodificate (MP3/AAC/OGG/Opus -> WAV/FLAC), upsampling e falso 24 bit.
Uso: python3 make_corpus.py <cartella_output>"""
import os, subprocess, sys
import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfilt

OUT = sys.argv[1] if len(sys.argv) > 1 else "corpus"
SR = 96000
DUR = 24.0
rng = np.random.default_rng(7)


def ff(*args):
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", *args], check=True)


def env(n, attack, decay):
    t = np.arange(n) / SR
    return np.minimum(t / attack, 1.0) * np.exp(-t / decay)


def make_track(bright=True):
    n = int(SR * DUR)
    out = np.zeros((n, 2))
    bpm = 126
    beat = int(SR * 60 / bpm)
    # cassa
    kl = int(0.35 * SR)
    t = np.arange(kl) / SR
    kick = np.sin(2 * np.pi * (45 + 110 * np.exp(-t * 30)) * t) * env(kl, 0.001, 0.12)
    # hi-hat: rumore filtrato passa-alto, energia fino a ~40 kHz
    hl = int(0.08 * SR)
    hp = butter(4, 6000, "hp", fs=SR, output="sos")
    for i in range(0, n - kl, beat):
        out[i:i + kl] += kick[:, None] * 0.8
    for i in range(beat // 2, n - hl, beat // 2):
        hat = sosfilt(hp, rng.standard_normal(hl)) * env(hl, 0.0005, 0.02)
        pan = rng.uniform(0.3, 0.7)
        out[i:i + hl, 0] += hat * 0.35 * pan
        out[i:i + hl, 1] += hat * 0.35 * (1 - pan)
    # accordi a dente di sega con armoniche fino a ~30 kHz
    chords = [[110, 138.6, 164.8], [98, 123.5, 146.8], [87.3, 110, 130.8], [98, 123.5, 155.6]]
    bar = beat * 4
    tt = np.arange(bar) / SR
    for b in range(n // bar):
        seg = np.zeros(bar)
        for f0 in chords[b % 4]:
            for k in range(1, int(30000 / f0)):
                seg += np.sin(2 * np.pi * f0 * k * tt * (1 + 0.002 * rng.standard_normal())) / k
        seg *= 0.05 * (0.6 + 0.4 * np.sin(2 * np.pi * 0.5 * tt))
        out[b * bar:(b + 1) * bar, 0] += seg
        out[b * bar:(b + 1) * bar, 1] += np.roll(seg, 30)
    # fondo di rumore rosa leggero (aria, riverbero)
    w = rng.standard_normal((n, 2))
    pink = sosfilt(butter(1, 200, "lp", fs=SR, output="sos"), w, axis=0) * 3 + w * 0.15
    out += pink * 0.01
    if not bright:  # registrazione "scura" ma autentica: pendenza dolce
        out = sosfilt(butter(2, 9000, "lp", fs=SR, output="sos"), out, axis=0)
    out /= np.max(np.abs(out)) * 1.12
    return out.astype(np.float32)


def main():
    os.makedirs(OUT, exist_ok=True)
    tmp = os.path.join(OUT, "_master96.wav")
    wavfile.write(tmp, SR, make_track(True))
    tmp_dark = os.path.join(OUT, "_dark96.wav")
    wavfile.write(tmp_dark, SR, make_track(False))

    o = lambda name: os.path.join(OUT, name)
    # --- originali ---
    ff("-i", tmp, "-ar", "44100", "-c:a", "pcm_s16le", o("orig_44k16.wav"))
    ff("-i", tmp, "-ar", "96000", "-c:a", "pcm_s24le", o("orig_96k24.wav"))
    ff("-i", tmp, "-ar", "44100", "-c:a", "flac", o("orig_44k16.flac"))
    ff("-i", tmp_dark, "-ar", "44100", "-c:a", "pcm_s16le", o("orig_dark_44k16.wav"))
    # master con brickwall a 20 kHz (alcuni mastering lo fanno): possibile falso positivo
    ff("-i", tmp, "-af", "lowpass=f=20000:poles=2,lowpass=f=20000:poles=2", "-ar", "44100",
       "-c:a", "pcm_s16le", o("orig_lp20k_44k16.wav"))
    # --- falsi: lossy -> wav ---
    src = o("orig_44k16.wav")
    for br in [128, 192, 256, 320]:
        mp3 = o(f"_tmp_{br}.mp3")
        ff("-i", src, "-c:a", "libmp3lame", "-b:a", f"{br}k", mp3)
        ff("-i", mp3, "-c:a", "pcm_s16le", o(f"fake_mp3_{br}.wav"))
        os.remove(mp3)
    mp3 = o("_tmp_v0.mp3")
    ff("-i", src, "-c:a", "libmp3lame", "-q:a", "0", mp3)
    ff("-i", mp3, "-c:a", "pcm_s16le", o("fake_mp3_v0.wav"))
    ff("-i", mp3, "-c:a", "flac", o("fake_mp3_v0.flac"))
    os.remove(mp3)
    for br in [128, 256]:
        m4a = o(f"_tmp_{br}.m4a")
        ff("-i", src, "-c:a", "aac", "-b:a", f"{br}k", m4a)
        ff("-i", m4a, "-c:a", "pcm_s16le", o(f"fake_aac_{br}.wav"))
        os.remove(m4a)
    ogg = o("_tmp.ogg")
    ff("-i", src, "-c:a", "libvorbis", "-q:a", "5", ogg)
    ff("-i", ogg, "-c:a", "pcm_s16le", o("fake_ogg_q5.wav"))
    os.remove(ogg)
    opus = o("_tmp.opus")
    ff("-i", src, "-c:a", "libopus", "-b:a", "128k", opus)
    ff("-i", opus, "-ar", "44100", "-c:a", "pcm_s16le", o("fake_opus_128.wav"))
    os.remove(opus)
    # MP3 320 "gonfiato" a 96k/24 bit: il classico falso hi-res
    mp3 = o("_tmp_hr.mp3")
    ff("-i", src, "-c:a", "libmp3lame", "-b:a", "320k", mp3)
    ff("-i", mp3, "-ar", "96000", "-c:a", "pcm_s24le", o("fake_mp3_320_as_96k24.wav"))
    os.remove(mp3)
    # --- falsi hi-res da sorgente lossless ---
    ff("-i", src, "-ar", "96000", "-c:a", "pcm_s24le", o("fake_upsampled_44to96.wav"))
    ff("-i", src, "-c:a", "pcm_s24le", o("fake_16bit_as_24.wav"))
    # lossy veri (il programma deve analizzarli senza alert di "truffa")
    ff("-i", src, "-c:a", "libmp3lame", "-b:a", "320k", o("lossy_real_320.mp3"))
    os.remove(tmp); os.remove(tmp_dark)


if __name__ == "__main__":
    main()
