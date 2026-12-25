'use strict';
/* ================= shared helpers ================= */
const $ = s => document.querySelector(s);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const clone = o => JSON.parse(JSON.stringify(o));
const api = window.apo || { // stub so the UI also runs in a plain browser (bridge.js provides the real one)
  status: async () => ({ dir: '(not in app)', exists: false, writable: false, included: false }),
  write: async () => ({ ok: false, error: 'Not running inside the desktop app' }),
  connect: async () => ({ ok: false }), disconnect: async () => ({ ok: false }), chooseDir: async () => ({}),
  openFile: async () => null, loadIR: async () => null, saveFile: async () => false, setZoom: f => { document.body.style.zoom = f; }, version: async () => 'dev', systemAccent: async () => '#0078d4', onAccent() {},
  fetchText: async () => ({ ok: false, error: 'Not running inside the desktop app' }), onTray: () => {}, trayState: () => {},
  storeSet: () => {}, storeClear: async () => {}, win: null
};
// settings, presets and the session: JSON files kept by the desktop app (handed to the page before it starts),
// or localStorage when the interface runs in a plain browser
const store = {
  data: window.__SCULPT_STORE__ || null,
  get(k) { if (this.data) return this.data[k] === undefined ? null : this.data[k]; try { return JSON.parse(localStorage['sculpt.' + k]); } catch { return null; } },
  set(k, v) { if (this.data) { this.data[k] = v; api.storeSet(k, v); } else try { localStorage['sculpt.' + k] = JSON.stringify(v); } catch {} },
  async clear() { if (this.data) { this.data = {}; await api.storeClear(); } else localStorage.clear(); }
};
const COLORS = ['#f0f0f2', '#c8c8cd', '#a4a4ab', '#8a8a92', '#dcdce0', '#b4b4ba', '#989aa0', '#7c7c84', '#d2d2d6', '#a0a0a6'];
// measurement curves: one restrained series so left/right and several headphones stay easy to tell apart
// (bone, steel blue, sand, sage, mauve, stone); each has a darker partner for the light theme
// Measurement colour schemes. Rules: no neutrals (bone/white/grey belong to the result line and the target), no reds
// (red is the EQ curve), the first two colours (left and right) sit on opposite hues at similar brightness, and every
// colour has a tuned partner for the light theme. Each entry is [dark theme, light theme].
const CSCHEMES = {
  steel: { name: 'Steel and amber', hint: 'Default: cool blue left, warm amber right', c: [['#7fa6c2', '#3d6f93'], ['#e0a656', '#9a5f0e'], ['#6cc2ae', '#2b7a68'], ['#a993dc', '#6750a6'], ['#a3c46f', '#567a24'], ['#8fc7e8', '#2f6f99']] },
  teal: { name: 'Teal and violet', hint: 'Green-blue left, violet right', c: [['#6cc2ae', '#2b7a68'], ['#a993dc', '#6750a6'], ['#e0a656', '#9a5f0e'], ['#7fa6c2', '#3d6f93'], ['#a3c46f', '#567a24'], ['#d8c66a', '#7d6e12']] },
  green: { name: 'Green and blue', hint: 'Leaf green left, blue right', c: [['#8cc66b', '#3f7a24'], ['#6f9be6', '#2c58a8'], ['#e0a656', '#9a5f0e'], ['#a993dc', '#6750a6'], ['#6cc2ae', '#2b7a68'], ['#d8c66a', '#7d6e12']] },
  safe: { name: 'Colour-blind safe', hint: 'Okabe-Ito colours, told apart with any colour vision', c: [['#56b4e9', '#1f6fa3'], ['#e69f00', '#9a6500'], ['#3fbf96', '#007a5e'], ['#cc79a7', '#94456f'], ['#f0e442', '#7a7000'], ['#4a8fd4', '#0b5aa2']] }
};
const MCOLORS = CSCHEMES.steel.c.map(x => x[0]);
const MCOLORS_LIGHT = {}; Object.values(CSCHEMES).forEach(sc => sc.c.forEach(([d, l]) => { MCOLORS_LIGHT[d] = l; }));
const SCHEME_COLORS = new Set(Object.keys(MCOLORS_LIGHT));
const ic = (name, cls) => `<svg class="ic${cls ? ' ' + cls : ''}" aria-hidden="true"><use href="#i-${name}"/></svg>`;
const HASGAIN = t => t === 'PK' || t === 'LSC' || t === 'HSC';
const TYPES = ['PK', 'LSC', 'HSC', 'LP', 'HP', 'BP', 'NO', 'AP'];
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

