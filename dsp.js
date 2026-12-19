'use strict';
/* ================= shared helpers ================= */
const $ = s => document.querySelector(s);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const clone = o => JSON.parse(JSON.stringify(o));
const api = window.apo || { // stub so the UI also runs in a plain browser
  status: async () => ({ dir: '(not in app)', exists: false, writable: false, included: false }),
  write: async () => ({ ok: false, error: 'Not running inside the desktop app' }),
  connect: async () => ({ ok: false }), disconnect: async () => ({ ok: false }), chooseDir: async () => ({}),
  openFile: async () => null, openBinary: async () => null, saveFile: async () => false, overlay: async () => {}, setZoom: f => { document.body.style.zoom = f; }, version: async () => 'dev', systemAccent: async () => '#0078d4', onAccent() {},
  fetchText: async () => ({ ok: false, error: 'Not running inside the desktop app' }), onTray: () => {}, trayState: () => {}
};
const COLORS = ['#f0f0f2', '#c8c8cd', '#a4a4ab', '#8a8a92', '#dcdce0', '#b4b4ba', '#989aa0', '#7c7c84', '#d2d2d6', '#a0a0a6'];
// measurement curves keep real colours so left/right and several headphones stay easy to tell apart
const MCOLORS = ['#a98bff', '#5fd0ff', '#ff8fb1', '#8fe3a0', '#ffc27a', '#e6e6ea'];
const HASGAIN = t => t === 'PK' || t === 'LSC' || t === 'HSC';
const TYPES = ['PK', 'LSC', 'HSC', 'LP', 'HP', 'BP', 'NO', 'AP'];
const ICON = {
  PK: '<svg width="22" height="16" viewBox="0 0 24 16"><path d="M2 14H7C10 14 10 3 12 3S14 14 17 14H22"/></svg>',
  LSC: '<svg width="22" height="16" viewBox="0 0 24 16"><path d="M2 4H7C11 4 11 13 16 13H22"/></svg>',
  HSC: '<svg width="22" height="16" viewBox="0 0 24 16"><path d="M2 13H8C13 13 13 4 17 4H22"/></svg>'
};
const fmtF = f => f >= 1000 ? (+(f / 1000).toFixed(2)) + ' kHz' : (f < 100 ? Math.round(f * 10) / 10 : Math.round(f)) + ' Hz';
const parseNum = s => { s = String(s).trim().toLowerCase().replace(/hz|db|%/g, '').trim(); let m = 1; if (s.endsWith('k')) { m = 1000; s = s.slice(0, -1); } const v = parseFloat(s); return isFinite(v) ? v * m : NaN; };
function toast(m) { const t = $('#toast'); t.textContent = m; t.classList.add('show'); clearTimeout(t._t); t._t = setTimeout(() => t.classList.remove('show'), 2600); }
const hzNum = f => String(f < 100 ? +(+f).toFixed(1) : Math.round(f));
// wrap <input data-unit="dB"> in a box with the unit shown beside it (the unit text is not editable)
function decorateNums(root) {
  root.querySelectorAll('input[data-unit]').forEach(i => {
    if (i.parentElement.classList.contains('fld')) return;
    const w = document.createElement('span'); w.className = 'fld'; i.replaceWith(w); w.append(i);
    const u = document.createElement('span'); u.className = 'u'; u.textContent = i.dataset.unit; w.append(u);
  });
}
const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));

