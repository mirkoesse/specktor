/* Specktor — interfaccia. Nessun framework: HTML + canvas. */
"use strict";

const T = window.__TAURI__ || null;
const invoke = T ? T.core.invoke : null;
const FORMATS = ["wav", "wave", "aif", "aiff", "aifc", "flac", "m4a", "mp4", "alac", "aac", "mp3", "ogg", "oga", "mka", "mkv", "webm", "caf"];
const LETTERS = ["1", "2", "3"]; // numeri, per non confonderli con i voti A–F
const ALERT_COLOR = { clean: "#2fbf71", low: "#e2c044", medium: "#f08a24", high: "#e5484d" };

const state = {
  mode: "single",       // "single" | "compare"
  count: 2,             // tracce nel confronto
  layout: "stack",      // "stack" | "windows"
  tracks: [],           // { path, name, status, data, error, img }
  hoverTime: null,      // secondi, condiviso tra i pannelli
};

/* ---------- impostazioni persistenti ---------- */
function load(k, d) { try { return localStorage.getItem(k) ?? d; } catch { return d; } }
function save(k, v) { try { localStorage.setItem(k, v); } catch {} }
state.count = +load("count", 2);
state.layout = load("layout", "stack");
setLang(load("lang", detectLang()));

/* ---------- palette (uguale al motore) ---------- */
const PALETTE = (() => {
  const st = [[0, [0, 0, 0]], [.2, [0, 0, .55]], [.4, [.55, 0, .65]], [.6, [.9, .05, .15]], [.78, [1, .55, 0]], [.92, [1, .95, .15]], [1, [1, 1, 1]]];
  const p = new Uint8ClampedArray(256 * 3);
  for (let i = 0; i < 256; i++) {
    const t = i / 255;
    let j = 0; while (j < st.length - 2 && st[j + 1][0] <= t) j++;
    const [t0, c0] = st[j], [t1, c1] = st[j + 1];
    const u = Math.min(1, Math.max(0, (t - t0) / (t1 - t0)));
    for (let c = 0; c < 3; c++) p[i * 3 + c] = (c0[c] + (c1[c] - c0[c]) * u) * 255;
  }
  return p;
})();

/* ---------- utilità ---------- */
const $ = (s, r = document) => r.querySelector(s);
const el = (tag, cls, html) => { const e = document.createElement(tag); if (cls) e.className = cls; if (html != null) e.innerHTML = html; return e; };
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const baseName = (p) => p.split(/[\\/]/).pop();
const fmtTime = (s) => { s = Math.max(0, s); const m = Math.floor(s / 60); return `${m}:${String(Math.floor(s % 60)).padStart(2, "0")}`; };
const fmtNum = (v, d = 1) => new Intl.NumberFormat(currentLang(), { maximumFractionDigits: d, minimumFractionDigits: d }).format(v);
const isAudio = (p) => FORMATS.includes((p.split(".").pop() || "").toLowerCase());

/* ---------- caricamento ---------- */
async function addFiles(paths, slot = null) {
  paths = paths.filter(isAudio);
  if (!paths.length) return;
  if (state.mode === "single" && paths.length > 1) setMode("compare", Math.min(3, paths.length));
  const cap = state.mode === "compare" ? state.count : 1;
  paths = paths.slice(0, 3);

  if (state.layout === "windows" && state.mode === "compare" && invoke) {
    // finestre separate: la prima traccia qui, le altre in finestre nuove
    const [first, ...rest] = paths;
    for (const p of rest) invoke("open_window", { files: [p] }).catch(console.error);
    paths = [first];
  }

  if (state.mode === "single") { state.tracks = []; slot = 0; }
  for (const p of paths) {
    let i = slot != null ? slot : state.tracks.findIndex((t) => !t);
    if (i < 0) i = state.tracks.length < cap ? state.tracks.length : cap - 1;
    slot = null;
    const tr = { path: p, name: baseName(p), status: "loading" };
    state.tracks[i] = tr;
    render();
    analyze(tr);
  }
}

