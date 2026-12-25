'use strict';
/* ================= state ================= */
// theme-aware tint: the greys are inverted on the light theme so they keep their contrast
const tc = c => { if (!document.body.classList.contains('light')) return c; const n = parseInt(c.slice(1, 7), 16); if (Math.max(n >> 16, (n >> 8) & 255, n & 255) - Math.min(n >> 16, (n >> 8) & 255, n & 255) > 24) return c; /* only invert greys */ return 'rgb(' + (255 - (n >> 16)) + ',' + (255 - ((n >> 8) & 255)) + ',' + (255 - (n & 255)) + ')'; };
const bc = i => tc(COLORS[i % COLORS.length]);
const defaultBand = (f = 1000, g = 0) => ({ on: true, t: 'PK', f, g, q: 1, lock: false });
const S = {
  L: [], R: [], M: [], S: [], edit: 'linked', ms: false, sel: -1, msel: new Set(),
  trim: 0, vol: 0, autoPre: true, ahrExport: false, mute: false, bypass: false, lockEdit: false, ctl: 'dial',
  range: 20, theme: 'dark', tol: true, smooth: 12,
  tilt: { mode: 'full', amt: 0 }, contrast: 0, polarity: false, mono: false, xf: { on: false, preset: 'chumoy', fc: 700, feed: 6 },
  conv: { path: '', name: '', on: true, swap: false, resp: null },
  meas: [], target: null, ttilt: 0, flat: false, normHz: 500, normMode: 'db', normDb: 40, xr: [20, 20000], showEQ: true, showEQover: false, showResult: true, labels: true, tgtOn: true, site: null, bounds: null, matchOpt: { lo: 20, hi: 20000, n: 8, shelf: true, preserve: false, indep: false }, accent: 'white', zoom: 1, lineW: 1,
  cmp: { flat: false, match: true, weight: 'K', prog: 'iec', offset: 0 }, slot: 'A', slots: { A: null, B: null },
  closeToTray: true, trayNoticeShown: false,
  preset: '', presetHash: '', inspect: -1, test: false, abx: null, tab: 'bands', mk: { a: null, b: null, arm: null }
};
const PSNAP = ['L', 'R', 'M', 'S', 'trim', 'tilt', 'contrast', 'ms', 'xf'];
const arrKey = () => S.ms ? (S.edit === 'S' ? 'S' : 'M') : (S.edit === 'R' ? 'R' : 'L');
const act = () => S[arrKey()];
const sb = () => act()[S.sel];
const isSel = i => S.msel.has(i);
function selectOnly(i) { S.msel = new Set(i >= 0 ? [i] : []); S.sel = i; }
function toggleSel(i) { if (S.msel.has(i)) { S.msel.delete(i); S.sel = S.msel.size ? [...S.msel].pop() : -1; } else { S.msel.add(i); S.sel = i; } }
const snapObj = () => { const o = {}; PSNAP.forEach(k => o[k] = clone(S[k])); return o; };
const snap = () => JSON.stringify({ ...snapObj(), vol: S.vol });
let hist = [], redoS = [];
function pushHist() { const s = snap(); if (hist[hist.length - 1] !== s) { hist.push(s); if (hist.length > 150) hist.shift(); redoS = []; } }
function loadSnap(s) { const o = JSON.parse(s); PSNAP.forEach(k => { if (o[k] !== undefined) S[k] = o[k]; }); if (o.vol !== undefined) S.vol = o.vol; fixEdit(); selectOnly(-1); }
// keep the edit target valid for the current mode (undo/redo can switch M/S on or off)
function fixEdit() { if (S.ms) { if (S.edit !== 'M' && S.edit !== 'S') S.edit = 'M'; } else if (S.edit === 'M' || S.edit === 'S' || (S.edit === 'linked' && !sameBands(S.L, S.R))) S.edit = sameBands(S.L, S.R) ? 'linked' : 'L'; }
function undo() { if (!hist.length) return; redoS.push(snap()); loadSnap(hist.pop()); update(true); }
function redo() { if (!redoS.length) return; hist.push(snap()); loadSnap(redoS.pop()); update(true); }
function changed(full = true) { if (!S.ms && S.edit === 'linked') S.R = clone(S.L); update(full); }
const sameBands = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/* ================= tone shaping & output model ================= */
function tiltBands(t) {
  if (!t || !t.amt) return []; if (t.exact) return [{ on: true, t: 'TILT', slope: t.amt }]; const a = t.amt / 2;
  const P = { full: [120, 3300, .35], bt: [60, 6700, .7], mid: [316, 1266, .7] }[t.mode] || [120, 3300, .35]; // all pivot at ~633 Hz
  return [{ on: true, t: 'LSC', f: P[0], g: +a.toFixed(3), q: P[2] }, { on: true, t: 'HSC', f: P[1], g: +(-a).toFixed(3), q: P[2] }];
}
function effBands(src, key) {
  let b = src[key] || []; const c = src.contrast || 0;
  if (c) b = b.map(x => x.t === 'PK' ? { ...x, g: x.g * (1 + c / 100) } : x);
  return b.concat(tiltBands(src.tilt));
}
function xfBands(src) {
  if (!src.xf || !src.xf.on) return [[], []];
  const g = Math.pow(10, -src.xf.feed / 20); // cross-feed amount
  return [[{ on: true, t: 'LSC', f: src.xf.fc, g: +(20 * Math.log10(1 + g)).toFixed(2), q: .5 }], [{ on: true, t: 'LSC', f: src.xf.fc, g: +(20 * Math.log10(1 - g)).toFixed(2), q: .5 }]];
}
// the two processed channels: A=left/mid, B=right/side
function outBands(src) {
  const xf = xfBands(src), useMS = src.ms || (src.xf && src.xf.on);
  if (src.ms) return { ms: true, A: effBands(src, 'M').concat(xf[0]), B: effBands(src, 'S').concat(xf[1]) };
  if (useMS) { const e = effBands(src, 'L'); return { ms: true, A: e.concat(xf[0]), B: e.concat(xf[1]) }; }
  return { ms: false, A: effBands(src, 'L'), B: effBands(src, 'R') };
}
const maxBoost = bands => Math.max(0, ...Array.from(sumCurve(bands)));
function boostOf(src) { const o = outBands(src); return Math.max(maxBoost(o.A), maxBoost(o.B)); }
const curveOfA = src => sumCurve(outBands(src).A);
function cmpGain() {
  if (S.slot !== 'B' || !S.slots.A) return 0;
  let g = S.cmp.offset;
  if (S.cmp.match) g += weightedLevel(curveOfA(S.slots.A), S.cmp.weight, S.cmp.prog) - weightedLevel(curveOfA(S), S.cmp.weight, S.cmp.prog);
  return g;
}
const autoPreGain = () => S.autoPre ? -boostOf(S) : 0;
const finalPre = () => (S.autoPre ? autoPreGain() : S.trim) + S.vol + cmpGain();