function modal({ title, html = '', buttons = [{ label: 'OK', primary: true, value: true }], input, wide }) {
  return new Promise(res => {
    const o = document.createElement('div'); o.className = 'ovl';
    o.innerHTML = `<div class="mdl${wide ? ' wide' : ''}"><h3></h3><div class="body">${html}</div>${input !== undefined ? '<input type="text">' : ''}<div class="btns"></div></div>`;
    o.querySelector('h3').textContent = title;
    const inp = o.querySelector('.mdl>input');
    if (inp) { inp.value = input; setTimeout(() => { inp.focus(); inp.select(); }, 30); }
    const done = v => { o.remove(); res(v); };
    buttons.forEach(b => {
      const el = document.createElement('button'); el.textContent = b.label; if (b.primary) el.className = 'pri';
      el.onclick = () => done(inp && b.value === true ? inp.value : b.value); o.querySelector('.btns').append(el);
    });
    o.addEventListener('mousedown', e => { if (e.target === o) done(inp ? null : false); });
    if (inp) inp.addEventListener('keydown', e => { if (e.key === 'Enter') done(inp.value); if (e.key === 'Escape') done(null); });
    $('#modalRoot').append(o);
    o.close = done; o.querySelector('.mdl').closeModal = done;
  });
}

/* ================= filters ================= */
let FS = 48000; // reference rate for display (GraphWorks also uses 48k reference)
function coefs(b) {
  const w = 2 * Math.PI * b.f / FS, c = Math.cos(w), s = Math.sin(w), Q = Math.max(b.q, 0.05), al = s / (2 * Q);
  const A = Math.pow(10, (HASGAIN(b.t) ? b.g : 0) / 40), sq = 2 * Math.sqrt(A) * al;
  switch (b.t) {
    case 'PK': return [1 + al * A, -2 * c, 1 - al * A, 1 + al / A, -2 * c, 1 - al / A];
    case 'LSC': return [A * ((A + 1) - (A - 1) * c + sq), 2 * A * ((A - 1) - (A + 1) * c), A * ((A + 1) - (A - 1) * c - sq), (A + 1) + (A - 1) * c + sq, -2 * ((A - 1) + (A + 1) * c), (A + 1) + (A - 1) * c - sq];
    case 'HSC': return [A * ((A + 1) + (A - 1) * c + sq), -2 * A * ((A - 1) + (A + 1) * c), A * ((A + 1) + (A - 1) * c - sq), (A + 1) - (A - 1) * c + sq, 2 * ((A - 1) - (A + 1) * c), (A + 1) - (A - 1) * c - sq];
    case 'LP': return [(1 - c) / 2, 1 - c, (1 - c) / 2, 1 + al, -2 * c, 1 - al];
    case 'HP': return [(1 + c) / 2, -(1 + c), (1 + c) / 2, 1 + al, -2 * c, 1 - al];
    case 'BP': return [al, 0, -al, 1 + al, -2 * c, 1 - al];
    case 'NO': return [1, -2 * c, 1, 1 + al, -2 * c, 1 - al];
    case 'AP': return [1 - al, -2 * c, 1 + al, 1 + al, -2 * c, 1 - al];
  }
  return [1, 0, 0, 1, 0, 0];
}
function magW(co, f, fs) {
  const w = 2 * Math.PI * f / fs, c1 = Math.cos(w), c2 = Math.cos(2 * w), [b0, b1, b2, a0, a1, a2] = co;
  const n = b0 * b0 + b1 * b1 + b2 * b2 + 2 * (b0 * b1 + b1 * b2) * c1 + 2 * b0 * b2 * c2;
  const d = a0 * a0 + a1 * a1 + a2 * a2 + 2 * (a0 * a1 + a1 * a2) * c1 + 2 * a0 * a2 * c2;
  return 10 * Math.log10(Math.max(n / d, 1e-20));
}
const mag = (co, f) => magW(co, f, FS);
const NG = 480, GRID = Array.from({ length: NG }, (_, i) => 20 * Math.pow(1000, i / (NG - 1)));
const PPO = (NG - 1) / Math.log2(1000);
function bandCurve(b) { const co = coefs(b); return GRID.map(f => mag(co, f)); }
function sumCurve(bands) {
  const out = new Float64Array(NG);
  bands.forEach(b => { if (!b.on) return; if (b.t === 'TILT') { for (let i = 0; i < NG; i++) out[i] += b.slope * Math.log2(GRID[i] / 633); return; } const co = coefs(b); for (let i = 0; i < NG; i++) out[i] += mag(co, GRID[i]); });
  return out;
}
function interp(pts, f) {
  if (f <= pts[0][0]) return pts[0][1]; if (f >= pts[pts.length - 1][0]) return pts[pts.length - 1][1];
  let lo = 0, hi = pts.length - 1; while (hi - lo > 1) { const m = (lo + hi) >> 1; if (pts[m][0] <= f) lo = m; else hi = m; }
  const t = Math.log(f / pts[lo][0]) / Math.log(pts[hi][0] / pts[lo][0]); return pts[lo][1] + t * (pts[hi][1] - pts[lo][1]);
}
function smooth(arr, N) {
  if (!N) return Float64Array.from(arr);
  const h = Math.max(0, Math.round(PPO / N / 2)), pre = new Float64Array(arr.length + 1);
  for (let i = 0; i < arr.length; i++) pre[i + 1] = pre[i] + arr[i];
  return Float64Array.from(arr, (_, i) => { const a = Math.max(0, i - h), b = Math.min(arr.length - 1, i + h); return (pre[b + 1] - pre[a]) / (b - a + 1); });
}
function normalize1k(arr) {
  let s = 0, n = 0; GRID.forEach((f, i) => { if (f > 900 && f < 1100) { s += arr[i]; n++; } });
  const o = s / n; return Float64Array.from(arr, v => v - o);
}
function parseFR(text) {
  const pts = [];
  text.split(/\r?\n/).forEach(l => {
    const p = l.trim().split(/[\s,;]+/).map(Number);
    if (p.length >= 2 && p[0] > 0 && isFinite(p[0]) && isFinite(p[1])) pts.push([p[0], p[1]]);
  });
  pts.sort((a, b) => a[0] - b[0]); return pts;
}
const gridFromPts = pts => normalize1k(Float64Array.from(GRID, f => interp(pts, f)));
// roughness above 1 kHz after removing a 1/6-oct trend: tiny values mean the file is already smoothed
function roughness(arr) { const sm = smooth(arr, 6); let s = 0, n = 0; GRID.forEach((f, i) => { if (f > 1000 && f < 10000) { s += (arr[i] - sm[i]) ** 2; n++; } }); return Math.sqrt(s / n); }