let _mid = 0;
function modal({ title, html = '', buttons = [{ label: 'OK', primary: true, value: true }], input, wide, sticky }) {
  return new Promise(res => {
    const o = document.createElement('div'); o.className = 'ovl'; const hid = 'mdlh' + (++_mid), back = document.activeElement;
    o.innerHTML = `<div class="mdl${wide ? ' wide' : ''}" role="dialog" aria-modal="true" aria-labelledby="${hid}"><h3 id="${hid}"></h3><div class="body">${html}</div>${input !== undefined ? '<input type="text">' : ''}<div class="btns"></div></div>`;
    o.querySelector('h3').textContent = title;
    const inp = o.querySelector('.mdl>input');
    if (inp) { inp.value = input; setTimeout(() => { inp.focus(); inp.select(); }, 30); }
    const done = v => { o.remove(); res(v); if (back && back.focus && document.contains(back)) back.focus(); };
    o.sticky = !!sticky; // sticky dialogs (with work in progress) ignore clicks on the backdrop
    buttons.forEach(b => {
      const el = document.createElement('button'); el.textContent = b.label; if (b.primary) el.className = 'pri';
      // through o.close, so a dialog can ask before closing
      el.onclick = () => o.close(inp && b.value === true ? inp.value : b.value);
      o.querySelector('.btns').append(el);
    });
    o.addEventListener('mousedown', e => { if (e.target === o && !o.sticky) done(inp ? null : false); });
    if (inp) inp.addEventListener('keydown', e => { if (e.key === 'Enter') done(inp.value); });
    // keep Tab inside the dialog
    o.addEventListener('keydown', e => { if (e.key !== 'Tab') return; const f = [...o.querySelectorAll('button,input,select,textarea,[tabindex]:not([tabindex="-1"])')].filter(x => !x.disabled && x.offsetParent); if (!f.length) return; const a = f[0], z = f[f.length - 1]; if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus(); } else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus(); } });
    $('#modalRoot').append(o);
    o.close = done; o.querySelector('.mdl').closeModal = done;
    if (!inp) setTimeout(() => { const f = o.querySelector('.btns .pri') || o.querySelector('.btns button'); if (f) f.focus(); }, 30);
  });
}
// a small drop-down menu under `anchor`: items are [label, hint, action]
function popMenu(anchor, items) {
  document.querySelectorAll('.pmenu').forEach(m => m.remove());
  const m = document.createElement('div'); m.className = 'pmenu'; const r = anchor.getBoundingClientRect();
  m.style.left = r.left + 'px'; m.style.top = (r.bottom + 4) + 'px';
  items.forEach(([label, hint, fn]) => { const b = document.createElement('button'); b.innerHTML = `<b>${esc(label)}</b>${hint ? '<span>' + esc(hint) + '</span>' : ''}`; b.onclick = () => { m.remove(); fn(); }; m.append(b); });
  document.body.append(m);
  setTimeout(() => document.addEventListener('pointerdown', function off(e) { if (!m.contains(e.target)) { m.remove(); document.removeEventListener('pointerdown', off, true); } }, true));
}
// Escape closes the top dialog, like Cancel
document.addEventListener('keydown', e => { if (e.key !== 'Escape') return; document.querySelectorAll('.pmenu').forEach(m => m.remove()); const top = $('#modalRoot').lastElementChild; if (top && top.close) { e.preventDefault(); e.stopImmediatePropagation(); if (top.onEscape) top.onEscape(); else top.close(top.querySelector('.mdl>input') ? null : false); } }, true);