/* ================= APO config ================= */
const fn = (n, d) => (+n).toFixed(d).replace(/\.?0+$/, '') || '0';
// filter lines (filterLines) and reading filter files (parseConfig) are in the Rust core: crates/dsp/src/apo.rs
function buildConfig(forFile = true) {
  if (forFile && S.abx) return abxConfig();
  if (forFile && S.test) return '# Sculpt EQ: connection test\nPreamp: -30 dB\n';
  if (forFile && S.earTest) return `# Sculpt EQ: EQ by ear (EQ off while matching)\nPreamp: ${(S.mute ? -120 : S.vol).toFixed(1)} dB\n`;
  if (forFile && S.bypass) return '# Sculpt EQ: bypassed\n';
  const L = ['# Sculpt EQ'];
  if (forFile && S.inspect >= 0 && act()[S.inspect]) { // inspect: listen to the band's own frequency region only
    const b = act()[S.inspect];
    return `# Sculpt EQ: inspecting band ${S.inspect + 1}\nPreamp: ${(S.vol + Math.min(0, S.trim)).toFixed(1)} dB\nFilter: ON BP Fc ${fn(b.f, 1)} Hz Q ${fn(Math.max(b.q, 0.5), 3)}\n`;
  }
  const pre = !forFile ? (S.autoPre ? (S.ahrExport ? autoPreGain() : 0) : S.trim) : (S.mute ? -120 : finalPre());
  L.push(`Preamp: ${pre.toFixed(1)} dB`);
  if (forFile) {
    if (S.conv.path && S.conv.on) { L.push('Convolution: ' + S.conv.path); if (S.conv.swap) L.push('Copy: L=R R=L'); }
    if (S.polarity) L.push('Copy: L=-1*L R=-1*R');
    if (S.mono) L.push('Copy: L=0.5*L+0.5*R R=0.5*L+0.5*R');
  }
  const o = outBands(S);
  if (o.ms) {
    L.push('Copy: L=0.5*L+0.5*R R=0.5*L+-0.5*R', 'Channel: L', ...filterLines(o.A), 'Channel: R', ...filterLines(o.B), 'Channel: all', 'Copy: L=L+R R=L+-1*R');
  } else if (sameBands(o.A, o.B)) L.push(...filterLines(o.A));
  else L.push('Channel: L', ...filterLines(o.A), 'Channel: R', ...filterLines(o.B), 'Channel: all');
  return L.join('\n') + '\n';
}
// blind test: "A" = EQ off, "B" = EQ on, both at the same loudness (the Compare weighting, IEC 60268-1 programme
// spectrum by default); "X" is one of them, picked at random
function abxConfig() {
  const ab = S.abx, show = ab.cur === 'X' ? (ab.xIsEq ? 'eq' : 'flat') : (ab.cur === 'A' ? 'flat' : 'eq');
  const sv = { bypass: S.bypass, mute: S.mute, inspect: S.inspect, test: S.test, slot: S.slot, abx: S.abx, L: S.L, R: S.R, M: S.M, S: S.S, tilt: S.tilt, contrast: S.contrast, xf: S.xf };
  S.bypass = S.mute = S.test = false; S.inspect = -1; S.slot = 'A'; S.abx = null; let text = '';
  try {
    if (show === 'eq') text = buildConfig(true);
    else {
      const eqPre = (S.autoPre ? autoPreGain() : S.trim) + S.vol, diff = weightedLevel(curveOfA({ ...S, L: sv.L, R: sv.R, M: sv.M, S: sv.S, tilt: sv.tilt, contrast: sv.contrast, xf: sv.xf }), S.cmp.weight, S.cmp.prog);
      S.L = []; S.R = []; S.M = []; S.S = []; S.tilt = { mode: 'full', amt: 0 }; S.contrast = 0; S.xf = { ...sv.xf, on: false }; text = buildConfig(true);
      const want = eqPre + diff, flatPre = Math.min(0, want); sv.abx.clamped = want > 0.05;
      text = text.replace(/^Preamp:.*$/m, 'Preamp: ' + flatPre.toFixed(1) + ' dB');
    }
  } finally { Object.assign(S, sv); }
  return '# Sculpt EQ: blind test (' + show + ')\n' + text;
}
let writeT = 0, apoSt = null;
function scheduleWrite() { clearTimeout(writeT); writeT = setTimeout(doWrite, 100); }
async function doWrite() { const r = await api.write(buildConfig(true)); apoSt = apoSt || {}; apoSt.lastOk = r.ok; apoSt.err = r.error; paintStatus(); }
async function refreshApo() { apoSt = Object.assign({}, apoSt, await api.status()); paintStatus(); }
function paintStatus() {
  const s = apoSt || {}, led = $('#apoLed'), t = $('#apoText'); let cls = 'bad', txt = 'Equalizer APO not found';
  if (s.exists && !s.writable) txt = 'No write permission';
  else if (s.exists && !s.included) { cls = 'warn'; txt = 'Not connected — click to connect'; }
  else if (s.exists && s.lastOk === false) txt = 'Write failed';
  else if (s.exists) { cls = 'ok'; txt = S.bypass ? 'Connected · bypassed' : S.mute ? 'Connected · muted' : S.inspect >= 0 ? 'Connected · inspecting' : 'Connected · live'; }
  led.className = 'led ' + cls; t.textContent = txt;
  $('#stLeft').textContent = s.exists ? (s.lastOk === false ? 'Error: ' + (s.err || '') : 'Writing to ' + s.file) : 'Config folder: ' + (s.dir || '?');
  const b = boostOf(S); $('#stRight').textContent = `Preamp ${finalPre().toFixed(1)} dB · peak boost ${b.toFixed(1)} dB${!S.autoPre && S.trim + S.vol + b > 0 ? ' · ⚠ may clip' : ''}`;
}
$('#apoChip').onclick = async () => {
  const s = apoSt || {};
  if (!s.exists) { const r = await modal({ title: 'Equalizer APO not found', html: `<p>Looked in <code>${esc(s.dir || '')}</code>.</p><p>Install Equalizer APO first, or choose its <code>config</code> folder.</p>`, buttons: [{ label: 'Cancel', value: false }, { label: 'Choose folder…', primary: true, value: true }] }); if (r) { apoSt = Object.assign(apoSt || {}, await api.chooseDir()); await refreshApo(); if (apoSt.exists && apoSt.writable) doWrite(); } return; }
  if (!s.writable) { await modal({ title: 'No write permission', html: `<p>Sculpt EQ can't write to <code>${esc(s.dir)}</code>.</p><p>Give your Windows user "Modify" rights on that folder, then restart the app.</p>` }); return; }
  if (s.included) { // already connected: offer an audible test
    const r = await modal({ title: 'Test the connection', html: '<p>Play some music, then press <b>Start test</b>. If Equalizer APO is processing your audio, the volume will drop sharply for 3 seconds and then come back.</p><p>If nothing changes, the config is being written correctly but Windows is not sending your audio through Equalizer APO. Common causes: the app is playing in exclusive mode / ASIO, the Windows device you listen on is not ticked in Equalizer APO’s Configurator, or the audio service needs a restart (or a reboot after installing).</p>', buttons: [{ label: 'Close', value: false }, { label: 'Start test', primary: true, value: true }] });
    if (r) { S.test = true; await doWrite(); toast('Test running — the volume should drop for 3 seconds'); setTimeout(() => { S.test = false; doWrite(); }, 3000); }
    return;
  }
  if (!s.included) {
    const r = await modal({ title: 'Connect to Equalizer APO', html: `<p>This adds one line to <code>config.txt</code>:</p><p><code>Include: sculpt-eq.txt</code></p><p>A backup is saved as <code>config.txt.sculpt-backup</code>. Existing includes (e.g. Peace) are kept — but if they apply their own EQ, both stack.</p>`, buttons: [{ label: 'Cancel', value: false }, { label: 'Connect', primary: true, value: true }] });
    if (r) { const x = await api.connect(); if (!x.ok) toast(x.error); await refreshApo(); doWrite(); }
  }
};