async function analyze(tr) {
  try {
    const data = invoke ? await invoke("analyze", { path: tr.path }) : await demoAnalyze(tr.path);
    tr.data = data;
    tr.status = "ok";
    tr.img = buildImage(data.spectrogram);
  } catch (e) {
    tr.status = "error";
    tr.error = String(e);
  }
  render();
}

function buildImage(sg) {
  const bytes = Uint8Array.from(atob(sg.data), (c) => c.charCodeAt(0));
  const cv = document.createElement("canvas");
  cv.width = sg.cols; cv.height = sg.rows;
  const ctx = cv.getContext("2d");
  const im = ctx.createImageData(sg.cols, sg.rows);
  for (let x = 0; x < sg.cols; x++) {
    for (let r = 0; r < sg.rows; r++) {
      const v = bytes[x * sg.rows + r];
      const o = ((sg.rows - 1 - r) * sg.cols + x) * 4;
      im.data[o] = PALETTE[v * 3]; im.data[o + 1] = PALETTE[v * 3 + 1]; im.data[o + 2] = PALETTE[v * 3 + 2]; im.data[o + 3] = 255;
    }
  }
  ctx.putImageData(im, 0, 0);
  return { canvas: cv, bytes };
}

async function pickFiles(slot = null) {
  if (!T) return;
  const sel = await T.dialog.open({ multiple: slot == null, filters: [{ name: "Audio", extensions: FORMATS }] });
  if (!sel) return;
  const list = (Array.isArray(sel) ? sel : [sel]).map((f) => (typeof f === "string" ? f : f.path));
  addFiles(list, slot);
}

/* ---------- modalità ---------- */
function setMode(mode, count) {
  state.mode = mode;
  if (count) { state.count = count; save("count", count); }
  if (mode === "single") state.tracks = state.tracks.filter(Boolean).slice(0, 1);
  else state.tracks = state.tracks.slice(0, state.count);
  render();
}

/* ---------- disegno ---------- */
const M = { l: 52, r: 66, t: 28, b: 26 };
const panels = []; // { tr, plot, base, over, tip }

function render() {
  translatePage();
  $("#seg-count").hidden = $("#seg-layout").hidden = state.mode !== "compare";
  for (const b of document.querySelectorAll("#seg-mode button")) b.classList.toggle("on", b.dataset.mode === state.mode);
  for (const b of document.querySelectorAll("#seg-count button")) b.classList.toggle("on", +b.dataset.count === state.count);
  for (const b of document.querySelectorAll("#seg-layout button")) b.classList.toggle("on", b.dataset.layout === state.layout);

  const main = $("#main");
  main.innerHTML = "";
  panels.length = 0;
  const slots = state.mode === "compare" ? state.count : 1;
  const ready = state.tracks.filter((t) => t && t.status === "ok");

  if (state.mode === "single" && !state.tracks[0]) {
    const d = el("div", "drop", `<div class="big">${t("drop.title")}</div><div>${t("drop.sub")}</div><div class="formats">${t("drop.formats")}</div>`);
    d.dataset.slot = 0;
    d.onclick = () => pickFiles();
    main.append(d);
  } else {
    for (let i = 0; i < slots; i++) {
      const tr = state.tracks[i];
      if (!tr) {
        const d = el("div", "drop", `<div class="slot-letter">${LETTERS[i]}</div><div class="big">${t("drop.slot", { n: i + 1 })}</div><div class="formats">${t("drop.formats")}</div>`);
        d.dataset.slot = i;
        d.onclick = () => pickFiles(i);
        main.append(d);
        continue;
      }
      main.append(trackView(tr, i, ready));
    }
  }
  renderSummary(ready);
  requestAnimationFrame(drawAll);
}