/* ================= DSP: the Rust core (crates/dsp), compiled to WebAssembly ================= */
// dsp_wasm.js (generated by scripts/build-wasm.mjs) defines SCULPT_WASM_B64. The module is small, so it is
// compiled synchronously and every call below is an ordinary, synchronous function call.
const WASM = (() => {
  const bin = atob(SCULPT_WASM_B64), bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return new WebAssembly.Instance(new WebAssembly.Module(bytes), {}).exports;
})();
const _enc = new TextEncoder(), _dec = new TextDecoder();
const _f64 = (p, n) => new Float64Array(WASM.memory.buffer, p, n); // views are re-made after every call: memory may grow
function _putF(a) { const p = WASM.f64_in(a.length); _f64(p, a.length).set(a); }
const _outF = n => new Float64Array(_f64(WASM.out_f64_ptr(), n)); // a copy, owned by JavaScript
function _putS(s) { const b = _enc.encode(s), p = WASM.str_in(b.length); new Uint8Array(WASM.memory.buffer, p, b.length).set(b); return b.length; }
const _outS = n => _dec.decode(new Uint8Array(WASM.memory.buffer, WASM.out_str_ptr(), n));
const _TCODE = { PK: 0, LSC: 1, HSC: 2, LP: 3, HP: 4, BP: 5, NO: 6, AP: 7, TILT: 8 };
function _putBands(bands) { const a = new Float64Array(bands.length * 6); bands.forEach((b, i) => a.set([_TCODE[b.t] ?? 0, b.on ? 1 : 0, +b.f || 0, +b.g || 0, +b.q || 0, +b.slope || 0], i * 6)); _putF(a); }

const NG = 480;
const GRID = Array.from(_outF(WASM.dsp_grid())); // log-spaced 20 Hz – 20 kHz
const PPO = (NG - 1) / Math.log2(1000);
function sumCurve(bands) { _putBands(bands); return _outF(WASM.dsp_sum_curve(bands.length)); }
function bandCurve(b) { _putBands([b]); return _outF(WASM.dsp_band_curve()); }
function smooth(arr, n) { _putF(arr); return _outF(WASM.dsp_smooth(arr.length, n || 0)); }
function normalize1k(arr) { _putF(arr); return _outF(WASM.dsp_normalize_1k(arr.length)); }
function ampAvg(cs) { if (cs.length === 1) return cs[0]; const a = new Float64Array(cs.length * NG); cs.forEach((c, i) => a.set(c, i * NG)); _putF(a); return _outF(WASM.dsp_amp_avg(cs.length)); }
function parseFR(text) { const f = _outF(WASM.dsp_parse_fr(_putS(text))), pts = []; for (let i = 0; i < f.length; i += 2) pts.push([f[i], f[i + 1]]); return pts; }
function _ptsGrid(pts, norm) { const a = new Float64Array(pts.length * 2); pts.forEach((p, i) => { a[i * 2] = p[0]; a[i * 2 + 1] = p[1]; }); _putF(a); return _outF(WASM.dsp_grid_from_pts(pts.length, norm)); }
const gridFromPts = pts => _ptsGrid(pts, 1); // resampled onto GRID and set to 0 dB at 1 kHz (how measurements are kept)
const gridRaw = pts => _ptsGrid(pts, 0); // resampled, not normalised
function roughness(arr) { _putF(arr); return WASM.dsp_roughness(arr.length); }
// offset (dB) that brings a curve's total loudness to `target` phon (squig.link's ISO 226 model)
function phonOffset(fr, target) { _putF(fr); return WASM.dsp_phon_offset(fr.length, target); }
const _WCODE = { none: 0, A: 1, K: 2 };
// level (dB) of a response heard through a weighting, for music with the IEC 60268-1 programme spectrum (or pink noise)
function weightedLevel(curve, kind, programme) { _putF(curve); return WASM.dsp_weighted_level(curve.length, _WCODE[kind] ?? 2, programme === 'pink' ? 0 : 1); }
const equalLoudness = (f, phon) => WASM.dsp_equal_loudness(f, phon); // ISO 226:2003 contour, dB SPL
function parseConfig(text) { return JSON.parse(_outS(WASM.dsp_parse_config(_putS(text)))); }
function filterLines(bands) { return bands.length ? _outS(WASM.dsp_filter_lines(_putS(JSON.stringify(bands)))).split('\n') : []; }
function graphicEq(curve, pre) { _putF(curve); return _outS(WASM.dsp_graphic_eq(pre)); }
// meas/target on GRID; existing bands are kept as a baseline. Returns { bands, before, after }.
function fitBands(meas, target, existing, n, shelf, range, strength) {
  const arg = { meas: Array.from(meas), target: Array.from(target), existing, opts: { n, shelf: !!shelf, lo: (range && range[0]) || 20, hi: (range && range[1]) || 20000, strength: strength == null ? 1 : strength } };
  const r = JSON.parse(_outS(WASM.dsp_fit_bands(_putS(JSON.stringify(arg)))));
  if (r.error) throw new Error(r.error);
  r.bands.forEach(b => { delete b.slope; }); return r;
}
