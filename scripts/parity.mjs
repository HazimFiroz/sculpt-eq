// Compares the Rust DSP (through ui/dsp.js + WebAssembly) with the 0.2.x JavaScript DSP it replaces.
// Usage: node scripts/parity.mjs <path to the old dsp.js>
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const stubs = () => ({ document: { querySelector: () => null, addEventListener() {} }, window: {}, atob, TextEncoder, TextDecoder, WebAssembly, console, Math, Float64Array, Array, JSON });
const load = (files, exportNames) => {
  const ctx = vm.createContext(stubs());
  vm.runInContext(files.map(f => readFileSync(f, 'utf8')).join('\n;\n').replaceAll("'use strict';", '') + `\n;globalThis.__x = { ${exportNames.join(',')} };`, ctx);
  return ctx.__x;
};
const names = ['GRID', 'sumCurve', 'bandCurve', 'smooth', 'parseFR', 'gridFromPts', 'roughness', 'phonOffset', 'weightedLevel', 'fitBands'];
const oldD = load([process.argv[2]], names);
const newD = load(['ui/dsp_wasm.js', 'ui/dsp.js'], names);

let worst = 0, fails = 0;
const cmp = (label, a, b, tol) => {
  const A = typeof a === 'number' ? [a] : Array.from(a), B = typeof b === 'number' ? [b] : Array.from(b);
  let d = A.length === B.length ? 0 : Infinity;
  for (let i = 0; i < Math.min(A.length, B.length); i++) d = Math.max(d, Math.abs(A[i] - B[i]));
  worst = Math.max(worst, d === Infinity ? 0 : d);
  const ok = d <= tol; if (!ok) fails++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${label.padEnd(36)} max diff ${d === Infinity ? 'length mismatch' : d.toExponential(2)}`);
};
const bands = [
  { on: true, t: 'PK', f: 1000, g: 6, q: 1 }, { on: true, t: 'LSC', f: 105, g: 4.5, q: 0.7 }, { on: true, t: 'HSC', f: 8000, g: -3, q: 0.7 },
  { on: true, t: 'LP', f: 18000, g: 0, q: 0.707 }, { on: true, t: 'HP', f: 25, g: 0, q: 0.5 }, { on: true, t: 'BP', f: 300, g: 0, q: 2 },
  { on: true, t: 'NO', f: 60, g: 0, q: 5 }, { on: true, t: 'AP', f: 500, g: 0, q: 1 }, { on: false, t: 'PK', f: 200, g: 9, q: 1 }, { on: true, t: 'TILT', slope: 0.7 }
];
cmp('GRID', oldD.GRID, newD.GRID, 1e-9);
// libm vs V8 sin/cos: differences of ~1e-8 dB in deep notches
cmp('sumCurve (all filter types)', oldD.sumCurve(bands), newD.sumCurve(bands), 1e-6);
cmp('bandCurve', oldD.bandCurve(bands[1]), newD.bandCurve(bands[1]), 1e-6);
const fr = 'Frequency,dB\n' + Array.from({ length: 300 }, (_, i) => { const f = 20 * Math.pow(1000, i / 299); return `${f.toFixed(3)}, ${(5 * Math.sin(i / 7) + (f > 2000 ? 4 * Math.sin(i * 1.3) : 0)).toFixed(3)}`; }).join('\n');
const po = oldD.parseFR(fr), pn = newD.parseFR(fr);
cmp('parseFR', po.flat(), pn.flat(), 1e-12);
const mo = oldD.gridFromPts(po), mn = newD.gridFromPts(pn);
cmp('gridFromPts', mo, mn, 1e-9);
cmp('smooth 1/12 oct', oldD.smooth(mo, 12), newD.smooth(mn, 12), 1e-9);
cmp('roughness', oldD.roughness(mo), newD.roughness(mn), 1e-9);
cmp('phonOffset 40 phon', oldD.phonOffset(mo, 40), newD.phonOffset(mn, 40), 1e-6);
cmp('phonOffset 75 phon', oldD.phonOffset(mo, 75), newD.phonOffset(mn, 75), 1e-6);
const eq = newD.sumCurve(bands.slice(0, 3));
for (const w of ['K', 'A', 'none']) cmp(`weightedLevel ${w} (pink)`, oldD.weightedLevel(eq, w), newD.weightedLevel(eq, w, 'pink'), 1e-9);
console.log(`     weightedLevel K, IEC 60268-1 vs pink: ${newD.weightedLevel(eq, 'K', 'iec').toFixed(2)} vs ${newD.weightedLevel(eq, 'K', 'pink').toFixed(2)} dB (expected to differ)`);
const target = new Float64Array(480);
const fo = oldD.fitBands(mo, target, [], 8, true, [20, 20000], 1), fn = newD.fitBands(mn, target, [], 8, true, [20, 20000], 1);
cmp('fitBands error after', fo.after, fn.after, 1e-6);
cmp('fitBands bands (f, g, q)', fo.bands.flatMap(b => [b.f, b.g, b.q]), fn.bands.flatMap(b => [b.f, b.g, b.q]), 1e-6);
const t0 = performance.now(); for (let i = 0; i < 20; i++) oldD.fitBands(mo, target, [], 10, true, [20, 20000], 1); const t1 = performance.now();
for (let i = 0; i < 20; i++) newD.fitBands(mn, target, [], 10, true, [20, 20000], 1); const t2 = performance.now();
console.log(`     Auto-EQ, 10 bands: JavaScript ${((t1 - t0) / 20).toFixed(1)} ms, Rust/WebAssembly ${((t2 - t1) / 20).toFixed(1)} ms per fit`);
console.log(fails ? `${fails} mismatches` : 'all outputs match');
process.exit(fails ? 1 : 0);