function trackView(tr, i, ready) {
  const row = el("section", "track");
  row.dataset.slot = i;
  const plot = el("div", "plot");
  const letter = state.mode === "compare" ? `<b>${LETTERS[i]}</b>` : "";
  let tech = "";
  if (tr.status === "ok") {
    const r = tr.data.report;
    tech = ` <span>${esc(r.codec)} · ${fmtNum(r.sample_rate / 1000, r.sample_rate % 1000 ? 1 : 0)} kHz · ${r.bits ? r.bits + " bit" : (r.bitrate_kbps || "?") + " kbps"}</span>`;
  }
  plot.append(el("div", "title", `${letter}${esc(tr.name)}${tech}`));
  const card = el("aside", "card");

  if (tr.status === "loading") {
    plot.append(el("div", "status", `<div class="spinner"></div>${t("status.loading")}`));
    card.append(el("div", "status", `<div class="spinner"></div>`));
  } else if (tr.status === "error") {
    plot.append(el("div", "status err", `${t("status.error")}<br><small>${esc(tr.error)}</small>`));
    card.append(el("div", "err", esc(tr.error)));
  } else {
    const base = el("canvas"), over = el("canvas"), tip = el("div", "tip");
    tip.hidden = true;
    plot.append(base, over, tip);
    const p = { tr, plot, base, over, tip };
    panels.push(p);
    over.addEventListener("mousemove", (e) => hover(p, e));
    over.addEventListener("mouseleave", () => { state.hoverTime = null; tip.hidden = true; drawOverlays(); });
    fillCard(card, tr, i, ready);
  }
  row.append(plot, card);
  return row;
}

function evidenceText(e) {
  return t("ev." + e.code) + (e.detail ? ` (${esc(e.detail)})` : "");
}

function alertText(r) {
  const codes = r.evidence.map((e) => e.code);
  if (r.alert !== "clean" && codes.every((c) => c === "upsampled" || c === "padded_bits")) return t("alert.fake_hires");
  return t("alert." + r.alert);
}

function isLosslessCodec(c) {
  return c.startsWith("pcm") || ["flac", "alac", "wavpack", "ape", "tta"].includes(c);
}

function sourceText(r) {
  if (!isLosslessCodec(r.codec)) return `${t("src.lossy_native")} (${r.codec.toUpperCase()}${r.bitrate_kbps ? " " + r.bitrate_kbps + " kbps" : ""})`;
  return t("src." + r.source);
}

function fillCard(card, tr, i, ready) {
  const r = tr.data.report;
  card.classList.add("a-" + r.alert);
  const isBest = state.mode === "compare" && ready.length > 1 && bestTrack(ready) === tr;
  const prob = Math.round(r.fake_prob * 100);
  const col = ALERT_COLOR[r.alert];
  const cut = r.brickwall ? `${fmtNum(r.cutoff_hz / 1000)} kHz` : t("tech.natural");
  const bits = r.bits ? (r.effective_bits && r.effective_bits !== r.bits ? `${r.bits} → ${r.effective_bits} ${t("tech.real")}` : `${r.bits}`) : "—";
  card.innerHTML = `
    <div class="head"><div class="grade">${r.grade}</div>
      <div><div class="score">${r.score}/100${isBest ? `<span class="best">★ ${t("card.best")}</span>` : ""}</div>
      <div class="source">${sourceText(r)}</div></div></div>
    <div class="badge ${r.alert}">${alertText(r)}</div>
    <div class="prob"><span>${t("card.prob")}</span><b style="color:${col}">${prob}%</b></div>
    <div class="bar"><i style="width:${Math.max(prob, 1)}%;background:${col}"></i></div>
    ${r.evidence.length ? `<ul class="ev">${r.evidence.map((e) => `<li>${evidenceText(e)}</li>`).join("")}</ul>` : ""}
    <div class="sound"><b>${t("card.sound")}:</b> ${t("sound." + r.sound)}</div>
    <div class="tech">
      <span>${t("tech.cutoff")}</span><span>${cut}</span>
      <span>${t("tech.bits")}</span><span>${bits}</span>
      <span>${t("tech.bitrate")}</span><span>${r.bitrate_kbps ? r.bitrate_kbps + " kbps" : "—"}</span>
      <span>${t("tech.duration")}</span><span>${fmtTime(r.duration_s)}</span>
      <span>${t("tech.peak")}</span><span>${fmtNum(r.peak_dbfs)} dBFS</span>
      <span>${t("tech.clipping")}</span><span>${r.clip_ratio > 1e-5 ? fmtNum(r.clip_ratio * 100, 3) + " %" : t("tech.none")}</span>
    </div>`;
}