/* ================= squig.link-style loudness normalisation (ISO 226 phon model) ================= */
const ISO226 = { f: [20,25,31.5,40,50,63,80,100,125,160,200,250,315,400,500,630,800,1000,1250,1600,2000,2500,3150,4000,5000,6300,8000,10000,12500], a_f: [0.635,0.602,0.569,0.537,0.509,0.482,0.456,0.433,0.412,0.391,0.373,0.357,0.343,0.33,0.32,0.311,0.303,0.3,0.295,0.292,0.29,0.29,0.289,0.289,0.289,0.293,0.303,0.323,0.354], L_U: [-31.5,-27.2,-23.1,-19.3,-16.1,-13.1,-10.4,-8.2,-6.3,-4.6,-3.2,-2.1,-1.2,-0.5,0,0.4,0.5,0,-2.7,-4.2,-1.2,1.4,2.3,1,-2.3,-7.2,-11.2,-10.9,-3.5], T_f: [78.1,68.7,59.5,51.1,44,37.5,31.5,26.5,22.1,17.9,14.4,11.4,8.4,5.8,3.8,2.1,1,0.8,1.9,0.5,-1.5,-3.1,-4,-3.8,-1.8,2.5,6.8,9.8,14.4] };
const FREE_FIELD = [-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-13,-12.999,-12.999,-12.998,-12.997,-12.996,-12.994,-12.993,-12.991,-12.989,-12.987,-12.984,-12.982,-12.979,-12.977,-12.974,-12.972,-12.966,-12.958,-12.95,-12.939,-12.928,-12.917,-12.903,-12.891,-12.876,-12.865,-12.845,-12.837,-12.813,-12.8,-12.781,-12.773,-12.763,-12.753,-12.731,-12.728,-12.716,-12.704,-12.692,-12.681,-12.664,-12.652,-12.639,-12.625,-12.612,-12.599,-12.585,-12.572,-12.559,-12.546,-12.532,-12.519,-12.506,-12.494,-12.481,-12.468,-12.456,-12.443,-12.431,-12.419,-12.407,-12.396,-12.384,-12.373,-12.36,-12.348,-12.336,-12.324,-12.316,-12.3,-12.292,-12.277,-12.265,-12.253,-12.241,-12.229,-12.213,-12.201,-12.185,-12.172,-12.155,-12.137,-12.119,-12.105,-12.087,-12.073,-12.055,-12.037,-12.013,-11.99,-11.967,-11.943,-11.925,-11.91,-11.891,-11.873,-11.85,-11.828,-11.806,-11.784,-11.761,-11.739,-11.716,-11.693,-11.669,-11.646,-11.622,-11.598,-11.563,-11.538,-11.498,-11.472,-11.438,-11.403,-11.368,-11.326,-11.29,-11.254,-11.212,-11.175,-11.145,-11.102,-11.065,-11.023,-10.981,-10.95,-10.908,-10.872,-10.824,-10.781,-10.739,-10.692,-10.645,-10.605,-10.565,-10.521,-10.466,-10.413,-10.362,-10.312,-10.273,-10.24,-10.208,-10.174,-10.139,-10.107,-10.076,-10.045,-10.016,-9.987,-9.958,-9.93,-9.902,-9.874,-9.846,-9.818,-9.784,-9.747,-9.708,-9.672,-9.633,-9.588,-9.543,-9.5,-9.456,-9.407,-9.368,-9.309,-9.261,-9.207,-9.152,-9.1,-9.047,-8.989,-8.929,-8.872,-8.798,-8.722,-8.65,-8.565,-8.485,-8.404,-8.316,-8.237,-8.136,-8.067,-7.939,-7.892,-7.738,-7.654,-7.527,-7.473,-7.386,-7.3,-7.096,-7.066,-6.948,-6.828,-6.707,-6.585,-6.398,-6.272,-6.112,-5.949,-5.784,-5.616,-5.446,-5.271,-5.083,-4.89,-4.694,-4.496,-4.295,-4.091,-3.885,-3.678,-3.468,-3.258,-3.046,-2.832,-2.618,-2.403,-2.188,-1.965,-1.66,-1.351,-1.045,-0.743,-0.545,-0.157,0.032,0.4,0.665,0.92,1.165,1.398,1.691,1.897,2.151,2.317,2.472,2.597,2.703,2.77,2.845,2.891,2.937,2.969,2.989,2.989,2.97,2.933,2.891,2.854,2.795,2.723,2.602,2.466,2.321,2.168,2.009,1.845,1.676,1.504,1.329,1.153,0.976,0.798,0.55,0.375,0.098,-0.068,-0.244,-0.413,-0.578,-0.764,-0.919,-1.069,-1.239,-1.379,-1.493,-1.647,-1.773,-1.916,-2.051,-2.144,-2.269,-2.371,-2.493,-2.593,-2.688,-2.79,-2.885,-2.964,-3.037,-3.115,-3.205,-3.286,-3.359,-3.423,-3.469,-3.506,-3.539,-3.566,-3.56,-3.544,-3.525,-3.504,-3.483,-3.462,-3.442,-3.425,-3.41,-3.399,-3.392,-3.391,-3.396,-3.411,-3.438,-3.483,-3.592,-3.732,-3.882,-4.029,-4.182,-4.355,-4.491,-4.702,-4.873,-5.062,-5.253,-5.431,-5.609,-5.802,-5.994,-6.168,-6.368,-6.563,-6.743,-6.947,-7.136,-7.322,-7.519,-7.69,-7.905,-8.048,-8.304,-8.396,-8.69,-8.846,-9.075,-9.174,-9.342,-9.51,-9.89,-9.943,-10.152,-10.354,-10.551,-10.741,-11.014,-11.188,-11.396,-11.593,-11.779,-11.954,-12.118,-12.266,-12.366,-12.45,-12.523,-12.588,-12.645,-12.694,-12.738,-12.777,-12.811,-12.841,-12.867,-12.892,-12.914,-12.934,-12.954];
let PHON_PAR = null;
function phonParams() {
  if (PHON_PAR) return PHON_PAR; const par = []; let i = 0, p = ISO226;
  GRID.forEach(f => {
    if (f >= p.f[i]) i++;
    const i0 = Math.max(0, i - 1), i1 = Math.min(i, p.f.length - 1); let g;
    if (i0 === i1) g = n => p[n][i0]; else { const l = (Math.log(f) - Math.log(p.f[i0])) / (Math.log(p.f[i1]) - Math.log(p.f[i0])); g = n => p[n][i0] + l * (p[n][i1] - p[n][i0]); }
    const a = g("a_f"), m = a * (Math.log10(4) - 10 + g("L_U") / 10), k = 0.005076 / Math.pow(10, m) - Math.pow(10, a * g("T_f") / 10), c = Math.pow(10, 9.4 + 4 * m) / GRID.length;
    const ffi = Math.max(0, Math.min(479, Math.floor(0.5 + 48 * Math.log2(f / 19.4806))));
    par.push({ a, k, c, ff: FREE_FIELD[ffi] });
  });
  return (PHON_PAR = par);
}
// offset (dB) to add to a curve so its total loudness equals the target phon value: a port of squig.link's find_offset()
function phonOffset(fr, target) {
  const par = phonParams(), l10 = Math.log(10) / 10; let x = 0, dx, it = 0;
  const step = o => { let v = 0, d = 0; par.forEach((p, i) => { const v0 = Math.exp(l10 * (fr[i] + o - p.ff)); let ds = l10 * v0; const v1 = p.k + Math.pow(v0, p.a); ds *= p.a * Math.pow(v0, p.a - 1); v += p.c * Math.pow(v1, 4); ds *= p.c * 4 * Math.pow(v1, 3); d += ds; }); return (Math.log(v) - target * l10) * (v / d); };
  do { dx = step(x); x -= dx; } while (Math.abs(dx) > 0.01 && ++it < 80);
  return x;
}

