'use strict';
/* ================= EQ by ear (loudness matching) =================
   For people who can't tell a change in pitch from a change in loudness (so sweeps don't work for them):
   only loudness is ever compared. A 1 kHz reference band and a test band of noise alternate; the listener
   moves the test band's level until both sound equally loud. Comparing those settings with the ISO 226
   equal-loudness contours shows where the headphone is too quiet or too loud, and Auto-EQ turns that into filters. */
const EAR = { freqs: [63, 125, 250, 500, 2000, 3150, 4000, 6300, 8000, 10000], phon: 70, ref: 1000 };

function earAudio(level) {
  const ac = new AudioContext(), master = ac.createGain(), buf = pinkBuf(ac);
  master.gain.value = Math.pow(10, Math.min(level, -12) / 20) * 3; // narrow bands carry ~1/30 of the noise's power
  master.connect(ac.destination);
  const band = f => { // 1/3-octave band of pink noise, silent until scheduled
    const src = ac.createBufferSource(); src.buffer = buf; src.loop = true; let node = src;
    const fs = [0, 1].map(() => { const b = ac.createBiquadFilter(); b.type = 'bandpass'; b.frequency.value = f; b.Q.value = 4.32; node.connect(b); node = b; return b; });
    const g = ac.createGain(); g.gain.value = 0; node.connect(g); g.connect(master); src.start(); return { g, fs };
  };
  const ref = band(EAR.ref), test = band(EAR.freqs[0]);
  let testGain = 1, timer = 0, next = 0;
  const CYCLE = 1.7, ON = 0.55, GAP = 0.25, RAMP = 0.03;
  const pulse = (g, t, v) => { g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(v, t + RAMP); g.gain.setValueAtTime(v, t + ON - RAMP); g.gain.linearRampToValueAtTime(0, t + ON); };
  const schedule = () => { while (next < ac.currentTime + 2) { pulse(ref.g, next, 1); pulse(test.g, next + ON + GAP, testGain); next += CYCLE; } };
  return {
    play() { if (timer) return; ac.resume(); next = ac.currentTime + 0.1; schedule(); timer = setInterval(schedule, 250); },
    stop() { clearInterval(timer); timer = 0; [ref.g, test.g].forEach(x => { x.gain.cancelScheduledValues(0); x.gain.setValueAtTime(0, ac.currentTime); }); },
    get playing() { return !!timer; },
    set(f, db) { // new frequency or level for the test band: restart the pattern so the change is heard at once
      test.fs.forEach(b => b.frequency.setValueAtTime(f, ac.currentTime)); testGain = Math.pow(10, db / 20);
      if (timer) { this.stop(); this.play(); }
    },
    close() { this.stop(); ac.close(); }
  };
}

// correction (dB) at each matched frequency: positive where the headphone is quieter than equal loudness predicts
function earCorrection(matched) {
  const d = f => equalLoudness(f, EAR.phon) - equalLoudness(EAR.ref, EAR.phon); // how much more a band needs to sound as loud as 1 kHz
  return Object.entries(matched).map(([f, g]) => [+f, g - d(+f)]).concat([[EAR.ref, 0]]).sort((a, b) => a[0] - b[0]);
}