function bestTrack(ready) {
  return ready.slice().sort((a, b) => {
    const ra = a.data.report, rb = b.data.report;
    const la = isLosslessCodec(ra.codec), lb = isLosslessCodec(rb.codec);
    return (rb.score - ra.score) || (ra.fake_prob - rb.fake_prob) || (lb - la);
  })[0];
}

function renderSummary(ready) {
  const f = $("#summary");
  if (state.mode !== "compare" || ready.length < 2) { f.hidden = true; return; }
  f.hidden = false;
  const best = bestTrack(ready);
  const idx = (tr) => LETTERS[state.tracks.indexOf(tr)];
  const fakes = ready.filter((tr) => tr.data.report.alert === "high" || tr.data.report.alert === "medium");
  f.innerHTML = `<span>★ ${t("cmp.best", { x: `<b>${idx(best)}</b> — ${esc(best.name)}` })}</span>` +
    fakes.map((tr) => `<span class="warn">⚠ ${t("cmp.warn", { x: idx(tr) })}</span>`).join("") +
    `<span class="note">${t("help.disclaimer")}</span>`;
}

function niceStep(range, target) {
  const raw = range / target, p = Math.pow(10, Math.floor(Math.log10(raw)));
  for (const m of [1, 2, 2.5, 5, 10]) if (m * p >= raw) return m * p;
  return 10 * p;
}

function drawAll() { for (const p of panels) drawBase(p); drawOverlays(); }

function sizeCanvas(cv, w, h) {
  const dpr = window.devicePixelRatio || 1;
  if (cv.width !== Math.round(w * dpr) || cv.height !== Math.round(h * dpr)) { cv.width = Math.round(w * dpr); cv.height = Math.round(h * dpr); }
  const ctx = cv.getContext("2d");
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return ctx;
}

function geom(p) {
  const w = p.plot.clientWidth, h = p.plot.clientHeight;
  return { w, h, x: M.l, y: M.t, pw: Math.max(10, w - M.l - M.r), ph: Math.max(10, h - M.t - M.b) };
}