/* ================= band list ================= */
function rowHTML(b, i) {
  return `<div class="bar" style="background:${bc(i)}"></div><span class="idx">${i + 1}</span>
  <button class="pw" title="Bypass this band">⏻</button><span class="ty">${ICON[b.t] || b.t}</span>
  <input class="f" value="${hzNum(b.f)}"><span class="u">Hz</span><input class="g" value="${HASGAIN(b.t) ? (+b.g).toFixed(1) : '—'}" ${HASGAIN(b.t) ? '' : 'disabled'}><span class="u">${HASGAIN(b.t) ? 'dB' : ''}</span><input class="q" value="${(+b.q).toFixed(2)}"><span class="u">Q</span><button class="del" title="Delete">🗑</button>`;
}
function renderList() {
  const L = $('#blist'), bands = act(); L.innerHTML = '';
  $('#bcount').textContent = `${bands.length} BAND${bands.length === 1 ? '' : 'S'}${S.msel.size > 1 ? ' · ' + S.msel.size + ' SELECTED' : ''}`;
  bands.forEach((b, i) => {
    const r = document.createElement('div'); r.className = 'brow' + (isSel(i) ? ' sel' : '') + (b.on ? '' : ' off'); r.innerHTML = rowHTML(b, i);
    r.onclick = e => { if (e.ctrlKey || e.shiftKey || e.metaKey) toggleSel(i); else selectOnly(i); update(false); };
    r.querySelector('.pw').onclick = e => { e.stopPropagation(); pushHist(); b.on = !b.on; changed(); };
    r.querySelector('.del').onclick = e => { e.stopPropagation(); pushHist(); bands.splice(i, 1); selectOnly(-1); changed(); };
    const bind = (sel, set) => { const el = r.querySelector(sel); el.onfocus = () => el.select(); el.onchange = () => { pushHist(); set(parseNum(el.value)); changed(); }; el.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') el.blur(); }; el.onclick = e => e.stopPropagation(); };
    bind('.f', v => { if (isFinite(v)) b.f = clamp(v, 10, 22000); }); bind('.g', v => { if (isFinite(v)) b.g = clamp(v, -30, 30); }); bind('.q', v => { if (isFinite(v)) b.q = clamp(v, 0.05, 50); });
    L.append(r);
  });
}

/* ================= knobs / sliders / popup ================= */
function makeKnob(label, map) {
  const el = document.createElement('div'); el.className = 'kn';
  el.innerHTML = `<label>${label}</label><svg width="84" height="84" viewBox="0 0 84 84"><path class="bg" fill="none" stroke="var(--line)" stroke-width="5" stroke-linecap="round"/><path class="fg" fill="none" stroke="var(--grn)" stroke-width="5" stroke-linecap="round"/><circle cx="42" cy="42" r="26" fill="var(--panel2)"/><line class="ln" x1="42" y1="42" stroke="var(--txt)" stroke-width="2.5" stroke-linecap="round"/></svg><span class="fld"><input><span class="u"></span></span>`;
  const svg = el.querySelector('svg'), bg = el.querySelector('.bg'), fg = el.querySelector('.fg'), ln = el.querySelector('.ln'), inp = el.querySelector('input'), ue = el.querySelector('.u');
  const pt = (a, r) => [42 + r * Math.cos(a), 42 + r * Math.sin(a)], A0 = 135 * Math.PI / 180, SW = 270 * Math.PI / 180;
  const arc = (a1, a2, r) => { const [x1, y1] = pt(a1, r), [x2, y2] = pt(a2, r); return `M${x1} ${y1}A${r} ${r} 0 ${a2 - a1 > Math.PI ? 1 : 0} 1 ${x2} ${y2}`; };
  bg.setAttribute('d', arc(A0, A0 + SW - 0.001, 36));
  el.refresh = () => {
    const b = map.band(); if (!b) return; const n = map.toN(b), a = A0 + SW * n; fg.setAttribute('d', arc(A0, A0 + Math.max(0.001, SW * n), 36));
    const [x, y] = pt(a, 24); ln.setAttribute('x2', x); ln.setAttribute('y2', y);
    if (document.activeElement !== inp) inp.value = map.text(b); ue.textContent = map.unit || ''; inp.disabled = map.disabled ? map.disabled(b) : false; svg.style.opacity = inp.disabled ? .35 : 1;
  };
  let n0 = 0, acc = 0, last = 0, down = false;
  const ang = e => { const r = svg.getBoundingClientRect(); return Math.atan2(e.clientY - (r.top + r.height / 2), e.clientX - (r.left + r.width / 2)) * 180 / Math.PI; };
  svg.onpointerdown = e => { const b = map.band(); if (!b || (map.disabled && map.disabled(b)) || b.lock) return; down = true; pushHist(); n0 = map.toN(b); acc = 0; last = ang(e); svg.setPointerCapture(e.pointerId); svg.style.cursor = 'grabbing'; };
  svg.onpointermove = e => {
    if (!down) return; const a = ang(e); let d = a - last; if (d > 180) d -= 360; if (d < -180) d += 360; last = a;
    acc = clamp(acc + d * (e.shiftKey ? 0.25 : 1), -n0 * 270, (1 - n0) * 270); map.fromN(map.band(), clamp(n0 + acc / 270, 0, 1)); changed(false);
  };
  svg.onpointerup = svg.onpointercancel = () => { down = false; svg.style.cursor = ''; };
  svg.onwheel = e => { e.preventDefault(); const b = map.band(); if (!b || b.lock || (map.disabled && map.disabled(b))) return; pushHist(); map.fromN(b, clamp(map.toN(b) + (e.deltaY < 0 ? 1 : -1) * (e.shiftKey ? 0.002 : 0.01), 0, 1)); changed(false); };
  svg.ondblclick = () => { const b = map.band(); if (b && map.reset) { pushHist(); map.reset(b); changed(false); } };
  inp.onfocus = () => inp.select(); inp.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') inp.blur(); };
  inp.onchange = () => { const b = map.band(), v = parseNum(inp.value); if (b && isFinite(v)) { pushHist(); map.set(b, v); changed(false); } inp.blur(); };
  return el;
}
function makeSlider(label, map) {
  const el = document.createElement('div'); el.className = 'sl';
  el.innerHTML = `<label>${label}</label><input type="range" min="0" max="1000"><span class="fld"><input class="num"><span class="u"></span></span>`;
  const rg = el.querySelector('[type=range]'), num = el.querySelector('.num'), su = el.querySelector('.u');
  el.refresh = () => { const b = map.band(); if (!b) return; rg.value = Math.round(map.toN(b) * 1000); const d = map.disabled ? map.disabled(b) : false; rg.disabled = num.disabled = d; if (document.activeElement !== num) num.value = map.text(b); su.textContent = map.unit || ''; };
  rg.onpointerdown = () => pushHist();
  rg.oninput = () => { const b = map.band(); if (!b || b.lock) return; map.fromN(b, rg.value / 1000); changed(false); };
  rg.ondblclick = () => { const b = map.band(); if (b && map.reset) { pushHist(); map.reset(b); changed(false); } };
  num.onfocus = () => num.select(); num.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') num.blur(); };
  num.onchange = () => { const b = map.band(), v = parseNum(num.value); if (b && isFinite(v)) { pushHist(); map.set(b, v); changed(false); } num.blur(); };
  return el;
}
const MAPS = {
  f: { band: sb, toN: b => Math.log(b.f / 20) / Math.log(1000), fromN: (b, n) => b.f = 20 * Math.pow(1000, n), text: b => hzNum(b.f), unit: 'Hz', set: (b, v) => b.f = clamp(v, 10, 22000), reset: b => b.f = 1000 },
  g: { band: sb, toN: b => (clamp(b.g, -20, 20) + 20) / 40, fromN: (b, n) => b.g = Math.round((n * 40 - 20) * 10) / 10, text: b => (+b.g).toFixed(1), unit: 'dB', set: (b, v) => b.g = clamp(v, -30, 30), reset: b => b.g = 0, disabled: b => !HASGAIN(b.t) },
  q: { band: sb, toN: b => Math.log(clamp(b.q, 0.1, 20) / 0.1) / Math.log(200), fromN: (b, n) => b.q = Math.round(0.1 * Math.pow(200, n) * 100) / 100, text: b => (+b.q).toFixed(2), set: (b, v) => b.q = clamp(v, 0.05, 50), reset: b => b.q = 1 }
};
let ctrls = {}, popKey = '';
const otherKey = () => ({ L: 'R', R: 'L', M: 'S', S: 'M' })[arrKey()];
function buildPopup() {
  const p = $('#popup'); p.innerHTML = ''; ctrls = {};
  if (S.msel.size > 1) { popKey = 'multi'; buildMulti(p); return; }
  if (!sb()) { popKey = ''; return; } popKey = 'single:' + S.ctl;
  const left = document.createElement('div'); left.className = 'pleft';
  left.innerHTML = `<div class="num"><i></i><span></span></div><div class="types">${['PK', 'LSC', 'HSC'].map(t => `<button data-t="${t}" title="${{ PK: 'Peak', LSC: 'Low shelf', HSC: 'High shelf' }[t]}">${ICON[t]}</button>`).join('')}</div>
  <div class="pacts"><button class="ibtn sm" id="pPow" title="Bypass band">⏻</button><button class="ibtn sm" id="pIns" title="Hold to inspect: hear only this band's region (Q-dependent)">🎧</button><button class="ibtn sm" id="pDel" title="Delete">🗑</button><button class="ibtn sm" id="pLock" title="Lock band">🔓</button><button class="ibtn sm" id="pMove" title="Move band to the other channel"></button><button class="ibtn sm" id="pCtl" title="Dials / sliders">⚙</button>
  <select id="pType" title="Other filter types">${TYPES.map(t => `<option>${t}</option>`).join('')}</select></div>`;
  p.append(left);
  const mk = S.ctl === 'dial' ? makeKnob : makeSlider; if (S.ctl === 'slider') p.classList.add('sliders'); else p.classList.remove('sliders');
  const box = document.createElement('div'); box.className = S.ctl === 'dial' ? 'kns' : 'sls';
  ctrls.f = mk('FREQ', MAPS.f); ctrls.g = mk('GAIN', MAPS.g); ctrls.q = mk('Q', MAPS.q); box.append(ctrls.f, ctrls.g, ctrls.q); p.append(box);
  left.querySelectorAll('.types button').forEach(btn => btn.onclick = () => { const b = sb(); if (!b) return; pushHist(); b.t = btn.dataset.t; changed(); });
  $('#pType').onchange = e => { const b = sb(); if (!b) return; pushHist(); b.t = e.target.value; changed(); };
  $('#pPow').onclick = () => { const b = sb(); if (!b) return; pushHist(); b.on = !b.on; changed(); };
  $('#pDel').onclick = () => { if (S.sel < 0) return; pushHist(); act().splice(S.sel, 1); selectOnly(-1); changed(); };
  $('#pLock').onclick = () => { const b = sb(); if (!b) return; b.lock = !b.lock; changed(); };
  $('#pCtl').onclick = () => { S.ctl = S.ctl === 'dial' ? 'slider' : 'dial'; update(true); };
  $('#pMove').onclick = () => moveSelected();
  const ins = $('#pIns'); ins.onpointerdown = e => { ins.setPointerCapture(e.pointerId); setInspect(S.sel); }; ins.onpointerup = () => setInspect(-1);
}
function buildMulti(p) {
  p.innerHTML = `<div class="pleft"><div class="num"><span>${S.msel.size} bands selected</span></div>
  <div class="pacts"><button class="ibtn sm" id="mPow" title="Toggle bypass">⏻</button><button class="ibtn sm" id="mDel" title="Delete">🗑</button><button class="ibtn sm" id="mMove" title="Move to the other channel"></button></div></div>
  <div class="mrow"><label>GAIN SCALE</label><div class="row"><button id="gs1">−10%</button><button id="gs2">+10%</button><button id="gs3">×−1</button></div></div>
  <div class="mrow"><label>GAIN SHIFT</label><div class="row"><button id="gh1">−0.5 dB</button><button id="gh2">+0.5 dB</button></div></div>
  <div class="mrow"><label>FREQUENCY</label><div class="row"><button id="fq1">−1/12 oct</button><button id="fq2">+1/12 oct</button></div></div>`;
  const each = fn => { pushHist(); const a = act(); [...S.msel].forEach(i => { const b = a[i]; if (b && !b.lock) fn(b); }); changed(false); };
  $('#gs1').onclick = () => each(b => HASGAIN(b.t) && (b.g = +(b.g * 0.9).toFixed(2))); $('#gs2').onclick = () => each(b => HASGAIN(b.t) && (b.g = clamp(+(b.g * 1.1).toFixed(2), -30, 30))); $('#gs3').onclick = () => each(b => HASGAIN(b.t) && (b.g = -b.g));
  $('#gh1').onclick = () => each(b => HASGAIN(b.t) && (b.g = clamp(+(b.g - .5).toFixed(2), -30, 30))); $('#gh2').onclick = () => each(b => HASGAIN(b.t) && (b.g = clamp(+(b.g + .5).toFixed(2), -30, 30)));
  $('#fq1').onclick = () => each(b => b.f = clamp(b.f / Math.pow(2, 1 / 12), 10, 22000)); $('#fq2').onclick = () => each(b => b.f = clamp(b.f * Math.pow(2, 1 / 12), 10, 22000));
  $('#mPow').onclick = () => each(b => b.on = !b.on);
  $('#mDel').onclick = () => { pushHist(); const a = act(); a.splice(0, a.length, ...a.filter((_, i) => !S.msel.has(i))); selectOnly(-1); changed(); };
  $('#mMove').onclick = () => moveSelected();
}
function moveSelected() {
  if (!S.ms && S.edit === 'linked') return toast('Switch to L or R first — Linked mirrors both channels');
  const k = arrKey(), o = otherKey(), a = S[k], idx = [...S.msel].sort((x, y) => y - x); pushHist();
  idx.forEach(i => { S[o].push(a.splice(i, 1)[0]); }); selectOnly(-1); changed(); toast(`Moved ${idx.length} band${idx.length > 1 ? 's' : ''} to ${o}`);
}
function updatePopup() {
  const p = $('#popup'); const multi = S.msel.size > 1, b = sb(); p.classList.toggle('show', multi || !!b);
  const key = multi ? 'multi' : b ? 'single:' + S.ctl : ''; if (key !== popKey) buildPopup(); if (multi || !b) { if (multi) { $('#mMove').textContent = '→' + otherKey(); } return; }
  p.querySelector('.num span').textContent = 'Band ' + (S.sel + 1); p.querySelector('.num i').style.background = bc(S.sel);
  p.querySelectorAll('.types button').forEach(x => x.classList.toggle('on', x.dataset.t === b.t));
  $('#pType').value = b.t; $('#pPow').classList.toggle('on', b.on); $('#pLock').textContent = b.lock ? '🔒' : '🔓'; $('#pLock').classList.toggle('on', b.lock);
  $('#pMove').textContent = '→' + otherKey(); $('#pCtl').textContent = S.ctl === 'dial' ? '≡' : '◉';
  Object.values(ctrls).forEach(k => k.refresh());
}
function setInspect(i) { if (S.inspect === i) return; S.inspect = i; $('#inspectBadge').classList.toggle('show', i >= 0); doWrite(); }
window.addEventListener('blur', () => setInspect(-1));

/* ================= graph ================= */
const cv = $('#cv'), ctx = cv.getContext('2d'); let W = 0, H = 0;
const PAD = { l: 54, r: 14, t: 16, b: 26 };
const xspan = () => Math.log10(S.xr[1] / S.xr[0]);
const fx = f => PAD.l + Math.log10(f / S.xr[0]) / xspan() * (W - PAD.l - PAD.r);
const xf = x => S.xr[0] * Math.pow(10, (x - PAD.l) / (W - PAD.l - PAD.r) * xspan());
// centre of the y axis: the normalise level in dB mode, 0 otherwise (and 0 when compensated, since the target is subtracted)
const boundsOk = () => { const b = S.bounds; if (!b || !b.src) return false; const srcs = [...new Set(S.meas.filter(m => m.on && m.src).map(m => m.src))]; return srcs.length ? srcs.includes(b.src) : (!S.site || S.site.base === b.src); };
const anyResOn = () => S.showResult && S.meas.some(m => m.on && m.res);
const eqEyeOn = () => anyResOn() ? S.showEQover : S.showEQ; // with a result on screen the EQ filter curve is an optional overlay
const yc = () => (S.flat && S.target && S.tgtOn) ? 0 : (S.normMode === 'db' ? S.normDb : 60);
const gy = g => PAD.t + (1 - (g - yc() + S.range) / (2 * S.range)) * (H - PAD.t - PAD.b);
const yg = y => (1 - (y - PAD.t) / (H - PAD.t - PAD.b)) * 2 * S.range - S.range + yc();
function resize() { const r = cv.getBoundingClientRect(), d = devicePixelRatio || 1; W = r.width; H = r.height; cv.width = W * d; cv.height = H * d; ctx.setTransform(d, 0, 0, d, 0, 0); draw(); }
const css = n => getComputedStyle(document.body).getPropertyValue(n).trim();
function eqFor(ch) { // EQ curve for a measurement's channel
  if (!S.ms && S.edit !== 'linked' && (ch === 'L' || ch === 'R')) return sumCurve(effBands(S, ch));
  if (S.ms) return sumCurve(effBands(S, arrKey()));
  return sumCurve(effBands(S, arrKey()));
}
let cache = {};
// ---- squig.link normalisation ----
// "dB": every headphone is offset so its (L+R averaged) loudness equals N phon (ISO 226 model, ported from squig.link).
// "Hz": every headphone is set to 60 dB at that frequency. The y axis is centred on the same level.
const nCache = new Map();
const memo = (key, fn) => { if (nCache.size > 300) nCache.clear(); if (!nCache.has(key)) nCache.set(key, fn()); return nCache.get(key); };
function normOffset(curves) {
  const avg = ampAvg(curves); if (S.normMode === 'db') return phonOffset(avg, S.normDb);
  const c = Math.log(S.normHz / 20) / Math.log(1000) * (NG - 1), a = Math.max(0, Math.round(c) - 2), b = Math.min(NG - 1, Math.round(c) + 2); let t = 0; for (let i = a; i <= b; i++) t += avg[i]; return 60 - t / (b - a + 1);
}
const baseName = m => m.name.replace(/\s[LR]$/, '');
const hpKey = m => (m.ch === 'L' || m.ch === 'R') ? (m.src || '') + '|' + baseName(m) : 'solo' + m.id;
const visibleHeadphoneCount = () => new Set(S.meas.filter(m => m.on).map(hpKey)).size;
function measSets() {
  const off = m => m.off ? ` (${m.off > 0 ? '+' : ''}${m.off} dB)` : '';
  if (visibleHeadphoneCount() > 1) {
    const g = new Map(); S.meas.forEach(m => { const k = hpKey(m); if (!g.has(k)) g.set(k, []); g.get(k).push(m); });
    return [...g.values()].map(ms => ({ members: ms, color: ms[0].color, label: ms.length > 1 ? baseName(ms[0]) : ms[0].name + off(ms[0]) }));
  }
  return S.meas.map(m => ({ members: [m], color: m.color, label: m.name + off(m) }));
}
const measGroup = m => (m.ch === 'L' || m.ch === 'R') ? [m, ...S.meas.filter(x => x !== m && (x.ch === 'L' || x.ch === 'R') && x.ch !== m.ch && baseName(x) === baseName(m))] : [m];
const nKey = () => S.normMode + '|' + S.normDb + '|' + S.normHz;
function md(m) { const g = measGroup(m), off = memo('m|' + g.map(x => x.id + x.name).join(',') + '|' + nKey(), () => normOffset(g.map(x => x.data))), o2 = +m.off || 0; return m.data.map(v => v + off + o2); }
// target after normalisation, offset and tilt (dB per octave around 1 kHz)
function tgtData() { if (!S.target) return null; const off = memo('t|' + S.target.name + '|' + S.target.data[240].toFixed(2) + '|' + nKey(), () => normOffset([S.target.data])), o2 = +S.target.off || 0; return Float64Array.from(S.target.data, (v, i) => v + off + o2 + (S.ttilt ? S.ttilt * Math.log2(GRID[i] / 1000) : 0)); }
function visibleMeasData(m) { return smooth(md(m), S.smooth); }
function line(arr, col, w, dash) {
  ctx.beginPath(); for (let i = 0; i < NG; i++) { const c = yc(), x = fx(GRID[i]), y = gy(c + clamp(arr[i] - c, -S.range * 3, S.range * 3)); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }
  ctx.strokeStyle = col; ctx.lineWidth = w; ctx.setLineDash(dash || []); ctx.stroke(); ctx.setLineDash([]);
}
let marq = null, labelBoxes = [], labelHover = -1;
function draw() {
  if (!W) return; ctx.clearRect(0, 0, W, H);
  const R = S.range, step = R <= 6 ? 1 : R <= 12 ? 2 : R <= 25 ? 5 : 10, mut = css('--mut'), lc = css('--line');
  ctx.font = '11px Consolas,monospace';
  const c0 = yc(), sh = a => c0 ? a.map(v => v + c0) : a;
  for (let k = -Math.floor(R / step) * step; k <= R + 1e-9; k += step) {
    const g = c0 + k, y = Math.round(gy(g)) + .5; ctx.strokeStyle = k === 0 ? css('--grn') : lc; ctx.globalAlpha = k === 0 ? .8 : 1; ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(PAD.l, y); ctx.lineTo(W - PAD.r, y); ctx.stroke(); ctx.globalAlpha = 1;
    ctx.fillStyle = mut; ctx.textAlign = 'left'; ctx.fillText((c0 === 0 && g > 0 ? '+' : '') + (Math.abs(g - Math.round(g)) < 1e-9 ? Math.round(g) : g.toFixed(1)) + 'dB', 8, y + 4);
  }
  const lo = S.xr[0], hi = S.xr[1], wide = hi / lo > 30;
  const ticks = [20, 30, 40, 50, 60, 70, 80, 90, 100, 150, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 1500, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000, 15000, 20000];
  const labelSet = wide ? [20, 30, 40, 50, 60, 70, 80, 100, 200, 300, 400, 500, 600, 800, 1000, 2000, 3000, 4000, 5000, 6000, 8000, 10000, 20000] : ticks.filter(f => ![90, 700, 900, 7000, 9000].includes(f));
  ticks.forEach(f => {
    if (f < lo * 0.999 || f > hi * 1.001) return; const x = Math.round(fx(f)) + .5, major = [100, 1000, 10000].includes(f);
    ctx.strokeStyle = lc; ctx.globalAlpha = major ? 1 : .45; ctx.beginPath(); ctx.moveTo(x, PAD.t); ctx.lineTo(x, H - PAD.b); ctx.stroke(); ctx.globalAlpha = 1;
    if (labelSet.includes(f)) { ctx.fillStyle = mut; ctx.textAlign = 'center'; ctx.fillText(f >= 1000 ? f / 1000 + 'k' : f, x, H - 9); }
  });
  ctx.save(); ctx.beginPath(); ctx.rect(PAD.l, PAD.t, W - PAD.l - PAD.r, H - PAD.t - PAD.b); ctx.clip();
  const tgt = S.tgtOn ? tgtData() : null, base = S.flat && tgt ? tgt : null, disp = arr => base ? arr.map((v, i) => v - base[i]) : arr, zero = new Float64Array(NG);
  if (boundsOk() && S.tol) { // squig.link preference bounds: base DF curve + upper/lower offsets (minus the target when compensated)
    const bo = memo('b|' + S.bounds.up[100].toFixed(2) + '|' + S.bounds.df[240].toFixed(2) + '|' + nKey(), () => normOffset([Float64Array.from(S.bounds.df, (v, i) => v + S.bounds.up[i]), Float64Array.from(S.bounds.df, (v, i) => v + S.bounds.lo[i])])), dn = S.bounds.df.map(v => v + bo), sub = base || zero; ctx.beginPath();
    GRID.forEach((f, i) => { const x = fx(f), y = gy(dn[i] + S.bounds.up[i] - sub[i]); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); });
    for (let i = NG - 1; i >= 0; i--) ctx.lineTo(fx(GRID[i]), gy(dn[i] + S.bounds.lo[i] - sub[i]));
    ctx.closePath(); ctx.fillStyle = mut + '33'; ctx.fill();
  }
  if (tgt) line(base ? zero : tgt, mut, 1.8, [6, 5]);
  if (S.tab === 'meas') { const o = S.matchOpt, lo2 = o.lo || 20, hi2 = o.hi || 20000; ctx.fillStyle = mut + '22'; if (lo2 > 20) ctx.fillRect(PAD.l, PAD.t, Math.max(0, fx(lo2) - PAD.l), H - PAD.t - PAD.b); if (hi2 < 20000) ctx.fillRect(fx(hi2), PAD.t, W - PAD.r - fx(hi2), H - PAD.t - PAD.b); }
  const mkA = S.mk.a, mkB = S.mk.b;
  if (mkA && mkB) { ctx.fillStyle = css('--txt') + '14'; ctx.fillRect(fx(Math.min(mkA, mkB)), PAD.t, Math.abs(fx(mkB) - fx(mkA)), H - PAD.t - PAD.b); }
  [mkA, mkB].forEach(m => { if (m) { ctx.strokeStyle = css('--txt'); ctx.setLineDash([4, 4]); ctx.beginPath(); ctx.moveTo(fx(m), PAD.t); ctx.lineTo(fx(m), H - PAD.b); ctx.stroke(); ctx.setLineDash([]); } });
  if (window.genFreq && window.genPlaying && window.genPlaying() && window.genFreq() > 0) { ctx.strokeStyle = css('--txt'); ctx.beginPath(); ctx.moveTo(fx(window.genFreq()), PAD.t); ctx.lineTo(fx(window.genFreq()), H - PAD.b); ctx.stroke(); }
  if (S.conv.path && S.conv.on && S.conv.resp) line(sh(S.conv.resp), mut, 1.2, [2, 3]);
  const eqAll = sumCurve(effBands(S, arrKey())), hasEQ = eqAll.some(v => Math.abs(v) > 0.005); let anyRes = false;
  const sets = measSets();
  sets.forEach(st => { const ds = st.members.filter(m => m.on).map(visibleMeasData); if (ds.length) line(disp(ampAvg(ds)), tc(st.color), 1.8 * (S.lineW || 1)); });
  const selB = sb();
  if (selB && selB.on) { const c = sh(bandCurve(selB)), col = bc(S.sel); ctx.beginPath(); c.forEach((v, i) => { const x = fx(GRID[i]), y = gy(v); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }); ctx.lineTo(fx(GRID[NG - 1]), gy(c0)); ctx.lineTo(fx(GRID[0]), gy(c0)); ctx.closePath(); ctx.fillStyle = col + '22'; ctx.fill(); line(c, col, 1.6); }
  if (!S.bypass) {
    const hp = new Map(); S.meas.forEach(m => { if (m.on) { const k = hpKey(m); if (!hp.has(k)) hp.set(k, []); hp.get(k).push(m); } });
    if (S.showResult) [...hp.values()].forEach(ms => {
      const rs = []; ms.forEach(m => { if (!m.res) return; const e = eqFor(m.ch); if (!e.some(v => Math.abs(v) > 0.005)) return; const dd = visibleMeasData(m); rs.push(dd.map((v, i) => v + e[i])); });
      if (!rs.length) return; line(disp(ampAvg(rs)), css('--acc'), 3 * (S.lineW || 1), anyRes ? [9, 5] : null); anyRes = true;
    });
    if (hasEQ && (anyRes ? S.showEQover : S.showEQ)) { if (anyRes) line(sh(eqAll), css('--grn'), 1.4); else line(sh(eqAll), css('--acc'), 3); }
  }
  ctx.restore();
  act().forEach((b, i) => {
    if (!b.on) return; const x = fx(b.f), y = gy(yc() + (HASGAIN(b.t) ? b.g : 0)); if (x < PAD.l - 6 || x > W - PAD.r + 6 || y < PAD.t - 6 || y > H - PAD.b + 6) return;
    const col = bc(i), r = isSel(i) ? 8 : 6;
    ctx.beginPath(); ctx.arc(x, y, r, 0, 7); ctx.fillStyle = col; ctx.fill(); ctx.strokeStyle = isSel(i) ? css('--txt') : '#0008'; ctx.lineWidth = 2; ctx.stroke();
    if (b.lock) { ctx.strokeStyle = '#fff'; ctx.lineWidth = 1; ctx.beginPath(); ctx.arc(x, y, r + 3, 0, 7); ctx.stroke(); }
    ctx.fillStyle = '#000'; ctx.font = 'bold 9px Segoe UI'; ctx.textAlign = 'center'; ctx.fillText(i + 1, x, y + 3.2);
  });
  if (marq) { ctx.fillStyle = '#ffffff14'; ctx.strokeStyle = '#ffffff66'; ctx.lineWidth = 1; const x = Math.min(marq.x0, marq.x1), y = Math.min(marq.y0, marq.y1); ctx.fillRect(x, y, Math.abs(marq.x1 - marq.x0), Math.abs(marq.y1 - marq.y0)); ctx.strokeRect(x + .5, y + .5, Math.abs(marq.x1 - marq.x0), Math.abs(marq.y1 - marq.y0)); }
  // curve labels in the bottom-left, like squig.link
  if (S.labels) {
    // [text, colour, shown, actions]: target and measurement names can be clicked (hide/show) or removed with their ✕
    const items = []; if (new Set(S.meas.filter(m => m.on).map(m => m.src || 'unknown')).size > 1) items.push(['⚠ Curves from different rigs are shown together', '#e0716c', true]); if (boundsOk()) items.push(['Preference bounds', mut, S.tol, { toggle: () => { S.tol = !S.tol; } }]);
    if (S.target) { const tn = S.target.name; items.push([tn + ' Target' + (S.flat ? ' (compensated)' : ''), mut, S.tgtOn, { toggle: () => { S.tgtOn = !S.tgtOn; }, remove: () => { S.target = null; S.flat = false; }, what: tn + ' target' }]); }
    measSets().forEach(st => items.push([st.label, st.color, st.members.some(m => m.on), { toggle: () => { const v = !st.members.some(m => m.on); st.members.forEach(m => { m.on = v; }); }, remove: () => { S.meas = S.meas.filter(m => !st.members.includes(m)); }, what: st.label }]));
    const nb = act().filter(b => b.on).length, anyR = anyRes; if (anyR) items.push(['Result with EQ' + (S.flat && S.target ? ' (compensated)' : ''), css('--acc'), true]); if (nb && hasEQ && (anyRes ? S.showEQover : S.showEQ)) items.push([`EQ curve — ${!S.ms && S.edit !== 'linked' ? 'L ' + S.L.filter(b => b.on).length + ' · R ' + S.R.filter(b => b.on).length + ' filters' : nb + ' filter' + (nb > 1 ? 's' : '')}`, anyR ? css('--grn') : css('--acc'), true]);
    ctx.font = 'bold 14px Segoe UI'; ctx.textAlign = 'left'; const maxW = (W - PAD.l - PAD.r) * 0.6;
    labelBoxes = [];
    items.forEach((it, i) => {
      let t = it[0]; while (ctx.measureText(t).width > maxW && t.length > 8) t = t.slice(0, -2); if (t !== it[0]) t += '…';
      const x = PAD.l + 12, y = H - PAD.b - 10 - (items.length - 1 - i) * 19, w = ctx.measureText(t).width, a = it[3], hov = labelHover === labelBoxes.length && a;
      ctx.globalAlpha = it[2] ? 0.95 : 0.35; ctx.fillStyle = it[1] === mut || it[1] === css('--acc') || it[1] === css('--grn') || it[1] === '#e0716c' ? it[1] : tc(it[1]); ctx.fillText(t, x, y);
      if (hov) { ctx.fillRect(x, y + 3, w, 1.5); }
      if (a && a.remove) { ctx.globalAlpha = hov ? 0.95 : 0.3; ctx.font = 'bold 13px Segoe UI'; ctx.fillText('✕', x + w + 10, y); ctx.font = 'bold 14px Segoe UI'; }
      if (a) labelBoxes.push({ x0: x - 4, x1: x + w + (a.remove ? 28 : 4), xx: x + w + 4, y0: y - 15, y1: y + 5, a });
    });
    ctx.globalAlpha = 1;
  }
  if (S.lockEdit) { ctx.fillStyle = mut; ctx.textAlign = 'right'; ctx.font = '11px Segoe UI'; ctx.fillText('🔒 editing locked', W - 18, PAD.t + 16); }
}
function hit(x, y) { let best = -1, bd = 14; act().forEach((b, i) => { if (!b.on) return; const d = Math.hypot(fx(b.f) - x, gy(yc() + (HASGAIN(b.t) ? b.g : 0)) - y); if (d < bd) { bd = d; best = i; } }); return best; }
const pos = e => { const r = cv.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
let drag = null;
cv.onpointerdown = e => {
  if (e.button !== 0) return; const [x, y] = pos(e), h = hit(x, y), multi = e.ctrlKey || e.shiftKey || e.metaKey;
  if (S.mk.arm) { const f = Math.round(clamp(xf(x), 20, 20000)); S.mk[S.mk.arm] = f; S.mk.arm = null; $('#graph').classList.remove('arming'); if (window.renderTab) renderTab(); draw(); return; }
  const lb = h < 0 ? labelBoxes.find(b => x >= b.x0 && x <= b.x1 && y >= b.y0 && y <= b.y1) : null;
  if (lb) { // a curve's name on the graph: click hides/shows it, its ✕ removes it
    if (lb.a.remove && x >= lb.xx) { const w = lb.a.what; lb.a.remove(); toast('Removed ' + w); } else lb.a.toggle();
    labelHover = -1; update(true); if (S.tab === 'meas' && window.renderTab) renderTab(); return;
  }
  if (h >= 0) {
    if (multi) { toggleSel(h); update(false); return; }
    if (!isSel(h)) selectOnly(h); S.sel = h; const a = act();
    if (!S.lockEdit && !a[h].lock) { pushHist(); drag = { x0: x, y0: y, base: [...S.msel].map(i => ({ i, f: a[i].f, g: a[i].g, lock: a[i].lock })) }; cv.setPointerCapture(e.pointerId); }
    update(false);
  } else { marq = { x0: x, y0: y, x1: x, y1: y, add: multi }; cv.setPointerCapture(e.pointerId); }
};
cv.onpointermove = e => {
  const [x, y] = pos(e); if (x > PAD.l && x < W - PAD.r && y > PAD.t) $('#readout').textContent = `${Math.round(xf(x))} Hz · ${yg(y).toFixed(1)} dB`; $('#readout').style.opacity = 1;
  if (marq) { marq.x1 = x; marq.y1 = y; draw(); return; }
  if (!drag) { const li = labelBoxes.findIndex(b => x >= b.x0 && x <= b.x1 && y >= b.y0 && y <= b.y1); if (li !== labelHover) { labelHover = li; cv.style.cursor = li >= 0 ? 'pointer' : ''; cv.title = li >= 0 ? (labelBoxes[li].a.remove ? 'Click to hide or show this curve. Click ✕ to remove it.' : 'Click to hide or show') : ''; draw(); } return; } const k = e.shiftKey ? 0.2 : 1, dx = (x - drag.x0) * k, dy = (y - drag.y0) * k;
  const ratio = Math.pow(2, dx / (W - PAD.l - PAD.r) * Math.log2(S.xr[1] / S.xr[0])), dg = -dy / (H - PAD.t - PAD.b) * 2 * S.range, a = act();
  drag.base.forEach(s => { const b = a[s.i]; if (!b || s.lock) return; b.f = clamp(s.f * ratio, 20, 20000); if (HASGAIN(b.t)) b.g = clamp(Math.round((s.g + dg) * 10) / 10, -30, 30); });
  changed(false);
};
cv.onpointerup = () => {
  if (marq) {
    const m = marq; marq = null;
    if (Math.hypot(m.x1 - m.x0, m.y1 - m.y0) < 4) { if (!m.add) selectOnly(-1); }
    else { const x0 = Math.min(m.x0, m.x1), x1 = Math.max(m.x0, m.x1), y0 = Math.min(m.y0, m.y1), y1 = Math.max(m.y0, m.y1); if (!m.add) S.msel = new Set(); act().forEach((b, i) => { const px = fx(b.f), py = gy(yc() + (HASGAIN(b.t) ? b.g : 0)); if (px >= x0 && px <= x1 && py >= y0 && py <= y1) S.msel.add(i); }); S.sel = S.msel.size ? [...S.msel].pop() : -1; }
    update(false);
  }
  drag = null;
};
cv.ondblclick = e => { const [x, y] = pos(e); if (S.lockEdit || hit(x, y) >= 0 || y < PAD.t) return; pushHist(); act().push(defaultBand(clamp(xf(x), 20, 20000), Math.round((yg(y) - yc()) * 10) / 10)); selectOnly(act().length - 1); changed(); };
cv.oncontextmenu = e => {
  e.preventDefault(); const [x, y] = pos(e), h = hit(x, y); if (h < 0 || S.lockEdit) return; pushHist(); const a = act();
  if (S.msel.size > 1 && isSel(h)) a.splice(0, a.length, ...a.filter((_, i) => !S.msel.has(i))); else a.splice(h, 1); selectOnly(-1); changed();
};
cv.onwheel = e => {
  if (e.ctrlKey) { e.preventDefault(); const r = [10, 15, 20, 25]; let i = r.indexOf(S.range); if (i < 0) i = 2; S.range = r[clamp(i + (e.deltaY < 0 ? -1 : 1), 0, r.length - 1)]; update(false); return; }
  if (S.lockEdit) return; const [x, y] = pos(e); let h = hit(x, y); if (h < 0) h = S.sel; if (h < 0) return; e.preventDefault(); pushHist();
  const idx = S.msel.size > 1 && isSel(h) ? [...S.msel] : [h], a = act(), k = e.shiftKey ? 1.02 : 1.1;
  idx.forEach(i => { const b = a[i]; if (!b.lock) b.q = clamp(b.q * (e.deltaY < 0 ? k : 1 / k), 0.05, 50); }); if (!isSel(h)) selectOnly(h); changed(false);
};

/* ================= toolbar & actions ================= */
function addBand() {
  if (S.lockEdit) return; pushHist(); let f = 1000; const m = S.meas.find(m => m.on);
  if (m) { const tg = tgtData() || new Float64Array(NG), cur = smooth(md(m), 6).map((v, i) => v + eqFor(m.ch)[i]); let bi = 0, bv = 0; for (let i = 0; i < NG; i++) { if (GRID[i] > 12000) break; const e = Math.abs(tg[i] - cur[i]); if (e > bv) { bv = e; bi = i; } } f = GRID[bi]; }
  act().push(defaultBand(Math.round(f))); selectOnly(act().length - 1); changed();
}
const presets = () => clone(store.get('presets') || {});
const savePresets = p => store.set('presets', p);
// a preset remembers which headphone(s) it was fitted for, so it isn't silently applied to a different one
const hpNow = () => { const vis = S.meas.filter(m => m.on); return { names: [...new Set(vis.map(baseName))], src: [...new Set(vis.map(m => m.srcName || m.src).filter(Boolean))] }; };
const shortName = n => n.length > 28 ? n.slice(0, 27) + '…' : n;
const hpCurves = () => { const seen = new Set(), out = []; S.meas.filter(m => m.on && m.item && m.src).forEach(m => { const k = m.src + '|' + m.item.file; if (seen.has(k)) return; seen.add(k); out.push({ site: { base: m.src, name: m.srcName, dir: m.site && m.site.dir, sides: m.site && m.site.sides, nSamples: m.site && m.site.nSamples }, item: m.item }); }); return out; };
const presetData = () => { const h = hpNow(); return { ...snapObj(), vol: undefined, for: h.names.length ? { ...h, curves: hpCurves() } : null }; };
function presetMismatch(p) { if (!p || !p.for || !p.for.names || !p.for.names.length) return null; const now = hpNow(); if (!now.names.length) return null; return now.names.some(n => p.for.names.includes(n)) ? null : { made: p.for.names, now: now.names }; }
const hashNow = () => JSON.stringify(PSNAP.map(k => S[k]));
function fillPresets() { const s = $('#presetSel'), all = presets(); s.length = 1; Object.keys(all).forEach(k => s.add(new Option(k + (all[k].for && all[k].for.names.length ? ' \u2014 ' + all[k].for.names[0].slice(0, 28) : ''), k))); s.value = S.preset || ''; }
function applyPreset(p) { pushHist(); PSNAP.forEach(k => { if (p[k] !== undefined) S[k] = clone(p[k]); }); if (!S.ms) { const split = !sameBands(S.L, S.R); if (split) S.R = clone(S.L); S.edit = 'linked'; if (split) toast('Left and right had different EQs, so the left one is used for both. Ctrl+Z undoes it.'); } else S.edit = 'M'; selectOnly(-1); update(true); }
$('#presetSel').onchange = async e => {
  const all = presets(), k = e.target.value, p = all[k], prev = S.preset, saveAll = () => savePresets(all);
  if (!k) { // "(No Preset)" means no EQ: clear it (undoable)
    applyPreset({ L: [], R: [], M: [], S: [], tilt: { mode: 'full', amt: 0 }, contrast: 0, ms: false, xf: { ...S.xf, on: false } }); S.edit = 'linked'; S.preset = ''; S.presetHash = ''; update(true); toast('EQ cleared. Press Ctrl+Z to bring it back'); return;
  }
  const loaded = S.meas.some(m => m.on), cur = p && p.for && p.for.curves && p.for.curves.length ? p.for.curves : null; let doLoad = false;
  if (p && !p.for && !p.generic && loaded) { // saved before presets recorded their headphone
    const now = hpNow(), r = await modal({ title: 'Which headphone is this preset for?', html: `<p><b>${esc(k)}</b> was saved before presets recorded their headphone, so I can't tell whether it suits <b>${esc(now.names.join(', '))}</b>. An EQ fitted to one headphone usually doesn't suit another.</p><p>Tell me once and I'll remember.</p>`, buttons: [{ label: 'Cancel', value: false }, { label: 'Apply once', value: 'once' }, { label: 'Works with any headphone', value: 'any' }, { label: "It's for " + shortName(now.names[0]), primary: true, value: 'this' }] });
    if (!r) { e.target.value = prev || ''; return; }
    if (r === 'this') { p.for = hpNow(); saveAll(); fillPresets(); } else if (r === 'any') { p.generic = true; saveAll(); }
  } else {
    const mm = presetMismatch(p);
    if (mm) {
      const buttons = [{ label: 'Cancel', value: false }, { label: 'Apply anyway', value: 'apply' }]; if (cur) buttons.push({ label: 'Load ' + shortName(mm.made[0]) + ' and apply', primary: true, value: 'load' });
      const r = await modal({ title: 'Different headphone', html: `<p><b>${esc(k)}</b> was made for <b>${esc(mm.made.join(', '))}</b>, but you have <b>${esc(mm.now.join(', '))}</b> loaded.</p><p>An EQ fitted to one headphone usually doesn't suit another, so it may be wrong here.${cur ? ' I can load ' + esc(mm.made[0]) + ' first.' : ''}</p>`, buttons });
      if (!r) { e.target.value = prev || ''; return; } doLoad = r === 'load';
    } else if (cur && !loaded) doLoad = true; // the preset brings its headphone with it
  }
  if (doLoad && !(await loadPresetHeadphone(p))) toast('Could not download that headphone, so I applied the EQ without it');
  S.preset = k; if (p) { applyPreset(p); S.presetHash = hashNow(); update(false); }
};
$('#presetUpdate').onclick = () => { if (!S.preset) return toast('Pick a preset first, or use Save New'); const p = presets(); p[S.preset] = presetData(); savePresets(p); S.presetHash = hashNow(); update(false); toast('Preset updated'); };
$('#presetSave').onclick = async () => {
  const n = await modal({ title: 'Save new preset', input: '', buttons: [{ label: 'Cancel', value: null }, { label: 'Save', primary: true, value: true }] }); if (!n) return;
  const p = presets(); p[n] = presetData(); savePresets(p); S.preset = n; S.presetHash = hashNow(); fillPresets(); update(false); toast('Preset saved');
};
async function importFilters(file) {
  const f = file || await api.openFile('Import filters (Equalizer APO / squig.link / AutoEQ text)'); if (!f) return; const r = parseConfig(f.text); if (!r.L.length && !r.R.length) return toast('No filters found');
  if (!r.L.length) r.L = clone(r.R); // a file with right-channel filters only
  pushHist(); S.ms = false; S.L = r.L; S.R = r.split && !sameBands(r.L, r.R) ? clone(r.L) : r.R; S.edit = 'linked'; if (r.pre != null && !S.autoPre) S.trim = r.pre; selectOnly(-1); update(true); toast(`Imported ${r.L.length} filters${r.split && !sameBands(r.L, r.R) ? '. The file had separate left and right EQs, so the left one is used for both (Ctrl+Z undoes it)' : ''}`);
}
$('#importCfg').onclick = () => importFilters();
$('#exportCfg').onclick = async () => { if (await api.saveFile('sculpt-eq-preset.txt', buildConfig(false))) toast('Exported (tilt and contrast are written as normal filters)'); };
$('#sortBands').onclick = () => { pushHist(); act().sort((a, b) => a.f - b.f); selectOnly(-1); changed(); };
$('#addBand').onclick = addBand;
$('#undoBtn').onclick = undo; $('#redoBtn').onclick = redo;
$('#clearBtn').onclick = async () => { if (S.lockEdit) return; if (await modal({ title: 'Delete all bands?', html: '<p>You can undo this.</p>', buttons: [{ label: 'Cancel', value: false }, { label: 'Delete', primary: true, value: true }] })) { pushHist(); act().length = 0; selectOnly(-1); changed(); } };
$('#lockBtn').onclick = () => { S.lockEdit = !S.lockEdit; update(false); };
$('#msBtn').onclick = () => {
  pushHist(); S.ms = !S.ms;
  if (S.ms) { S.edit = 'M'; if (!S.M.length && !S.S.length) { /* start empty */ } toast('Mid/Side EQ: filters are applied to the mid and side signals'); } else { S.edit = sameBands(S.L, S.R) ? 'linked' : 'L'; }
  selectOnly(-1); update(true);
};
function renderSeg() {
  const seg = $('#chSeg'); const items = S.ms ? [['M', 'Mid'], ['S', 'Side']] : [['L', 'L'], ['linked', 'Linked'], ['R', 'R']];
  seg.innerHTML = items.map(([m, t]) => `<button data-m="${m}" class="${S.edit === m ? 'on' : ''}">${t}</button>`).join('');
  seg.querySelectorAll('button').forEach(b => b.onclick = () => {
    const m = b.dataset.m; if (m === 'linked' && !sameBands(S.L, S.R)) { pushHist(); toast('Linked: the right channel now follows the left. Ctrl+Z undoes it.'); S.R = clone(S.L); } S.edit = m; selectOnly(-1); update(true);
  });
  $('#msBtn').classList.toggle('on', S.ms);
}
document.querySelectorAll('#abSeg button').forEach(b => b.onclick = () => { if (b.dataset.s !== S.slot) setSlot(b.dataset.s); });
function setSlot(s) {
  if (!(S.slot === 'B' && S.cmp.flat)) S.slots[S.slot] = clone(snapObj());
  S.slot = s; let d = S.slots[s];
  if (s === 'B' && S.cmp.flat) d = { L: [], R: [], M: [], S: [], tilt: { mode: 'full', amt: 0 }, contrast: 0, ms: false, xf: { ...S.xf, on: false }, trim: S.trim };
  if (d) PSNAP.forEach(k => { if (d[k] !== undefined) S[k] = clone(d[k]); });
  S.edit = S.ms ? 'M' : (sameBands(S.L, S.R) ? 'linked' : 'L'); selectOnly(-1); update(true);
}
$('#abCopy').onclick = () => { const o = S.slot === 'A' ? 'B' : 'A'; S.slots[o] = clone(snapObj()); toast(`Copied ${S.slot} → ${o}`); };
// while B is showing, step out to A and back so B's own EQ is saved (or restored) and the flat reference takes effect at once
$('#cmpFlat').onchange = e => { const flat = e.target.value === 'flat', onB = S.slot === 'B'; if (flat === S.cmp.flat) return; if (onB) setSlot('A'); S.cmp.flat = flat; if (onB) { setSlot('B'); if (flat) toast('B is now a flat reference'); } else update(false); };
$('#cmpMatch').onclick = () => { S.cmp.match = !S.cmp.match; update(false); };
$('#cmpWeight').onchange = e => { S.cmp.weight = e.target.value; update(false); };
$('#cmpProg').onchange = e => { S.cmp.prog = e.target.value; update(false); };
$('#cmpOff').onchange = e => { S.cmp.offset = +e.target.value || 0; update(false); };
// preamp: dragging the slider takes over from Auto; Auto recalculates it from the peak boost
$('#preSl').onpointerdown = () => pushHist();
$('#preSl').oninput = e => { S.autoPre = false; S.trim = +e.target.value; update(false); };
$('#preN').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) { pushHist(); S.autoPre = false; S.trim = clamp(Math.round(v * 10) / 10, -60, 20); } update(false); }; $('#preN').onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') e.target.blur(); };
$('#autoBtn').onclick = () => { pushHist(); if (S.autoPre) S.trim = +autoPreGain().toFixed(1); S.autoPre = !S.autoPre; update(false); };
$('#vol').oninput = e => { S.vol = +e.target.value; update(false); };
$('#vol').ondblclick = () => { S.vol = 0; update(false); };
$('#muteBtn').onclick = () => { S.mute = !S.mute; update(false); };
$('#bypassBtn').onclick = () => { S.bypass = !S.bypass; update(false); };
// squig.link's "Y-axis scale" button: cycles the total dB shown (default 40 dB)
$('#yScale').onclick = () => { const spans = [20, 30, 40, 50], i = spans.indexOf(S.range * 2); S.range = spans[(i + 1) % spans.length] / 2; update(false); };
$('#tolBtn').onclick = () => { if (boundsOk()) { S.tol = !S.tol; update(false); } else loadBounds(); };
$('#smoothSel').onchange = e => { S.smooth = +e.target.value; update(false); };
// normalise like squig.link: "dB" levels every curve to the same average, "Hz" matches them at one frequency
['db', 'hz'].forEach(k => {
  const box = $(k === 'db' ? '#nzDb' : '#nzHz'), inp = $(k === 'db' ? '#normDb' : '#normHz');
  const set = v => { if (k === 'db') S.normDb = clamp(Math.round(v * 10) / 10, 10, 120); else S.normHz = clamp(Math.round(v), 50, 15000); S.normMode = k; update(true); };
  const step = d => { const cur = k === 'db' ? S.normDb : S.normHz; set(k === 'db' ? cur + d : cur + d * (cur < 200 ? 10 : cur < 1000 ? 50 : 100)); };
  box.querySelector('.m').onclick = () => { S.normMode = k; update(true); };
  inp.onfocus = () => inp.select(); inp.onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) set(v); else update(true); };
  inp.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') inp.blur(); if (e.key === 'ArrowUp') { e.preventDefault(); step(1); } if (e.key === 'ArrowDown') { e.preventDefault(); step(-1); } };
  box.querySelectorAll('.ar button').forEach(b => b.onclick = () => step(+b.dataset.d));
  box.onwheel = e => { e.preventDefault(); step(e.deltaY < 0 ? 1 : -1); };
});
const ZOOMS = { zBass: [20, 400], zMids: [200, 6000], zTreble: [2000, 20000] };
Object.keys(ZOOMS).forEach(id => $('#' + id).onclick = () => { const z = ZOOMS[id]; S.xr = (S.xr[0] === z[0] && S.xr[1] === z[1]) ? [20, 20000] : z.slice(); update(false); });
$('#lblBtn').onclick = () => { S.labels = !S.labels; update(false); };
$('#flatBtn').onclick = () => { if (!S.target) return toast('Load a target first'); S.flat = !S.flat; update(false); };
// Recolor steps every curve to the next colour in the palette, so repeated clicks cycle back to where you started
$('#recolor').onclick = () => { S.meas.forEach((m, i) => { const k = MCOLORS.indexOf(m.color); m.color = MCOLORS[(k < 0 ? i : k + 1) % MCOLORS.length]; }); update(true); };
$('#shot').onclick = async () => {
  try { const c = document.createElement('canvas'); c.width = cv.width; c.height = cv.height; const x = c.getContext('2d'); x.fillStyle = css('--graphbg'); x.fillRect(0, 0, c.width, c.height); x.drawImage(cv, 0, 0);
    const blob = await new Promise(r => c.toBlob(r, 'image/png')); await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]); toast('Graph copied to the clipboard'); } catch (e) { toast('Could not copy the graph'); }
};
$('#gSquig').onclick = () => squigOpen();
$('#gImport').onclick = e => popMenu(e.currentTarget, [
  ['Measurement…', 'A headphone\'s frequency response (.txt / .csv)', () => importMeasFile()],
  ['Target…', 'A target curve such as Harman, to aim Auto-EQ at', () => importTargetFile()],
  ['EQ filters…', 'Equalizer APO, Peace, AutoEQ or squig.link filter text', () => importFilters()]]);