async function earMatchOpen() {
  if (S.lockEdit) return toast('Editing is locked');
  if (G.playing) genStop();
  const st = { i: 0, adj: {}, cur: 0 }, audio = earAudio(G.level);
  const html = `<p class="note">You'll hear two short sounds over and over: first a <b>reference</b>, then a <b>test</b> sound. They have different pitches. <b>Ignore the pitch</b> and only judge which is louder. Move the slider until they sound <b>equally loud</b>, then press <i>Next</i>.</p>
  <p class="note">Your EQ is switched off while you do this. Keep your normal listening volume and don't change it until the end. Keys: left and right arrows adjust (Shift for bigger steps), Enter goes to the next step, Space plays or pauses. Press Play when you're ready.</p>
  <div class="earstep"><span id="eaN"></span><b id="eaF"></b></div>
  <div class="earrow"><span>quieter</span><input type="range" id="eaSl" min="-24" max="24" step="0.5"><span>louder</span><b id="eaV"></b></div>
  <div class="abxbar"><button id="eaPlay" class="key"></button><button id="eaBack">Back</button><button id="eaSkip">Skip this one</button><button id="eaNext" class="pri">Equally loud, next</button></div>
  <div id="eaDone" style="display:none"><p id="eaSum" class="note"></p>
    <div class="frow"><label>Strength</label><input type="range" id="eaStr" min="20" max="100" step="5" value="70"><b id="eaStrV">70%</b></div>
    <label class="chk"><input type="checkbox" id="eaKeep"> Keep my existing filters (add on top)</label>
    <p class="note">The result makes every band about equally loud according to the ISO 226 equal-loudness contours at ${EAR.phon} phon. Most people like a little more bass than that: add some with Tilt on the Tone tab. It is only as good as your matching, so if it sounds odd, run it again.</p>
    <div class="abxbar"><button id="eaApply" class="pri">Apply EQ</button></div></div>`;
  S.earTest = true; doWrite();
  const done = modal({ title: 'EQ by ear', html, wide: true, sticky: true, buttons: [{ label: 'Close', value: false }] });
  const root = document.querySelector('#modalRoot .ovl:last-child'), q = s => root.querySelector(s);
  const paint = () => {
    const fin = st.i >= EAR.freqs.length; q('#eaDone').style.display = fin ? '' : 'none';
    ['#eaSl', '#eaNext', '#eaSkip', '#eaPlay'].forEach(s => { q(s).disabled = fin; });
    q('#eaBack').disabled = st.i === 0;
    q('#eaPlay').innerHTML = audio.playing ? ic('pause') + 'Pause' : ic('play') + 'Play'; q('#eaPlay').classList.toggle('on', audio.playing);
    if (fin) { audio.stop(); q('#eaN').textContent = 'Done'; q('#eaF').textContent = Object.keys(st.adj).length + ' of ' + EAR.freqs.length + ' bands matched'; q('#eaPlay').innerHTML = ic('play') + 'Play'; summary(); return; }
    const f = EAR.freqs[st.i]; q('#eaN').textContent = `Step ${st.i + 1} of ${EAR.freqs.length}`; q('#eaF').textContent = 'Test sound: ' + fmtF(f) + ' (reference 1 kHz)';
    q('#eaSl').value = st.cur; q('#eaV').textContent = (st.cur > 0 ? '+' : '') + st.cur.toFixed(1) + ' dB';
  };
  const go = i => { st.i = clamp(i, 0, EAR.freqs.length); st.cur = st.adj[EAR.freqs[st.i]] ?? 0; if (st.i < EAR.freqs.length) audio.set(EAR.freqs[st.i], st.cur); paint(); };
  const setCur = v => { st.cur = clamp(Math.round(v * 2) / 2, -24, 24); audio.set(EAR.freqs[st.i], st.cur); paint(); };
  let result = null, realClose = null;
  const summary = () => {
    const corr = earCorrection(st.adj); if (corr.length < 3) { q('#eaSum').textContent = 'Match at least two bands to get an EQ.'; q('#eaApply').disabled = true; return; }
    q('#eaApply').disabled = false;
    const pts = corr.map(([f, c]) => [f, clamp(c, -10, 10)]), curve = smooth(gridRaw(pts), 3), str = +q('#eaStr').value / 100;
    result = fitBands(Float64Array.from(curve, v => -v), new Float64Array(NG), [], 6, true, [40, 12000], str);
    q('#eaSum').textContent = 'Your headphone, compared with equal loudness: ' + corr.filter(([f]) => f !== EAR.ref).map(([f, c]) => `${fmtF(f)} ${c > 0 ? '+' : ''}${c.toFixed(1)}`).join(', ') + ' dB. The EQ below uses ' + result.bands.length + ' filters.';
  };
  q('#eaSl').oninput = e => setCur(+e.target.value);
  q('#eaPlay').onclick = () => { audio.playing ? audio.stop() : audio.play(); paint(); };
  q('#eaNext').onclick = () => { st.adj[EAR.freqs[st.i]] = st.cur; go(st.i + 1); };
  q('#eaSkip').onclick = () => { delete st.adj[EAR.freqs[st.i]]; go(st.i + 1); };
  q('#eaBack').onclick = () => go(st.i - 1);
  q('#eaStr').oninput = e => { q('#eaStrV').textContent = e.target.value + '%'; summary(); };
  q('#eaApply').onclick = () => {
    if (!result || !result.bands.length) return toast('Nothing to change: every band already sounded about right');
    pushHist(); const a = act(), keep = q('#eaKeep').checked ? a.slice() : [];
    a.splice(0, a.length, ...keep.concat(result.bands).sort((x, y) => x.f - y.f)); selectOnly(-1); realClose(true); changed();
    toast(`EQ by ear: added ${result.bands.length} filters. Ctrl+Z undoes it.`);
  };
  const key = e => {
    if (e.target.tagName === 'INPUT' && e.target.type !== 'range') return;
    if (e.key === 'ArrowRight' || e.key === 'ArrowUp') { e.preventDefault(); setCur(st.cur + (e.shiftKey ? 2 : 0.5)); }
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') { e.preventDefault(); setCur(st.cur - (e.shiftKey ? 2 : 0.5)); }
    else if (e.key === 'Enter' && st.i < EAR.freqs.length) { e.preventDefault(); q('#eaNext').click(); }
    else if (e.key === ' ') { e.preventDefault(); q('#eaPlay').click(); }
  };
  document.addEventListener('keydown', key);
  // closing mid-way asks first, so ten steps of matching aren't lost to one click
  realClose = root.close; root.close = async v => { const n = Object.keys(st.adj).length; if (v === false && n && st.i < EAR.freqs.length && !(await modal({ title: 'Stop EQ by ear?', html: `<p>You've matched ${n} of ${EAR.freqs.length} bands. Stopping throws those away.</p>`, buttons: [{ label: 'Keep going', value: false }, { label: 'Stop', primary: true, value: true }] }))) return; realClose(v); };
  go(0); paint(); // starts paused: the listener sets their volume and presses Play
  await done;
  document.removeEventListener('keydown', key); audio.close(); S.earTest = false; doWrite();
}