function drawBase(p) {
  const g = geom(p);
  const ctx = sizeCanvas(p.base, g.w, g.h);
  const r = p.tr.data.report, sg = p.tr.data.spectrogram;
  const nyq = r.sample_rate / 2000, dur = r.duration_s || sg.cols * sg.seconds_per_col;
  ctx.fillStyle = "#000"; ctx.fillRect(0, 0, g.w, g.h);
  ctx.imageSmoothingEnabled = true; ctx.imageSmoothingQuality = "high";
  ctx.drawImage(p.tr.img.canvas, g.x, g.y, g.pw, g.ph);
  ctx.font = "11px -apple-system, Segoe UI, sans-serif";
  ctx.fillStyle = "#9aa0a8"; ctx.strokeStyle = "rgba(255,255,255,.18)"; ctx.lineWidth = 1;
  // asse frequenze
  const fs = niceStep(nyq, Math.max(3, g.ph / 45));
  ctx.textAlign = "right"; ctx.textBaseline = "middle";
  for (let f = 0; f <= nyq + 1e-6; f += fs) {
    const y = g.y + g.ph - (f / nyq) * g.ph;
    ctx.fillText(fmtNum(f, fs < 1 ? 1 : 0), g.x - 6, y);
    ctx.beginPath(); ctx.moveTo(g.x - 3, y + .5); ctx.lineTo(g.x, y + .5); ctx.stroke();
  }
  ctx.save(); ctx.translate(12, g.y + g.ph / 2); ctx.rotate(-Math.PI / 2); ctx.textAlign = "center"; ctx.fillText("kHz", 0, 0); ctx.restore();
  // asse tempo
  const ts = niceStep(dur, Math.max(3, g.pw / 90));
  ctx.textAlign = "center"; ctx.textBaseline = "top";
  for (let s = 0; s <= dur + 1e-6; s += ts) {
    const x = g.x + (s / dur) * g.pw;
    ctx.fillText(fmtTime(s), x, g.y + g.ph + 6);
    ctx.beginPath(); ctx.moveTo(x + .5, g.y + g.ph); ctx.lineTo(x + .5, g.y + g.ph + 3); ctx.stroke();
  }
  // taglio
  if (r.brickwall) {
    const y = g.y + g.ph - (r.cutoff_hz / 1000 / nyq) * g.ph;
    ctx.setLineDash([7, 5]); ctx.strokeStyle = "#5fd3ff"; ctx.lineWidth = 1.5;
    ctx.beginPath(); ctx.moveTo(g.x, y); ctx.lineTo(g.x + g.pw, y); ctx.stroke(); ctx.setLineDash([]);
    ctx.fillStyle = "#5fd3ff"; ctx.font = "bold 12px -apple-system, Segoe UI, sans-serif"; ctx.textAlign = "right"; ctx.textBaseline = "bottom";
    ctx.fillText(`${t("tech.cutoff")} ${fmtNum(r.cutoff_hz / 1000)} kHz`, g.x + g.pw - 6, y - 4);
  }
  // legenda dB
  const lx = g.x + g.pw + 12, lw = 12;
  const grd = ctx.createLinearGradient(0, g.y + g.ph, 0, g.y);
  for (let i = 0; i <= 16; i++) { const v = Math.round(i / 16 * 255); grd.addColorStop(i / 16, `rgb(${PALETTE[v * 3]},${PALETTE[v * 3 + 1]},${PALETTE[v * 3 + 2]})`); }
  ctx.fillStyle = grd; ctx.fillRect(lx, g.y, lw, g.ph);
  ctx.fillStyle = "#9aa0a8"; ctx.font = "11px -apple-system, Segoe UI, sans-serif"; ctx.textAlign = "left"; ctx.textBaseline = "middle";
  const dbMin = sg.db_min;
  for (let db = 0; db >= dbMin; db -= 20) ctx.fillText(String(db), lx + lw + 4, g.y + (db / dbMin) * g.ph);
  ctx.fillText("dB", lx, g.y - 10);
}

function hover(p, e) {
  const g = geom(p);
  const rect = p.over.getBoundingClientRect();
  const mx = e.clientX - rect.left, my = e.clientY - rect.top;
  const r = p.tr.data.report, sg = p.tr.data.spectrogram;
  const dur = r.duration_s || sg.cols * sg.seconds_per_col, nyq = r.sample_rate / 2;
  if (mx < g.x || mx > g.x + g.pw || my < g.y || my > g.y + g.ph) { p.tip.hidden = true; state.hoverTime = null; drawOverlays(); return; }
  const tx = (mx - g.x) / g.pw, fy = 1 - (my - g.y) / g.ph;
  state.hoverTime = tx * dur;
  const col = Math.min(sg.cols - 1, Math.floor(tx * sg.cols)), row = Math.min(sg.rows - 1, Math.floor(fy * sg.rows));
  const db = sg.db_min + (p.tr.img.bytes[col * sg.rows + row] / 255) * -sg.db_min;
  p.tip.hidden = false;
  p.tip.textContent = `${fmtNum(fy * nyq / 1000, 2)} kHz · ${fmtTime(tx * dur)} · ${fmtNum(db, 0)} dB`;
  const tw = p.tip.offsetWidth;
  p.tip.style.left = Math.min(mx + 12, g.w - tw - 4) + "px";
  p.tip.style.top = Math.max(my - 30, 2) + "px";
  p.hoverY = my;
  drawOverlays(p);
}