// drop files anywhere on the window: filter lists become the EQ; curves become a target (if the name says so) or a measurement
const looksLikeTarget = n => /target|harman|\bdf\b|diffuse|free.?field|iso.?11904|\bief\b/i.test(n);
async function importDropped(f) {
  const cfg = parseConfig(f.text); if (cfg.L.length || cfg.R.length) return importFilters(f);
  if (parseFR(f.text).length < 10) return toast(f.name + ': no frequency response or filters found');
  const r = await modal({ title: 'Import ' + f.name, html: '<p>Is this a measurement of a headphone, or a target to aim for?</p>', buttons: [{ label: 'Cancel', value: false }, { label: 'Measurement', value: 'meas', primary: !looksLikeTarget(f.name) }, { label: 'Target', value: 'target', primary: looksLikeTarget(f.name) }] });
  if (r === 'meas') importMeasFile(f); else if (r === 'target') importTargetFile(f);
}
document.addEventListener('dragover', e => { if (e.dataTransfer && [...e.dataTransfer.types].includes('Files')) { e.preventDefault(); $('#graph').classList.add('dropping'); } });
document.addEventListener('dragleave', e => { if (!e.relatedTarget) $('#graph').classList.remove('dropping'); });
document.addEventListener('drop', async e => {
  e.preventDefault(); $('#graph').classList.remove('dropping');
  for (const file of [...(e.dataTransfer ? e.dataTransfer.files : [])]) { if (file.size > 20 * 1024 * 1024) { toast(file.name + ' is too large'); continue; } await importDropped({ name: file.name, text: await file.text() }); }
});
// theme: "dark", "light" or "system" (follows the Windows light/dark setting live)
const isLight = () => S.theme === 'light' || (S.theme === 'system' && !matchMedia('(prefers-color-scheme: dark)').matches);
$('#themeBtn').onclick = () => { S.theme = isLight() ? 'dark' : 'light'; applyTheme(); update(false); };
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => { if (S.theme === 'system') { applyTheme(); update(false); } });
function applyTheme() { const lt = isLight(); document.body.classList.toggle('light', lt); $('#themeBtn').textContent = lt ? '☀' : '☾'; applyAppearance(); }
const ACCENTS = {
  white: { name: 'White', dark: ['#f2f2f3', '#26262a', '#0e0e10'], light: ['#1b1b1d', '#e9e9eb', '#ffffff'] },
  blue: { name: 'Blue', dark: ['#6ea8ff', '#1c2a44', '#06101f'], light: ['#2563eb', '#dbe7ff', '#ffffff'] },
  green: { name: 'Green', dark: ['#6fd08c', '#1a3324', '#07150d'], light: ['#15803d', '#d7f0df', '#ffffff'] },
  amber: { name: 'Amber', dark: ['#f0b450', '#3a2d14', '#1a1204'], light: ['#b45309', '#fdebc8', '#ffffff'] },
  rose: { name: 'Rose', dark: ['#ff8fb1', '#3a1c27', '#1f0a12'], light: ['#be185d', '#fbd9e6', '#ffffff'] }
};
// the Windows accent colour (Settings > Personalization > Colors), made readable on both themes
const hex2rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16)), rgb2hex = c => '#' + c.map(v => Math.round(clamp(v, 0, 255)).toString(16).padStart(2, '0')).join('');
const mixc = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t), lumc = c => (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255;
function sysAccentVals(light) {
  let c = hex2rgb(S.sysAccent || '#0078d4'); if (!light && lumc(c) < 0.45) c = mixc(c, [255, 255, 255], 0.35); if (light && lumc(c) > 0.75) c = mixc(c, [0, 0, 0], 0.3);
  return [rgb2hex(c), rgb2hex(mixc(light ? [255, 255, 255] : [21, 21, 23], c, light ? 0.16 : 0.24)), lumc(c) > 0.6 ? '#0e0e10' : '#ffffff'];
}
ACCENTS.system = { name: 'Windows accent colour', get dark() { return sysAccentVals(false); }, get light() { return sysAccentVals(true); } };
api.systemAccent().then(c => { S.sysAccent = c; if (S.accent === 'system') applyAppearance(); });
api.onAccent(c => { S.sysAccent = c; if (S.accent === 'system') applyAppearance(); });
function applyAppearance() {
  const v = (ACCENTS[S.accent] || ACCENTS.white)[isLight() ? 'light' : 'dark'], st = document.body.style;
  if (!S.accent || S.accent === 'white') ['--acc', '--accbg', '--onacc'].forEach(k => st.removeProperty(k)); else { st.setProperty('--acc', v[0]); st.setProperty('--accbg', v[1]); st.setProperty('--onacc', v[2]); }
  api.setZoom(S.zoom || 1); if (typeof draw === 'function' && W) draw();
}
$('#settingsBtn').onclick = () => openSettings();
document.addEventListener('keydown', e => {
  if (e.target.tagName === 'INPUT' || e.target.tagName === 'SELECT') return;
  if ($('#modalRoot').children.length) return; // a dialog is open: don't edit the bands behind it
  if (e.ctrlKey && e.key.toLowerCase() === 'z') { e.preventDefault(); undo(); }
  else if (e.ctrlKey && e.key.toLowerCase() === 'y') { e.preventDefault(); redo(); }
  else if (e.ctrlKey && e.key.toLowerCase() === 'a') { e.preventDefault(); S.msel = new Set(act().map((_, i) => i)); S.sel = act().length - 1; update(false); }
  else if (e.key === 'Delete' && S.msel.size && !S.lockEdit) { pushHist(); const a = act(); a.splice(0, a.length, ...a.filter((_, i) => !S.msel.has(i))); selectOnly(-1); changed(); }
  else if (e.key === 'Escape') { selectOnly(-1); S.mk.arm = null; update(false); }
});
api.onTray(cmd => { if (cmd === 'bypass') S.bypass = !S.bypass; if (cmd === 'mute') S.mute = !S.mute; update(false); });

/* ================= main update ================= */
let saveT = 0;
function update(full = true) {
  const n = act().length; S.msel = new Set([...S.msel].filter(i => i < n)); if (S.sel >= n || !S.msel.has(S.sel)) S.sel = S.msel.size ? [...S.msel].pop() : -1;
  renderList(); renderSeg(); updatePopup(); draw();
  document.body.classList.toggle('locked', S.lockEdit);
  $('#lockBtn').classList.toggle('on', S.lockEdit); $('#lockBtn').textContent = S.lockEdit ? '🔒' : '🔓';
  $('#tolBtn').classList.toggle('on', S.tol && boundsOk()); $('#tolBtn').classList.toggle('dim', !boundsOk() && !!S.site && !S.site.bounds); $('#yScale').textContent = 'Y-axis scale: ' + Math.round(S.range * 2) + 'dB'; $('#smoothSel').value = S.smooth;
   $('#lblBtn').classList.toggle('on', S.labels); $('#flatBtn').classList.toggle('on', S.flat && !!S.target); $('#flatBtn').disabled = !S.target;
  $('#nzDb').classList.toggle('on', S.normMode === 'db'); $('#nzHz').classList.toggle('on', S.normMode !== 'db'); if (document.activeElement !== $('#normDb')) $('#normDb').value = S.normDb; if (document.activeElement !== $('#normHz')) $('#normHz').value = S.normHz;
  Object.keys(ZOOMS).forEach(id => $('#' + id).classList.toggle('on', S.xr[0] === ZOOMS[id][0] && S.xr[1] === ZOOMS[id][1]));
  document.querySelectorAll('#abSeg button').forEach(b => b.classList.toggle('on', b.dataset.s === S.slot));
  $('#cmpFlat').value = S.cmp.flat ? 'flat' : 'slot'; $('#cmpMatch').classList.toggle('on', S.cmp.match); $('#cmpWeight').value = S.cmp.weight; $('#cmpProg').value = S.cmp.prog || 'iec'; $('#cmpOff').value = S.cmp.offset;
  const cg = cmpGain(); $('#cmpGain').textContent = S.slot === 'B' ? (cg >= 0 ? '+' : '') + cg.toFixed(1) + ' dB' : '—';
  $('#muteBtn').className = 'big mute' + (S.mute ? ' on' : ''); $('#bypassBtn').className = 'big' + (S.bypass ? ' on' : '');
  { const pv = S.autoPre ? autoPreGain() : S.trim; $('#preSl').value = pv; if (document.activeElement !== $('#preN')) $('#preN').value = pv.toFixed(1); $('#autoBtn').classList.toggle('on', S.autoPre); } $('#vol').value = S.vol; $('#volV').textContent = S.vol.toFixed(1) + ' dB';
  $('#undoBtn').disabled = !hist.length; $('#redoBtn').disabled = !redoS.length;
  const dirty = S.preset && S.presetHash !== hashNow(); $('#dirty').style.display = dirty ? 'inline-block' : 'none'; $('#presetUpdate').disabled = !S.preset;
  { const mm = S.preset ? presetMismatch(presets()[S.preset]) : null, pw = $('#presetWarn'); pw.style.display = mm ? 'inline-block' : 'none'; if (mm) pw.title = 'This preset was made for ' + mm.made.join(', ') + ', but ' + mm.now.join(', ') + ' is loaded'; }
  if (full && window.renderTab && S.tab !== 'bands' && !(document.activeElement && document.activeElement.closest && document.activeElement.closest('#tabpane') && document.activeElement.type === 'range')) renderTab();
  paintStatus(); api.trayState({ bypass: S.bypass, mute: S.mute }); scheduleWrite();
  clearTimeout(saveT); saveT = setTimeout(persist, 400);
}
const PERSIST = ['L', 'R', 'M', 'S', 'edit', 'ms', 'trim', 'vol', 'autoPre', 'ahrExport', 'ctl', 'range', 'theme', 'tol', 'smooth', 'tilt', 'contrast', 'polarity', 'mono', 'xf', 'mute', 'bypass', 'matchOpt', 'ttilt', 'flat', 'normHz', 'normMode', 'normDb', 'xr', 'showEQ', 'showEQover', 'showResult', 'labels', 'tgtOn', 'site', 'accent', 'zoom', 'lineW', 'cmp', 'preset', 'presetHash', 'tab', 'closeToTray', 'trayNoticeShown'];
function persist() {
  try {
    const o = {}; PERSIST.forEach(k => o[k] = S[k]);
    o.meas = S.meas.map(m => ({ ...m, data: Array.from(m.data, v => +v.toFixed(2)) })); o.target = S.target ? { off: S.target.off || 0, name: S.target.name, data: Array.from(S.target.data, v => +v.toFixed(2)) } : null;
    o.nz2 = 1; o.ui2 = 1; o.ui4 = 1; o.bounds = S.bounds ? { up: Array.from(S.bounds.up, v => +v.toFixed(2)), lo: Array.from(S.bounds.lo, v => +v.toFixed(2)), df: Array.from(S.bounds.df, v => +v.toFixed(2)), src: S.bounds.src } : null; o.conv = { path: S.conv.path, name: S.conv.name, on: S.conv.on, swap: S.conv.swap };
    store.set('state', o);
  } catch {}
}
function restore() {
  const o = store.get('state');
  if (o) { PERSIST.forEach(k => { if (o[k] !== undefined) S[k] = o[k]; }); S.meas = (o.meas || []).map(m => ({ ...m, data: Float64Array.from(m.data) })); S.meas.forEach((m, i) => { if (!MCOLORS.includes(m.color)) m.color = MCOLORS[i % MCOLORS.length]; }); /* old grey curves get real colours back */ S.target = o.target ? { off: o.target.off || 0, name: o.target.name, data: Float64Array.from(o.target.data) } : null; if (!o.ui4 && !S.ms && !sameBands(S.L, S.R)) { S.R = clone(S.L); S.edit = 'linked'; } /* one-time: start linked, as asked */ if (!o.ui2) { S.matchOpt.indep = false; if (!S.ms && sameBands(S.L, S.R)) S.edit = 'linked'; } /* linked editing is the default */ if (!o.nz2) { S.normMode = 'db'; S.normDb = 40; S.normHz = 500; } /* one-time reset to squig.link's defaults */ if (o.bounds) S.bounds = { up: Float64Array.from(o.bounds.up), lo: Float64Array.from(o.bounds.lo), df: Float64Array.from(o.bounds.df), src: o.bounds.src }; if (o.conv) Object.assign(S.conv, o.conv); }
  else { S.L = [defaultBand(60), defaultBand(1000), defaultBand(8000)]; S.R = clone(S.L); }
  if (S.tab === undefined) S.tab = 'bands';
}
restore(); applyTheme(); fillPresets();
// closing the window: hide to the tray (the EQ keeps running either way: Equalizer APO applies it), or quit
if (api.setCloseToTray) api.setCloseToTray(S.closeToTray !== false);
window.closeWindow = async () => {
  if (S.closeToTray !== false && !S.trayNoticeShown) {
    const r = await modal({ title: 'Sculpt EQ keeps running in the tray', html: '<p>Closing the window hides Sculpt EQ to the system tray (by the clock). Click the tray icon to bring it back, or right-click it and choose <b>Quit</b>.</p><p>Your EQ stays on either way: Equalizer APO applies it, even when Sculpt EQ is not running. You can change what closing does in Settings.</p>', buttons: [{ label: 'Quit instead', value: 'quit' }, { label: 'OK', primary: true, value: 'ok' }] });
    if (!r) return;
    S.trayNoticeShown = true; if (r === 'quit') { S.closeToTray = false; if (api.setCloseToTray) await api.setCloseToTray(false); }
  }
  clearTimeout(saveT); persist(); if (api.win) api.win.close();
};
// save the session before the window hides or the app quits (instead of waiting for the usual short delay)
document.addEventListener('visibilitychange', () => { if (document.hidden) { clearTimeout(saveT); persist(); } });
if (api.onBeforeQuit) api.onBeforeQuit(() => { clearTimeout(saveT); persist(); });
new ResizeObserver(resize).observe($('#gcv')); resize(); update(true);
if (window.initPanels) initPanels();
refreshApo().then(() => { if (apoSt.exists && apoSt.writable) doWrite(); });