/* ================= loudness weighting (for A/B matching) ================= */
const WEIGHTS = {
  none: () => 0,
  A: f => { const f2 = f * f, ra = (12194 ** 2 * f2 * f2) / ((f2 + 20.6 ** 2) * Math.sqrt((f2 + 107.7 ** 2) * (f2 + 737.9 ** 2)) * (f2 + 12194 ** 2)); return 20 * Math.log10(ra) + 2.0; },
  K: f => magW([1.53512485958697, -2.69169618940638, 1.19839281085285, 1, -1.69065929318241, 0.73248077421585], f, 48000) + magW([1, -2, 1, 1, -1.99004745483398, 0.99007225036621], f, 48000)
};
// level (dB) of a response curve under a weighting, assuming pink-noise-like (equal energy per octave) programme
function weightedLevel(curve, kind) {
  const W = WEIGHTS[kind] || WEIGHTS.none; let num = 0, den = 0;
  for (let i = 0; i < NG; i++) { const w = Math.pow(10, W(GRID[i]) / 10); num += w * Math.pow(10, curve[i] / 10); den += w; }
  return 10 * Math.log10(num / den);
}

/* ================= WAV impulse responses ================= */
function parseWav(buf) { // ArrayBuffer -> {rate, ch:[Float32Array,...]}
  const v = new DataView(buf); const tag = o => String.fromCharCode(v.getUint8(o), v.getUint8(o + 1), v.getUint8(o + 2), v.getUint8(o + 3));
  if (tag(0) !== 'RIFF' || tag(8) !== 'WAVE') throw new Error('Not a WAV file');
  let o = 12, fmt = null, data = null;
  while (o + 8 <= v.byteLength) {
    const id = tag(o), sz = v.getUint32(o + 4, true);
    if (id === 'fmt ') { fmt = { tag: v.getUint16(o + 8, true), ch: v.getUint16(o + 10, true), rate: v.getUint32(o + 12, true), bits: v.getUint16(o + 22, true) }; if (fmt.tag === 0xFFFE && sz >= 40) fmt.tag = v.getUint16(o + 32, true); } // extensible: the real format is the first 2 bytes of the SubFormat GUID
    if (id === 'data') { data = [o + 8, Math.min(sz, v.byteLength - o - 8)]; break; }
    o += 8 + sz + (sz & 1);
  }
  if (!fmt || !data) throw new Error('Unsupported WAV');
  if (fmt.tag === 0xFFFE) fmt.tag = fmt.bits === 64 ? 3 : 1; // extensible without a readable SubFormat: assume PCM
  if ((fmt.tag !== 1 && fmt.tag !== 3) || !fmt.ch || ![8, 16, 24, 32, 64].includes(fmt.bits) || (fmt.tag === 3 && fmt.bits < 32) || (fmt.tag === 1 && fmt.bits > 32)) throw new Error('Unsupported WAV format');
  const bytes = fmt.bits / 8, n = Math.floor(data[1] / bytes / fmt.ch), ch = Array.from({ length: fmt.ch }, () => new Float32Array(n));
  for (let i = 0; i < n; i++) for (let c = 0; c < fmt.ch; c++) {
    const p = data[0] + (i * fmt.ch + c) * bytes; let x;
    if (fmt.tag === 3) x = fmt.bits === 64 ? v.getFloat64(p, true) : v.getFloat32(p, true);
    else if (fmt.bits === 8) x = (v.getUint8(p) - 128) / 128;
    else if (fmt.bits === 16) x = v.getInt16(p, true) / 32768;
    else if (fmt.bits === 24) { x = (v.getUint8(p) | v.getUint8(p + 1) << 8 | v.getInt8(p + 2) << 16) / 8388608; }
    else x = v.getInt32(p, true) / 2147483648;
    ch[c][i] = x;
  }
  return { rate: fmt.rate, ch };
}
function irResponse(h, rate) { // magnitude (dB) of an impulse response on GRID
  const N = Math.min(h.length, 131072), out = new Float64Array(NG);
  for (let k = 0; k < NG; k++) {
    const w = 2 * Math.PI * GRID[k] / rate, cr = Math.cos(w), ci = -Math.sin(w); let zr = 1, zi = 0, sr = 0, si = 0;
    for (let n = 0; n < N; n++) { const x = h[n]; sr += x * zr; si += x * zi; const t = zr * cr - zi * ci; zi = zr * ci + zi * cr; zr = t; if ((n & 4095) === 4095) { const m = Math.hypot(zr, zi); zr /= m; zi /= m; } }
    out[k] = 20 * Math.log10(Math.max(Math.hypot(sr, si), 1e-9));
  }
  return out;
}