function drawOverlays(active) {
  for (const p of panels) {
    const g = geom(p);
    const ctx = sizeCanvas(p.over, g.w, g.h);
    ctx.clearRect(0, 0, g.w, g.h);
    if (state.hoverTime == null) continue;
    const r = p.tr.data.report, sg = p.tr.data.spectrogram;
    const dur = r.duration_s || sg.cols * sg.seconds_per_col;
    if (state.hoverTime > dur) continue;
    const x = g.x + (state.hoverTime / dur) * g.pw;
    ctx.strokeStyle = "rgba(255,255,255,.75)"; ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(x + .5, g.y); ctx.lineTo(x + .5, g.y + g.ph); ctx.stroke();
    if (p === active && p.hoverY != null) {
      ctx.strokeStyle = "rgba(255,255,255,.35)";
      ctx.beginPath(); ctx.moveTo(g.x, p.hoverY + .5); ctx.lineTo(g.x + g.pw, p.hoverY + .5); ctx.stroke();
    }
    if (p !== active) p.tip.hidden = true;
  }
}

/* ---------- trascinamento file ---------- */
function slotAt(x, y) {
  const node = document.elementFromPoint(x, y);
  const s = node && node.closest("[data-slot]");
  return s ? +s.dataset.slot : null;
}
function highlight(slot) {
  for (const n of document.querySelectorAll("[data-slot]")) n.classList.toggle("over", slot != null && +n.dataset.slot === slot);
}

async function setupDragDrop() {
  if (!T) return;
  const win = T.webviewWindow.getCurrentWebviewWindow();
  await win.onDragDropEvent((ev) => {
    const pl = ev.payload;
    const dpr = window.devicePixelRatio || 1;
    const pos = pl.position ? { x: pl.position.x / dpr, y: pl.position.y / dpr } : null;
    if (pl.type === "enter" || pl.type === "over") {
      $("#drag-veil").hidden = false;
      highlight(pos ? slotAt(pos.x, pos.y) : null);
    } else if (pl.type === "drop") {
      $("#drag-veil").hidden = true; highlight(null);
      const slot = pos && state.mode === "compare" && pl.paths.length === 1 ? slotAt(pos.x, pos.y) : null;
      addFiles(pl.paths, slot);
    } else {
      $("#drag-veil").hidden = true; highlight(null);
    }
  });
}

/* ---------- avvio ---------- */
function bindUi() {
  $("#btn-open").onclick = () => pickFiles();
  $("#btn-clear").onclick = () => { state.tracks = []; render(); };
  for (const b of document.querySelectorAll("#seg-mode button")) b.onclick = () => setMode(b.dataset.mode);
  for (const b of document.querySelectorAll("#seg-count button")) b.onclick = () => setMode("compare", +b.dataset.count);
  for (const b of document.querySelectorAll("#seg-layout button")) b.onclick = () => { state.layout = b.dataset.layout; save("layout", state.layout); render(); };
  const sel = $("#lang");
  for (const [code, name] of LANGS) sel.append(new Option(name, code));
  sel.value = currentLang();
  sel.onchange = () => { setLang(sel.value); save("lang", sel.value); render(); };
  new ResizeObserver(() => requestAnimationFrame(drawAll)).observe($("#main"));
  // il browser non deve aprire i file trascinati
  window.addEventListener("dragover", (e) => e.preventDefault());
  window.addEventListener("drop", (e) => e.preventDefault());
}

async function start() {
  bindUi();
  render();
  await setupDragDrop();
  if (invoke) {
    const files = await invoke("pending_files");
    if (files.length) addFiles(files);
  } else if (window.SPECKTOR_DEMO) {
    setMode("compare", window.SPECKTOR_DEMO.length);
    window.SPECKTOR_DEMO.forEach((d, i) => { const tr = { path: d.report.file, name: baseName(d.report.file), status: "ok", data: d }; tr.img = buildImage(d.spectrogram); state.tracks[i] = tr; });
    render();
  }
}

async function demoAnalyze() { throw new Error("demo"); }

start();
