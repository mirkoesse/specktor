#!/usr/bin/env python3
"""Verifica il rilevatore sul corpus di test.
Uso: python3 eval.py <specktor-cli> <cartella_corpus> [minimo_corretti]"""
import json, subprocess, sys, glob, os

cli, corpus = sys.argv[1], sys.argv[2]
files = sorted(glob.glob(os.path.join(corpus, "*.*")))
res = json.loads(subprocess.run([cli, "--json", *files], capture_output=True, text=True, check=True).stdout)
ok = fail = 0
for r in res:
    name = os.path.basename(r["file"])
    fake = name.startswith("fake_")
    flagged = r["alert"] in ("medium", "high")
    good = flagged == fake
    ok += good
    fail += not good
    mark = "OK " if good else "ERR"
    print(f"{mark} {name:30s} alert={r['alert']:6s} p={r['fake_prob']:.2f} voto={r['grade']}")
print(f"\n{ok}/{ok + fail} corretti")
if len(sys.argv) > 3 and ok < int(sys.argv[3]):
    sys.exit(f"troppi errori: {ok} corretti, minimo {sys.argv[3]}")