/* ================= auto-match (target fitting) ================= */
// meas/target: Float64Array on GRID. existing: bands kept as a baseline. Returns new bands.
function fitBands(meas, target, existing, N, useShelf, range, strength) {
  const str = strength == null ? 1 : strength; // 0..1: how much of the gap to the target should be corrected
  const rlo = (range && range[0]) || 20, rhi = (range && range[1]) || 20000, inR = f => f >= rlo && f <= rhi;
  const w = GRID.map(f => (!inR(f) ? 1 : f < 40 ? .5 : f < 6000 ? 1 : f < 10000 ? .5 : .15));
  const base = sumCurve(existing), m = smooth(meas, 6);
  const err0 = Float64Array.from(GRID, (_, i) => inR(GRID[i]) ? str * (target[i] - m[i]) - base[i] : 0); // outside the range the EQ should stay flat
  const bands = [], curves = [], mk = b => Float64Array.from(bandCurve(b));
  const total = () => { const t = new Float64Array(NG); curves.forEach(c => { for (let i = 0; i < NG; i++) t[i] += c[i]; }); return t; };
  const cost = t => { let s = 0; for (let i = 0; i < NG; i++) { const e = err0[i] - t[i]; s += w[i] * e * e; } return s; };
  const add = b => { bands.push(b); curves.push(mk(b)); };
  const startCost = cost(new Float64Array(NG));
  if (useShelf && N > 1) {
    let s = 0, n = 0; GRID.forEach((f, i) => { if (f < 150 && inR(f)) { s += err0[i]; n++; } }); const mm = n ? s / n : 0;
    if (n && Math.abs(mm) > 1.5) add({ on: true, t: 'LSC', f: 105, g: clamp(Math.round(mm * 10) / 10, -12, 12), q: .7, lock: false });
  }
  while (bands.length < N) {
    const t = total(); let bi = -1, bv = 0;
    for (let i = 0; i < NG; i++) { if (GRID[i] < Math.max(30, rlo)) continue; if (GRID[i] > Math.min(12000, rhi)) break; const e = (err0[i] - t[i]) * w[i]; if (Math.abs(e) > Math.abs(bv)) { bv = e; bi = i; } }
    if (bi < 0 || Math.abs(bv) < 0.4) break;
    const e0 = err0[bi] - t[bi]; let lo = bi, hi = bi;
    while (lo > 0 && Math.sign(err0[lo] - t[lo]) === Math.sign(e0) && Math.abs(err0[lo] - t[lo]) > Math.abs(e0) / 2) lo--;
    while (hi < NG - 1 && Math.sign(err0[hi] - t[hi]) === Math.sign(e0) && Math.abs(err0[hi] - t[hi]) > Math.abs(e0) / 2) hi++;
    const oct = Math.max(0.15, (hi - lo) / PPO), q = clamp(1 / (2 * Math.sinh(Math.LN2 / 2 * oct)), 0.5, 4);
    add({ on: true, t: 'PK', f: GRID[bi], g: clamp(Math.round(e0 * 0.9 * 10) / 10, -12, 12), q: Math.round(q * 100) / 100, lock: false });
  }
  let sum = total(), cur = cost(sum);
  const lim = b => b.t === 'PK' ? [0.5, 4] : [0.3, 1.2];
  for (let pass = 0; pass < 40; pass++) {
    const sc = 1 - pass / 50; let improved = false;
    bands.forEach((b, k) => {
      [['f', 1 + .08 * sc], ['f', 1 / (1 + .08 * sc)], ['g', .4 * sc, 1], ['g', -.4 * sc, 1], ['q', 1 + .15 * sc], ['q', 1 / (1 + .15 * sc)]].forEach(([p, v, plus]) => {
        const nb = { ...b }; nb[p] = plus ? b[p] + v : b[p] * v;
        if (p === 'f') nb.f = clamp(nb.f, b.t === 'PK' ? Math.max(30, rlo) : 20, Math.min(16000, rhi)); if (p === 'g') nb.g = clamp(nb.g, -12, 12); if (p === 'q') nb.q = clamp(nb.q, lim(b)[0], lim(b)[1]);
        const c = mk(nb), t2 = new Float64Array(NG); for (let i = 0; i < NG; i++) t2[i] = sum[i] - curves[k][i] + c[i];
        const cc = cost(t2); if (cc < cur - 1e-6) { cur = cc; sum = t2; curves[k] = c; bands[k] = nb; Object.assign(b, nb); improved = true; }
      });
    });
    if (!improved && pass > 10) break;
  }
  const norm = GRID.reduce((a, _, i) => a + w[i], 0);
  return { bands: bands.map(b => ({ ...b, f: Math.round(b.f * 10) / 10, g: Math.round(b.g * 10) / 10, q: Math.round(b.q * 100) / 100 })), before: Math.sqrt(startCost / norm), after: Math.sqrt(cur / norm) };
}
