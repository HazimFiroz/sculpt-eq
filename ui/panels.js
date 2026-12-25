'use strict';
/* ================= measurements ================= */
// ids must stay unique across restarts: curves restored from the last session already use 1..n
let measId = 1 + S.meas.reduce((a, m) => Math.max(a, +m.id || 0), 0);
S.meas.forEach(m => { if (!m.id) m.id = measId++; });
function addMeas(name, pts, ch, src) {
  const data = gridFromPts(pts), rough = roughness(data);
  S.meas.push({ id: measId++, name, data, ch: ch || 'both', on: true, res: true, color: (CSCHEMES[S.cscheme] || CSCHEMES.steel).c[S.meas.length % 6][0], pre: rough < 0.25, off: 0, src: src ? src.base : null, srcName: src ? src.name : null, site: src && src.dir ? { dir: src.dir, sides: src.sides, nSamples: src.nSamples } : null, item: src && src.item ? { file: src.item.file, name: src.item.name, title: src.item.title, variant: src.item.variant } : null });
}
async function importMeasFile(file) {
  const f = file || await api.openFile('Import measurement (squig.link .txt/.csv export)'); if (!f) return;
  const pts = parseFR(f.text); if (pts.length < 20) return toast('Could not read frequency response data');
  const nm = f.name.replace(/\.(txt|csv)$/i, ''); const ch = / R$/i.test(nm) ? 'R' : / L$/i.test(nm) ? 'L' : 'both';
  addMeas(nm, pts, ch); toast(`Loaded ${nm}. Click its name on the graph to hide it, or its × to remove it.`); update(true); if (S.tab === 'meas') renderTab();
}
async function importTargetFile(file) {
  const f = file || await api.openFile('Import target curve (e.g. a Harman .txt from squig.link)'); if (!f) return;
  const pts = parseFR(f.text); if (pts.length < 10) return toast('Could not read target data');
  S.target = { name: f.name.replace(/\.(txt|csv)$/i, '').replace(/\s*target$/i, ''), data: gridFromPts(pts), off: 0 }; S.tgtOn = true; toast('Target loaded: ' + S.target.name); update(true); if (S.tab === 'meas') renderTab();
}
function runAutoEQ(opts) {
  opts = opts || {};
  if (S.lockEdit) return toast('Editing is locked');
  if (opts.base) ['L', 'R', 'M', 'S'].forEach(k => { S[k] = clone(opts.base[k]); }); // live re-fit starts from the EQ as it was before the fit
  const vis = S.meas.filter(m => m.on); if (!vis.length) return toast('Import a measurement first');
  if (visibleHeadphoneCount() > 1) return toast('Several headphones are visible. Hide all but the one you want to correct, then run Auto-EQ.');
  if (new Set(vis.map(m => m.src || 'unknown')).size > 1) return toast('The visible curves come from different databases (different rigs). Hide or remove one set before running Auto-EQ.');
  const o = S.matchOpt, tgt = tgtData() || new Float64Array(NG), mL = vis.find(m => m.ch === 'L'), mR = vis.find(m => m.ch === 'R');
  if (!opts.quiet) pushHist(); let info = '';
  const st = (o.strength == null ? 100 : o.strength) / 100;
  const sortf = a => a.sort((x, y) => x.f - y.f);
  if (o.indep && mL && mR && !S.ms) {
    const rl = fitBands(md(mL), tgt, o.preserve ? S.L : [], o.n, o.shelf, [o.lo || 20, o.hi || 20000], st), rr = fitBands(md(mR), tgt, o.preserve ? S.R : [], o.n, o.shelf, [o.lo || 20, o.hi || 20000], st);
    S.L = sortf((o.preserve ? S.L : []).concat(rl.bands)); S.R = sortf((o.preserve ? S.R : []).concat(rr.bands)); if (S.edit === 'linked') S.edit = 'L';
    info = `average gap L ${rl.before.toFixed(1)} → ${rl.after.toFixed(1)} dB, R ${rr.before.toFixed(1)} → ${rr.after.toFixed(1)} dB`;
  } else {
    const both = vis.filter(m => m.ch === 'both'), pool = both.length ? both : vis;
    const mds = pool.map(md), data = Float64Array.from(GRID, (_, i) => mds.reduce((a, d) => a + d[i], 0) / mds.length);
    const keep = act().slice(), r = fitBands(data, tgt, o.preserve ? keep : [], o.n, o.shelf, [o.lo || 20, o.hi || 20000], st), a = act();
    a.splice(0, a.length, ...sortf((o.preserve ? keep : []).concat(r.bands))); info = `average gap ${r.before.toFixed(1)} → ${r.after.toFixed(1)} dB${r.after > r.before * 0.8 ? ' (a small improvement: the target may have sharp steps this EQ can\'t follow)' : ''}`;
  }
  S.meas.forEach(m => { m.res = true; }); selectOnly(-1); changed(); S.autoSig = JSON.stringify([S.L, S.R, S.M, S.S]);
  if (!opts.quiet) toast(`${S.target ? 'Closer to ' + S.target.name : 'Flatter (no target loaded)'}: ${info}. Fine-tune the strength in the Curves tab.`);
}

/* ================= squig.link browser ================= */
async function fetchSiteTarget(site, name) {
  const rel = p => new URL(p.split('/').map(encodeURIComponent).join('/') + '.txt', site.base).href;
  const dirs = site.tdirs && site.tdirs.length ? site.tdirs : [site.dir + 'targets/', site.dir];
  for (const d of dirs) for (const n of [name + ' Target', name]) {
    try { const r = await api.fetchText(rel(d + n)); if (r.ok) { const pts = parseFR(r.text); if (pts.length > 10) return pts; } } catch {}
  }
  return null;
}
async function loadBounds() {
  const st = S.site && S.site.bounds;
  if (!st) return toast(S.site ? 'This site does not publish preference bounds' : 'Load a squig.link site that publishes preference bounds first (e.g. kr0mka.squig.link)');
  const cs = S.meas.filter(m => m.on && m.src); if (cs.length && !cs.some(m => m.src === S.site.base)) return toast('Your curves are from a different database than the one you last browsed, so its preference bounds would not apply. Open the curves\' own database in the squig.link browser first.');
  toast('Loading preference bounds…');
  const rel = p => new URL(p.split('/').map(encodeURIComponent).join('/') + '.txt', S.site.base).href;
  const get = async u => { const r = await api.fetchText(u); if (!r.ok) throw new Error(r.error || 'download failed'); return parseFR(r.text); };
  try {
    const [u, l] = await Promise.all([get(rel(st.dir + st.name + ' L')), get(rel(st.dir + st.name + ' R'))]);
    const dfp = await fetchSiteTarget(S.site, st.df); if (!dfp) throw new Error('base curve "' + st.df + '" not found');
    S.bounds = { up: gridRaw(u), lo: gridRaw(l), df: gridFromPts(dfp), src: S.site.base }; S.tol = true; update(true);
  } catch (e) { toast('Could not load preference bounds: ' + (e.message || e)); }
}
async function pickSiteTarget(name) {
  if (S.target && S.target.name === name) { S.target = null; update(true); if (S.tab === 'meas') renderTab(); return; }
  const pts = await fetchSiteTarget(S.site, name); if (!pts) return toast('Could not download target ' + name);
  S.target = { name, data: gridFromPts(pts), off: 0 }; S.tgtOn = true; update(true); if (S.tab === 'meas') renderTab();
}
function renderStrip() {
  const el = $('#tgtStrip'); const t = S.site && S.site.targets || [];
  if (!t.length) { el.style.display = 'none'; return; } el.style.display = '';
  const types = [...new Set(t.map(x => x.type))]; el.innerHTML = '';
  types.forEach(ty => {
    const g = document.createElement('div'); g.className = 'tg'; g.innerHTML = `<label>${esc((ty || 'Targets').toUpperCase())} TARGETS:</label>`;
    t.filter(x => x.type === ty).forEach(x => { const b = document.createElement('button'); b.textContent = x.name; if (S.target && S.target.name === x.name) b.className = 'on'; b.onclick = () => pickSiteTarget(x.name); g.append(b); });
    el.append(g);
  });
}

function squigBase(u) { // normalise whatever the user pasted into a site/database folder URL
  u = u.trim(); if (!/^https?:\/\//i.test(u)) u = 'https://' + u; let url; try { url = new URL(u); } catch { return null; }
  let p = url.pathname.replace(/\/[^\/]*\.[a-z0-9]+$/i, '/'); if (!p.endsWith('/')) p += '/';
  return 'https://' + url.host + p;
}
const sqDbCache = new Map(); // origin → every database found on that site this session
// squig.link keeps a master list of every site, so a short name like "kr0mka" (or "aden headphones") is enough
let _sqSites = null;
async function squigSites() {
  if (_sqSites) return _sqSites;
  try { const r = await api.fetchText('https://squig.link/squigsites.json'); _sqSites = r.ok ? JSON.parse(r.text) : []; } catch { _sqSites = []; }
  return _sqSites;
}
const sqSiteUrl = s => (s.urlType === 'root' ? 'https://squig.link' : s.urlType === 'altDomain' && s.altDomain ? s.altDomain : s.urlType === 'subdomain' ? 'https://' + s.username + '.squig.link' : 'https://squig.link/lab/' + s.username).replace(/\/$/, '');
async function squigResolve(text) {
  const t = (text || '').trim(); if (!t) return null;
  if (/[\/.:]/.test(t)) return squigBase(t); // already looks like an address
  const clean = x => x.toLowerCase().replace(/[^a-z0-9_-]/g, ''), sites = await squigSites();
  const find = k => sites.find(x => x.username.toLowerCase() === k) || sites.find(x => clean(x.name || '') === k);
  let hit = find(clean(t)), want = '';
  if (!hit) { const [first, ...rest] = t.split(/\s+/); hit = find(clean(first)); want = rest.join(' ').toLowerCase(); if (!hit) { const k = clean(first); return k ? squigBase('https://' + k + '.squig.link/') : null; } } // unknown name: they're all name.squig.link anyway
  const dbs = hit.dbs || [], db = (want && dbs.find(d => d.type.toLowerCase() === want || d.folder.replace(/\//g, '').toLowerCase() === want.replace(/\s+/g, ''))) || dbs.find(d => d.type === 'IEMs') || dbs[0]; // no database named: IEMs is what most people want
  return squigBase(sqSiteUrl(hit) + (db ? db.folder : '/'));
}
const squigVariants = (name, file, side) => [`${file} ${side}.txt`, `${file}_${side}.txt`, `${file}${side}.txt`, `${name} ${side}.txt`];
// config.js is JavaScript source: decode \\uXXXX escapes (e.g. "\\u2206 5128 DF") before using names
const unesc = s => String(s).replace(/\\u([0-9a-fA-F]{4})/g, (_, h) => String.fromCharCode(parseInt(h, 16))).replace(/\\(["'\\\/])/g, '$1');
const reEsc = s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
// download a headphone's curves from a squig.link database (shared by the browser and by presets that bring their headphone along)
async function squigFetchPhone(site, it) {
  const get = async url => { const r = await api.fetchText(url); if (!r.ok) throw new Error(r.error || 'request failed'); return r.text; };
  const rel = x => new URL(x, site.base).href, dir = site.dir || 'data/', sides = site.sides && site.sides.length ? site.sides : ['L', 'R'], nS = site.nSamples || 0;
  const fetchFirst = async urls => { for (const u of urls) { try { const pts = parseFR(await get(u)); if (pts.length > 10) return pts; } catch {} } return null; };
  const samples = nS ? Array.from({ length: nS }, (_, i) => String(i + 1)) : [''], tried = [], out = []; let used = 0;
  const grab = async (side, k) => { const urls = squigVariants(it.name, it.file, side + k).map(f => rel(dir + encodeURIComponent(f))); const pts = await fetchFirst(urls); if (!pts || pts.length < 20) tried.push(urls[0]); return pts && pts.length >= 20 ? pts : null; };
  for (const side of sides) {
    let curves = []; for (const k of samples) { const pp = await grab(side, k); if (pp) curves.push(pp); }
    if (!curves.length && nS) { const pp = await grab(side, ''); if (pp) curves = [pp]; }
    if (!curves.length) continue; used = Math.max(used, curves.length);
    const pts = curves.length === 1 ? curves[0] : Array.from(ampAvg(curves.map(gridRaw)), (v, i) => [GRID[i], v]); // average of the samples
    out.push({ name: `${it.title}${it.variant ? ' (' + it.variant.replace(/^\((.*)\)$/, '$1') + ')' : ''}${sides.length > 1 ? ' ' + side : ''}`, pts, ch: sides.length > 1 ? side : 'both' });
  }
  if (!out.length) { const pts = await fetchFirst([rel(dir + encodeURIComponent(it.file) + '.txt')]); if (pts && pts.length > 20) out.push({ name: it.title, pts, ch: 'both' }); }
  return { curves: out, used, tried };
}
async function loadPresetHeadphone(pr) {
  const cs = pr.for && pr.for.curves || []; if (!cs.length) return false; toast('Loading ' + pr.for.names[0] + '…');
  const fresh = []; for (const c of cs) { const r = await squigFetchPhone(c.site, c.item); r.curves.forEach(x => fresh.push({ x, site: c.site, item: c.item })); }
  if (!fresh.length) return false;
  S.meas = []; fresh.forEach(f => addMeas(f.x.name, f.x.pts, f.x.ch, { ...f.site, item: f.item })); update(true); return true;
}
async function squigOpen() {
  const h = `<p>Type a site's name (for example <code>kr0mka</code>, or <code>aden headphones</code> for a specific database), or paste its address.</p>
  <div class="row"><input type="text" id="sqUrl" list="sqSites" placeholder="kr0mka" autocomplete="off"><button class="pri" id="sqLoad">Load</button></div><datalist id="sqSites"></datalist>
  <div class="sqdbs" id="sqDbs"></div>
  <div class="row"><input type="text" id="sqSearch" placeholder="Search models (e.g. sennheiser 580)…"></div>
  <div class="sqlist" id="sqList"></div><div class="sqtg" id="sqTargets"></div><div class="sqtg" id="sqComp"></div><p id="sqStatus"></p>`;
  modal({ title: 'squig.link database', html: h, wide: true, buttons: [{ label: 'Close', value: false }] });
  const root = document.querySelector('#modalRoot .ovl:last-child'), q = s => root.querySelector(s);
  q('#sqUrl').value = store.get('squig') || 'https://kr0mka.squig.link/';
  let base = '', siteName = '', items = [], dir = 'data/', tdirs = [], sides = ['L', 'R'], nSamples = 0, loadGen = 0;
  const status = t => q('#sqStatus').textContent = t;
  const setPaths = (d, t) => { dir = d; tdirs = t; };
  const dbLabel = () => { const p = new URL(base).pathname.replace(/\/$/, ''); return siteName + (p ? ' (' + p + ')' : ''); }; // e.g. "Earphones Archive (/headphones)"
  const get = async url => { const r = await api.fetchText(url); if (!r.ok) throw new Error(r.error || 'request failed'); return r.text; };
  const rel = (p, b) => new URL(p, b || base).href;
  const paint = () => {
    const toks = q('#sqSearch').value.toLowerCase().split(/\s+/).filter(Boolean), L = q('#sqList'); L.innerHTML = '';
    const hits = items.filter(it => toks.every(t => it.search.includes(t)));
    hits.slice(0, 300).forEach(it => {
      const d = document.createElement('div'); d.className = 'sqrow'; d.innerHTML = `<b>${esc(it.title)}</b>${it.variant ? ` <span>${esc(it.variant)}</span>` : ''}`; d.onclick = () => loadPhone(it); L.append(d);
    });
    const note = hits.length > 300 ? `Showing 300 of ${hits.length} — type to narrow it down` : (!hits.length && items.length ? 'No matches in this database. Check the other databases above.' : '');
    if (note) { const m = document.createElement('div'); m.className = 'sqmore'; m.textContent = note; L.append(m); }
  };
  async function fetchFirst(urls) { for (const u of urls) { try { const pts = parseFR(await get(u)); if (pts.length > 10) return pts; } catch {} } return null; }
  async function loadPhone(it) {
    // curves from another database were measured on a different rig, so they must not be mixed silently
    const clash = S.meas.filter(m => m.src !== base);
    if (clash.length) {
      const r = await modal({ title: 'Different measurement rig', html: `<p>${clash[0].src ? `You already have curves from <b>${esc(clash[0].srcName || clash[0].src)}</b>` : 'You already have curves of <b>unknown origin</b> (imported from a file, or loaded by an older version of the app)'}. <b>${esc(it.title)}</b> is from <b>${esc(dbLabel())}</b>${clash[0].src ? ', a different database (for example the IEM and headphone databases on one site use different rigs)' : ''}, so it may have been measured on a different rig, with a different ear or coupler.</p><p>Overlaying them is misleading, and Auto-EQ would average them together.</p>`, buttons: [{ label: 'Cancel', value: false }, { label: 'Keep both anyway', value: 'keep' }, { label: 'Replace the current curves', primary: true, value: 'replace' }] });
      if (!r) return status('Cancelled.');
      if (r === 'replace') { S.meas = S.meas.filter(m => m.src === base); update(true); }
    }
    status('Loading ' + it.title + '…'); const site = { base, dir, sides, nSamples, name: dbLabel() }, r = await squigFetchPhone(site, it);
    r.curves.forEach(c => addMeas(c.name, c.pts, c.ch, { ...site, item: it }));
    status(r.curves.length ? `Added ${r.curves.length} measurement${r.curves.length > 1 ? 's' : ''}: ${it.title}${r.used > 1 ? ' (average of ' + r.used + ' samples)' : ''}` : `Could not download that measurement. Tried: ${r.tried[0] || ''}`); update(true); if (S.tab === 'meas') renderTab();
  }
  const curveUrls = name => [dir + 'targets/' + name + ' Target', dir + name + ' Target', dir + 'targets/' + name, dir + name].map(p => rel(p.split('/').map(encodeURIComponent).join('/') + '.txt'));
  async function loadTarget(name) {
    status('Loading target…'); const site = { base, dir, tdirs }, pts = await fetchSiteTarget(site, name);
    if (!pts) return status('Could not download target ' + name);
    S.target = { name, data: gridFromPts(pts), off: 0 }; S.tgtOn = true; status('Target set: ' + name); update(true); if (S.tab === 'meas') renderTab();
  }
  const cfgOk = c => /\bDIR\b|PHONE_BOOK|init_phones|PHONE_MEASUREMENT|\bconst\s+CONFIG\s*=/.test(c);
  async function probe(url) {
    const tryUrl = async u => { try { const c = await get(u); return cfgOk(c) ? c : null; } catch { return null; } };
    let c = await tryUrl(url + 'config.js'); if (c) return c;
    try { const html = await get(url); for (const m of [...html.matchAll(/<script[^>]+src=["']([^"']*config[^"']*)["']/gi)]) { if (/squigsites/i.test(m[1])) continue; c = await tryUrl(new URL(m[1], url).href); if (c) return c; } } catch {}
    return await tryUrl(url + 'assets/js/config.js');
  }
  // where a database keeps its files, read from its config (old graph tool: DIR / PHONE_BOOK; modernGraphTool: CONFIG.PATH)
  function dbPaths(cfg, b) {
    const r = p => new URL(p, b).href, modern = /\bconst\s+CONFIG\s*=/.test(cfg); let dir, tdirs, pbUrl;
    if (modern) {
      const pm = cfg.match(/PHONE_MEASUREMENT\s*:\s*["']([^"']+)["']/), tm = cfg.match(/TARGET_MEASUREMENT\s*:\s*["']([^"']+)["']/), pb = cfg.match(/PHONE_BOOK\s*:\s*["']([^"']+)["']/);
      dir = pm ? pm[1] : './data/phones'; if (!dir.endsWith('/')) dir += '/'; tdirs = [(tm ? tm[1] : './data/targets').replace(/\/?$/, '/'), dir]; pbUrl = r(pb ? pb[1] : './data/phone_book.json');
    } else {
      dir = (cfg.match(/\bDIR\s*=\s*["']([^"']+)["']/) || [])[1] || 'data/'; if (!dir.endsWith('/')) dir += '/'; tdirs = [dir + 'targets/', dir];
      const pbm = cfg.match(/\bPHONE_BOOK\s*=\s*["']([^"']+)["']/); pbUrl = r(pbm ? pbm[1] : dir + 'phone_book.json');
    }
    return { modern, dir, tdirs, pbUrl };
  }
  // a folder counts as a database only if its phone book really loads (a site's front page can carry a config without one)
  async function isDatabase(u) {
    try { const cfg = await probe(u); if (!cfg) return false; const book = JSON.parse(await get(dbPaths(cfg, u).pbUrl)); return Array.isArray(book) && book.length > 0; } catch { return false; }
  }
  // Every database found on a site, remembered for this session so the buttons don't change as you switch between them.
  // Candidates: folders the site's pages link to (its front page and the current database), the usual names, and the config's own links.
  async function discoverDatabases(b, cfg) {
    const origin = new URL(b).origin + '/', cands = new Set(), known = sqDbCache.get(origin) || new Set();
    ['iems/', 'iem/', 'headphones/', 'earbuds/'].forEach(x => { cands.add(origin + x); cands.add(new URL('../' + x, b).href); });
    if (cfg) [...cfg.matchAll(/url\s*:\s*["'](\.{1,2}\/[^"']*)["']/g)].forEach(m => cands.add(new URL(m[1], b).href));
    for (const page of new Set([origin, b])) {
      try { const html = await get(page); [...html.matchAll(/href\s*=\s*["']([^"'#?]+)["']/gi)].forEach(m => { let u; try { u = new URL(m[1], page); } catch { return; } if (u.origin + '/' !== origin || /\.[a-z0-9]{2,5}$/i.test(u.pathname)) return; cands.add(u.origin + u.pathname.replace(/\/?$/, '/')); }); } catch {}
    }
    cands.delete(origin); known.forEach(u => cands.delete(u));
    const found = await Promise.all([...cands].slice(0, 24).map(async u => (await isDatabase(u)) ? u : null));
    found.filter(Boolean).forEach(u => known.add(u)); sqDbCache.set(origin, known); return [...known].sort();
  }
  const dbName = u => new URL(u).pathname.split('/').filter(Boolean).join(' ') || 'main'; // "/iem/5128/" reads "iem 5128"
  function showDatabases(list, current) {
    const dbs = q('#sqDbs'); dbs.innerHTML = ''; if (list.length < 2 && list[0] === current) return;
    dbs.innerHTML = '<label>DATABASES ON THIS SITE</label>';
    list.forEach(u => { const bt = document.createElement('button'); bt.textContent = dbName(u); if (u === current) bt.className = 'pri'; bt.onclick = () => loadSite(u); dbs.append(bt); });
  }
  // Each load works on its own copies and only takes over the browser's state once everything has arrived.
  // A newer load (another site typed, or a database tab clicked) makes any older one give up, so an old
  // request finishing late can't mix its paths or its database tabs into the new site.
  async function loadSite(url) {
    const gen = ++loadGen, stale = () => gen !== loadGen;
    // forget the previous site straight away: its list, targets and database tabs must not stay clickable
    base = ''; items = []; ['#sqList', '#sqTargets', '#sqComp'].forEach(s => { q(s).innerHTML = ''; }); q('#sqDbs').querySelectorAll('button').forEach(bt => { bt.className = ''; }); status('Loading…');
    const b = url ? squigBase(url) : await squigResolve(q('#sqUrl').value); if (stale()) return;
    if (!b) return status('Type a site name such as kr0mka, or paste an address.');
    q('#sqUrl').value = b;
    const rel = p => new URL(p, b).href; // resolved against this load's site, never the shared one
    let dir, tdirs;
    try {
      const cfg = await probe(b); if (stale()) return;
      if (!cfg && !navigator.onLine) throw new Error("you seem to be offline. Check your connection and try again");
      if (!cfg) throw new Error("couldn't find this site's configuration. It may not be a standard squig.link graph tool, or its pages have changed");
      const P = dbPaths(cfg, b), modern = P.modern, pbUrl = P.pbUrl; dir = P.dir; tdirs = P.tdirs;
      let bookText; try { bookText = await get(pbUrl); } catch (e) {
        // no phone book here: if this is a site's front page, offer its databases instead of failing
        const list = await discoverDatabases(b, cfg); if (stale()) return;
        if (list.length) { showDatabases(list, null); return status('This is the site\'s front page, not a database. Pick one of its databases above.'); }
        throw e;
      }
      if (stale()) return;
      const book = JSON.parse(bookText), seen = new Set(), items2 = [];
      const add = (brand, p) => {
        const name = (Array.isArray(p.name) ? p.name.join(' ') : String(p.name || (Array.isArray(p.file) ? p.file[0] : p.file) || '')).trim(), files = (Array.isArray(p.file) ? p.file : [p.file || p.name]).filter(Boolean), suf = Array.isArray(p.suffix) ? p.suffix : (p.suffix ? [p.suffix] : []);
        files.forEach((file, i) => {
          if (seen.has(file)) return; seen.add(file);
          let variant = suf[i] || '';
          if (!variant && files.length > 1) variant = file.replace(new RegExp('^' + reEsc((brand + ' ' + name).trim()) + '\\s*', 'i'), '').replace(new RegExp('^' + reEsc(name) + '\\s*', 'i'), '') || file;
          const title = `${brand ? brand + ' ' : ''}${name}`.trim(); items2.push({ file, name, title, variant, search: (title + ' ' + variant + ' ' + file).toLowerCase() });
        });
      };
      (Array.isArray(book) ? book : []).forEach(br => { if (Array.isArray(br.phones)) br.phones.forEach(p => add(br.name, p)); else if (br.file || br.name) add('', br); });
      const dc = cfg.match(/\bdefault_channels\s*=\s*\[([^\]]*)\]/); let sides2 = dc ? [...dc[1].matchAll(/["']([^"']+)["']/g)].map(x => x[1]) : ['L', 'R']; if (!sides2.length) sides2 = ['L', 'R'];
      const ns = cfg.match(/\bnum_samples\s*=\s*(\d+)/);
      const pt = (cfg.match(/page_title\s*=\s*["']([^"']+)["']/) || [])[1], title = pt || b;
      // everything for this site has arrived: it becomes the current one
      base = b; items = items2; sides = sides2; setPaths(dir, tdirs); nSamples = ns ? +ns[1] : 0; siteName = pt || new URL(b).host;
      store.set('squig', b);
      status(`${title}: ${items.length} measurements. Click one to add it (left and right are added separately).`); paint();
      const tg = q('#sqTargets'), tlist = []; tg.innerHTML = '';
      const tsrc = modern ? cfg.slice(Math.max(0, cfg.indexOf('TARGET_MANIFEST'))).slice(0, 4000) : ((cfg.match(/const\s+targets\s*=\s*\[([\s\S]*?)\]\s*;/) || [])[1] || '');
      { const re = /type\s*:\s*["']([^"']*)["']\s*,\s*files\s*:\s*\[([^\]]*)\]/g; let m; while ((m = re.exec(tsrc))) [...m[2].matchAll(/["']([^"']+)["']/g)].forEach(x => tlist.push({ type: unesc(m[1]), name: unesc(x[1]) })); }
      if (!tlist.length && !modern) [...tsrc.matchAll(/["']([^"']+)["']/g)].forEach(x => { if (!/^(type|files)$/.test(x[1])) tlist.push({ type: '', name: unesc(x[1]) }); });
      if (tlist.length) { tg.innerHTML = '<label>TARGETS</label>'; tlist.forEach(x => { const bt = document.createElement('button'); bt.textContent = x.name; bt.onclick = () => loadTarget(x.name); tg.append(bt); }); }
      const bn = cfg.match(/\bpreference_bounds_name\s*=\s*["']([^"']+)["']/), bd = cfg.match(/\bpreference_bounds_dir\s*=\s*["']([^"']+)["']/), dfn = cfg.match(/\bdefault_DF_name\s*=\s*["']([^"']+)["']/);
      S.site = { base: b, dir, tdirs, name: title, targets: tlist, bounds: bn && bd && dfn ? { name: unesc(bn[1]), dir: bd[1].endsWith('/') ? bd[1] : bd[1] + '/', df: unesc(dfn[1]) } : null }; renderStrip();
      // sibling databases on the same site (e.g. /headphones/ next to /iems/), remembered across switches
      { const origin = new URL(b).origin + '/', known = sqDbCache.get(origin) || new Set(); known.add(b); sqDbCache.set(origin, known); }
      const list = await discoverDatabases(b, cfg); if (stale()) return; showDatabases(list, b);
    } catch (e) { if (!stale()) status('Could not load that address: ' + (e.message || e)); }
  }
  q('#sqLoad').onclick = () => loadSite(); q('#sqSearch').oninput = paint; q('#sqUrl').onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') loadSite(); }; q('#sqSearch').onkeydown = e => e.stopPropagation();
  squigSites().then(list => { const dl = q('#sqSites'); if (!dl) return; dl.innerHTML = list.flatMap(x => [`<option value="${esc(x.username)}" label="${esc(x.name || '')}">`, ...((x.dbs || []).length > 1 ? x.dbs.slice(1).map(d => `<option value="${esc(x.username + ' ' + d.type.toLowerCase())}">`) : [])]).join(''); });
  loadSite();
}

/* ================= tone generator (plays through the default device, i.e. through Equalizer APO) ================= */
const G = { type: 'sine', freq: 1000, level: -30, out: 'stereo', playing: false, gain: 3, mode: 'dip' };
let ga = null;
window.genFreq = () => G.type === 'pink' ? 0 : G.freq; window.genPlaying = () => G.playing;
function pinkBuf(ac) {
  const n = ac.sampleRate * 8, b = ac.createBuffer(1, n, ac.sampleRate), d = b.getChannelData(0); let b0 = 0, b1 = 0, b2 = 0, b3 = 0, b4 = 0, b5 = 0, b6 = 0;
  for (let i = 0; i < n; i++) { const w = Math.random() * 2 - 1; b0 = .99886 * b0 + w * .0555179; b1 = .99332 * b1 + w * .0750759; b2 = .969 * b2 + w * .153852; b3 = .8665 * b3 + w * .3104856; b4 = .55 * b4 + w * .5329522; b5 = -.7616 * b5 - w * .016898; d[i] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * .5362) * .11; b6 = w * .115926; }
  return b;
}
function genStart() {
  genStop(); ga = { ac: new AudioContext() }; const ac = ga.ac, lvl = ac.createGain(), merger = ac.createChannelMerger(2); ga.lvl = lvl;
  lvl.gain.value = Math.pow(10, Math.min(G.level, -6) / 20);
  let src;
  if (G.type === 'sine') { src = ac.createOscillator(); src.type = 'sine'; src.frequency.value = G.freq; ga.osc = src; src.connect(lvl); }
  else { src = ac.createBufferSource(); src.buffer = pinkBuf(ac); src.loop = true; ga.bp = []; let node = src;
    if (G.type !== 'pink') { const Q = G.type === 'pink1' ? 1.414 : 4.32; for (let k = 0; k < 2; k++) { const f = ac.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = G.freq; f.Q.value = Q; node.connect(f); node = f; ga.bp.push(f); } }
    node.connect(lvl); if (G.type !== 'pink') lvl.gain.value *= 3; }
  if (G.out !== 'R') lvl.connect(merger, 0, 0); if (G.out !== 'L') lvl.connect(merger, 0, 1);
  merger.connect(ac.destination); src.start(); ga.src = src; G.playing = true; draw(); if (S.tab === 'gen') renderTab();
}
function genStop() { if (ga) { try { ga.src && ga.src.stop(); } catch {} try { ga.ac.close(); } catch {} ga = null; } G.playing = false; draw(); }
function genLive() {
  if (!ga) return; const t = ga.ac.currentTime;
  ga.lvl.gain.setTargetAtTime(Math.pow(10, Math.min(G.level, -6) / 20) * (G.type === 'pink1' || G.type === 'pink3' ? 3 : 1), t, .03);
  if (ga.osc) ga.osc.frequency.setTargetAtTime(G.freq, t, .02); if (ga.bp) ga.bp.forEach(f => f.frequency.setTargetAtTime(G.freq, t, .02));
}
document.addEventListener('visibilitychange', () => { });
window.addEventListener('beforeunload', genStop);

/* ================= tabs ================= */
const sl = (id, min, max, step, val) => `<input type="range" id="${id}" min="${min}" max="${max}" step="${step}" value="${val}">`;
function renderTab() {
  const pane = $('#tabpane'), bands = $('#bandsView'); document.querySelectorAll('#tabs button[data-t]').forEach(b => { b.classList.toggle('on', b.dataset.t === S.tab); b.setAttribute('aria-selected', b.dataset.t === S.tab); }); if (window.paintTabWave) paintTabWave();
  bands.style.display = S.tab === 'bands' ? '' : 'none'; pane.style.display = S.tab === 'bands' ? 'none' : '';
  if (S.tab === 'bands') return;
  const switched = pane.dataset.t !== S.tab; pane.dataset.t = S.tab;
  ({ tone: tabTone, meas: tabMeas, gen: tabGen, chain: tabChain })[S.tab](pane); decorateNums(pane); if (switched) pane.scrollTop = 0;
}
function tabTone(p) {
  const ex = !!S.tilt.exact, lim = ex ? 3 : 6;
  p.innerHTML = `<h4>Tilt <i>pivot 633 Hz</i></h4>
  <div class="frow"><div class="seg" id="tShape"><button data-x="0">Smooth shelves</button><button data-x="1">Exact slope</button></div></div>
  <div class="frow" ${ex ? 'style="display:none"' : ''}><select id="tMode"><option value="full">Full spectrum</option><option value="bt">Bass / treble</option><option value="mid">Midrange only</option></select></div>
  <div class="frow">${sl('tAmt', -lim, lim, 0.01, S.tilt.amt)}<input class="num" id="tAmtN" value="${S.tilt.amt.toFixed(2)}" data-unit="${ex ? 'dB/oct' : 'dB'}"></div>
  <p class="note">${ex ? 'Exact: a perfectly straight dB-per-octave slope through 633 Hz, written as an Equalizer APO GraphicEQ (FIR) filter. It adds a little latency.' : 'Smooth: two shelf filters, no added latency. The amount is the total difference between bass and treble.'}</p>
  <h4>Contrast</h4><div class="frow">${sl('cCon', -100, 100, 1, S.contrast)}<input class="num" id="cConN" value="${S.contrast}" data-unit="%"></div>
  <p class="note">Contrast scales the gain of every peak/dip filter (+ sharpens, − flattens). Both controls are exported as normal filters.</p>
  <div class="frow"><button id="bake">Bake into bands</button></div>
  <h4>Routing</h4>
  <label class="chk"><input type="checkbox" id="rMono" ${S.mono ? 'checked' : ''}> Mono output</label>
  <label class="chk"><input type="checkbox" id="rPol" ${S.polarity ? 'checked' : ''}> Invert polarity</label>
  <h4>Crossfeed <i>headphones</i></h4>
  <label class="chk"><input type="checkbox" id="xOn" ${S.xf.on ? 'checked' : ''}> Enable crossfeed</label>
  <div class="frow"><select id="xPre"><option value="chumoy">Chu Moy (700 Hz, 6 dB)</option><option value="meier">Jan Meier (650 Hz, 9.5 dB)</option><option value="custom">Custom</option></select></div>
  <div class="frow"><label>Cutoff</label><input class="num" id="xFc" value="${S.xf.fc}" data-unit="Hz"><label>Feed</label><input class="num" id="xFeed" value="${S.xf.feed}" data-unit="dB"></div>
  <p class="note">Implemented as low-shelf filters on the mid and side signals (Equalizer APO has no crossfeed filter). Uses the linked EQ for both channels.</p>`;
  const q = s => p.querySelector(s); q('#tMode').value = S.tilt.mode; q('#xPre').value = S.xf.preset;
  q('#tShape').querySelectorAll('button').forEach(b => { b.classList.toggle('on', (b.dataset.x === '1') === ex); b.onclick = () => { pushHist(); S.tilt.exact = b.dataset.x === '1'; S.tilt.amt = 0; update(true); renderTab(); }; });
  q('#tMode').onchange = e => { pushHist(); S.tilt.mode = e.target.value; update(false); };
  const setAmt = v => { S.tilt.amt = clamp(Math.round(v * 100) / 100, -lim, lim); q('#tAmt').value = S.tilt.amt; q('#tAmtN').value = S.tilt.amt.toFixed(2); update(false); };
  q('#tAmt').onpointerdown = () => pushHist(); q('#tAmt').oninput = e => setAmt(+e.target.value);
  q('#tAmt').onwheel = e => { e.preventDefault(); setAmt(S.tilt.amt + (e.deltaY < 0 ? 1 : -1) * (e.shiftKey ? .01 : .1)); };
  q('#tAmtN').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) { pushHist(); setAmt(v); } }; q('#tAmtN').onkeydown = e => e.stopPropagation();
  q('#cCon').onpointerdown = () => pushHist(); q('#cCon').oninput = e => { S.contrast = +e.target.value; q('#cConN').value = S.contrast; update(false); };
  q('#cConN').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) { pushHist(); S.contrast = clamp(Math.round(v), -100, 100); q('#cCon').value = S.contrast; update(false); } }; q('#cConN').onkeydown = e => e.stopPropagation();
  q('#bake').onclick = () => {
    if (!S.tilt.amt && !S.contrast) return toast('Nothing to bake'); if (S.tilt.exact && S.tilt.amt) return toast('An exact tilt is a GraphicEQ filter and cannot be baked into bands'); pushHist();
    const keys = S.ms ? ['M', 'S'] : ['L', 'R']; keys.forEach(k => { S[k] = effBands(S, k); }); S.tilt.amt = 0; S.contrast = 0; selectOnly(-1); update(true); toast('Tilt and contrast baked into the bands');
  };
  q('#rMono').onchange = e => { S.mono = e.target.checked; update(false); }; q('#rPol').onchange = e => { S.polarity = e.target.checked; update(false); };
  q('#xOn').onchange = e => { pushHist(); S.xf.on = e.target.checked; update(false); };
  q('#xPre').onchange = e => { S.xf.preset = e.target.value; if (e.target.value === 'chumoy') { S.xf.fc = 700; S.xf.feed = 6; } if (e.target.value === 'meier') { S.xf.fc = 650; S.xf.feed = 9.5; } update(true); };
  q('#xFc').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) { S.xf.fc = clamp(v, 100, 3000); S.xf.preset = 'custom'; update(true); } }; q('#xFeed').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) { S.xf.feed = clamp(v, 1, 20); S.xf.preset = 'custom'; update(true); } };
  q('#xFc').onkeydown = q('#xFeed').onkeydown = e => e.stopPropagation();
}
function clearEQ() {
  if (S.lockEdit) return toast('Editing is locked'); pushHist(); S.L = []; S.R = []; S.M = []; S.S = [];
  S.tilt.amt = 0; S.contrast = 0; selectOnly(-1); changed(); toast('EQ cleared');
}
function tabMeas(p) {
  const o = S.matchOpt;
  p.innerHTML = `<h4>Curves</h4>
  ${visibleHeadphoneCount() > 1 ? '<p class="note">With several headphones showing, the graph draws one line per headphone: the average of its left and right (the squig.link way). Hide the others to see a single headphone\'s L and R.</p>' : ''}
  <div class="frow"><button id="mSquig">${ic('plus')}squig.link…</button><button id="mFile">Import file…</button></div><div id="mList"></div>
  <h4>Target</h4>
  <div id="tRow"></div>
  <div class="frow"><label>Target tilt</label><input type="range" id="ttSl" min="-3" max="3" step="0.05" value="${S.ttilt}"><input class="num" id="ttN" value="${S.ttilt.toFixed(2)}" data-unit="dB/oct"></div>
  <p class="note">This only tilts the target curve (and what Auto-EQ aims for). To tilt the sound itself, use <button class="lnk2" id="goTilt">Tilt EQ on the Tone tab</button></p>
  ${qfCard()}`;
  const q = s => p.querySelector(s), L = q('#mList'); qfWire(p);
  const offInput = (obj, cb) => { const i = document.createElement('input'); i.className = 'off'; i.title = 'Offset (dB)'; i.value = (+obj.off || 0); i.onfocus = () => i.select(); i.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') i.blur(); }; i.onchange = () => { const v = parseNum(i.value); obj.off = isFinite(v) ? clamp(v, -60, 60) : 0; cb(); }; return i; };
  const mixedSrc = new Set(S.meas.map(x => x.src || 'unknown')).size > 1;
  S.meas.forEach((m, i) => {
    const r = document.createElement('div'); r.className = 'crow';
    r.innerHTML = `<i class="dot" style="background:${tc(m.color)}"></i><span class="nm" title="${esc(m.name)}">${esc(m.name)}</span><span class="ctl"><select><option value="both">L+R</option><option value="L">L</option><option value="R">R</option></select><span class="slot"></span>
    <button class="ibtn sm lamp ${m.on ? 'on' : ''}" title="Show or hide">${ic('eye')}</button><button class="ibtn sm lamp ${m.res ? 'on' : ''}" title="Show with EQ applied">${ic('wave')}</button><button class="ibtn sm" title="Remove">${ic('x')}</button></span>${(m.srcName || m.pre || mixedSrc) ? `<em title="${m.pre ? 'This file looks already smoothed. ' : ''}${esc(m.src || '')}">${esc([m.srcName || (mixedSrc ? 'unknown source' : ''), m.pre ? 'smoothed' : ''].filter(Boolean).join(' · '))}</em>` : ''}`;
    const [sel, b1, b2, b3] = r.querySelectorAll('select,button'); sel.value = m.ch; r.querySelector('.slot').append(offInput(m, () => update(true)));
    sel.onchange = () => { m.ch = sel.value; update(true); }; b1.onclick = () => { m.on = !m.on; update(true); }; b2.onclick = () => { m.res = !m.res; update(true); }; b3.onclick = () => { S.meas.splice(i, 1); update(true); }; L.append(r);
  });
  if (!S.meas.length) L.innerHTML = '<p class="note">No curves yet. Use squig.link… to browse a site, or import an exported .txt.</p>';
  if (S.meas.length) { // the EQ-applied result is a layer too, with its own eye
    const rr = document.createElement('div'); rr.className = 'crow';
    rr.innerHTML = `<i class="dot" style="background:var(--acc)"></i><span class="nm">Result with EQ (L+R average)</span><span class="ctl"><button class="ibtn sm lamp ${S.showResult ? 'on' : ''}" title="Show or hide the result line (your curves with the EQ applied)">${ic('eye')}</button></span>`;
    rr.querySelector('button').onclick = () => { S.showResult = !S.showResult; update(true); }; L.append(rr);
  }
  { // the EQ itself is a layer too: same eye / remove controls as the measurements
    const nf = act().length, split = !S.ms && S.edit !== 'linked', er = document.createElement('div'); er.className = 'crow';
    er.innerHTML = `<i class="dot" style="background:var(--acc)"></i><span class="nm">EQ curve — ${split ? 'L ' + S.L.length + ' · R ' + S.R.length + ' filters' : nf + ' filter' + (nf === 1 ? '' : 's')}</span><span class="ctl"><button class="ibtn sm lamp ${eqEyeOn() ? 'on' : ''}" title="Show or hide the EQ filter curve">${ic('eye')}</button><button class="ibtn sm" title="Remove all filters (every channel)">${ic('x')}</button></span>`;
    const [eb, xb] = er.querySelectorAll('button'); eb.onclick = () => { const k = anyResOn() ? 'showEQover' : 'showEQ'; S[k] = !S[k]; update(true); }; xb.onclick = clearEQ; L.append(er);
  }
  const T = q('#tRow');
  if (S.target) {
    const r = document.createElement('div'); r.className = 'crow';
    r.innerHTML = `<i class="dot" style="background:var(--mut)"></i><span class="nm" title="${esc(S.target.name)}">${esc(S.target.name)} Target</span><span class="ctl"><button class="key ${S.flat ? 'on' : ''}" id="tFlat" title="Flatten the target: show measurements relative to it">Compensate</button><span class="slot"></span><button class="ibtn sm lamp ${S.tgtOn ? 'on' : ''}" title="Show or hide">${ic('eye')}</button><button class="ibtn sm" title="Remove target">${ic('x')}</button></span>`;
    r.querySelector('.slot').append(offInput(S.target, () => update(true)));
    const bs = r.querySelectorAll('button'); bs[0].onclick = () => { S.flat = !S.flat; update(true); }; bs[1].onclick = () => { S.tgtOn = !S.tgtOn; update(true); }; bs[2].onclick = () => { S.target = null; S.flat = false; update(true); renderTab(); }; T.append(r);
  } else T.innerHTML = '<p class="note">No target loaded.</p>';
  const tf = document.createElement('div'); tf.className = 'frow'; tf.innerHTML = '<button id="tFile">Import target…</button>'; T.append(tf);
  const setTT = v => { S.ttilt = clamp(Math.round(v * 100) / 100, -3, 3); q('#ttSl').value = S.ttilt; q('#ttN').value = S.ttilt.toFixed(2); update(false); };
  q('#ttSl').oninput = e => setTT(+e.target.value); q('#ttN').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) setTT(v); }; q('#ttN').onkeydown = e => e.stopPropagation();
  q('#goTilt').onclick = () => { S.tab = 'tone'; renderTab(); };
  q('#mFile').onclick = importMeasFile; q('#mSquig').onclick = squigOpen; q('#tFile').onclick = importTargetFile;
  q('#aLo').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) o.lo = clamp(Math.round(v), 20, (o.hi || 20000) - 100); renderTab(); draw(); };
  q('#aHi').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) o.hi = clamp(Math.round(v), (o.lo || 20) + 100, 20000); renderTab(); draw(); };
  q('#aLo').onkeydown = q('#aHi').onkeydown = e => e.stopPropagation();
  q('#aN').onchange = e => o.n = clamp(+e.target.value || 8, 1, 30); q('#aShelf').onchange = e => o.shelf = e.target.checked; q('#aPres').onchange = e => o.preserve = e.target.checked; q('#aInd').onchange = e => o.indep = e.target.checked; q('#aExport').onclick = exportDialog;
  q('#aClear').onclick = clearEQ; q('#aN').onkeydown = e => e.stopPropagation();
}
function tabGen(p) {
  const hz = G.type === 'pink' ? 'disabled' : '';
  p.innerHTML = `<h4>EQ by ear <i>no pitch judging needed</i></h4>
  <p class="note">If sweeps don't work for you because you can't tell a change in pitch from a change in volume, use this instead: you only ever decide which of two sounds is louder.</p>
  <div class="frow"><button class="pri wide" id="earGo">Start EQ by ear…</button></div>
  <h4>Test tone</h4>
  <p class="note warn">Plays through your default Windows output (so through Equalizer APO). Start quiet — the maximum is −6 dBFS.</p>
  <div class="frow"><select id="gType"><option value="sine">Sine</option><option value="pink">Pink noise (full band)</option><option value="pink1">Pink noise, 1 octave</option><option value="pink3">Pink noise, 1/3 octave</option></select>
  <select id="gOut"><option value="stereo">Stereo</option><option value="L">Left</option><option value="R">Right</option></select></div>
  <div class="frow"><label>Freq</label>${sl('gFreq', 0, 1000, 1, Math.round(Math.log(G.freq / 20) / Math.log(1000) * 1000))}<input class="num" id="gFreqN" value="${hzNum(G.freq)}" data-unit="Hz" ${hz}></div>
  <div class="frow"><label>Level</label>${sl('gLvl', -70, -6, 1, G.level)}<input class="num" id="gLvlN" value="${G.level}" data-unit="dB"></div>
  <div class="frow"><button class="pri wide" id="gPlay">${G.playing ? ic('pause') + 'Stop' : ic('play') + 'Play'}</button></div>
  <h4>Fix a resonance</h4>
  <ol class="steps">
    <li><b>1</b><span>Play a tone above and move <em>Freq</em> until you hear the problem.</span></li>
    <li><b>2</b><span>Mark where the problem <em>starts</em> and <em>ends</em>.</span>
      <div class="mkrow"><label>Start</label><input class="num" id="mkA" value="${S.mk.a ? hzNum(S.mk.a) : ''}" placeholder="—" data-unit="Hz"><button id="tA" title="Use the tone's current frequency">From tone</button><button id="pA" title="Then click the graph">On graph</button></div>
      <div class="mkrow"><label>End</label><input class="num" id="mkB" value="${S.mk.b ? hzNum(S.mk.b) : ''}" placeholder="—" data-unit="Hz"><button id="tB" title="Use the tone's current frequency">From tone</button><button id="pB" title="Then click the graph">On graph</button></div></li>
    <li><b>3</b><span>Choose what to do and add the filter.</span>
      <div class="frow"><div class="seg" id="mkMode"><button data-m="dip">Cut</button><button data-m="peak">Boost</button></div><input class="num" id="mkG" value="${G.gain}" data-unit="dB"></div>
      <p class="note" id="mkPrev"></p>
      <div class="frow"><button class="pri wide" id="mkAdd">Add filter</button><button id="mkClr" title="Remove both marks">Reset marks</button></div></li>
  </ol>`;
  const q = s => p.querySelector(s); q('#gType').value = G.type; q('#gOut').value = G.out; q('#earGo').onclick = () => earMatchOpen(); // resolved on click: earmatch.js loads after this file
  q('#gType').onchange = e => { G.type = e.target.value; if (G.playing) genStart(); renderTab(); draw(); };
  q('#gOut').onchange = e => { G.out = e.target.value; if (G.playing) genStart(); };
  const setF = f => { G.freq = clamp(f, 20, 20000); q('#gFreq').value = Math.round(Math.log(G.freq / 20) / Math.log(1000) * 1000); q('#gFreqN').value = hzNum(G.freq); genLive(); draw(); };
  q('#gFreq').oninput = e => setF(20 * Math.pow(1000, e.target.value / 1000)); q('#gFreqN').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) setF(v); };
  const setL = v => { G.level = clamp(Math.round(v), -70, -6); q('#gLvl').value = G.level; q('#gLvlN').value = G.level; genLive(); };
  q('#gLvl').oninput = e => setL(+e.target.value); q('#gLvlN').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) setL(v); };
  q('#gPlay').onclick = () => { G.playing ? genStop() : genStart(); renderTab(); };
  const range = () => { if (!S.mk.a || !S.mk.b) return null; const lo = Math.min(S.mk.a, S.mk.b), hi = Math.max(S.mk.a, S.mk.b), fc = Math.sqrt(lo * hi); return { fc, Q: clamp(+(fc / Math.max(hi - lo, 1)).toFixed(2), 0.3, 30) }; };
  const prev = () => { const r = range(); q('#mkPrev').textContent = r ? `Will add a ${G.mode === 'dip' ? 'cut' : 'boost'} of ${G.gain} dB at ${fmtF(r.fc)} (Q ${r.Q}).` : 'Set both marks to see the filter.'; };
  const setMk = (k, v) => { S.mk[k] = v; draw(); renderTab(); };
  q('#mkA').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) setMk('a', clamp(v, 20, 20000)); }; q('#mkB').onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) setMk('b', clamp(v, 20, 20000)); };
  q('#tA').onclick = () => setMk('a', Math.round(G.freq)); q('#tB').onclick = () => setMk('b', Math.round(G.freq));
  const pick = k => { S.mk.arm = k; $('#graph').classList.add('arming'); toast('Click the graph to place the ' + (k === 'a' ? 'start' : 'end') + ' mark'); }; q('#pA').onclick = () => pick('a'); q('#pB').onclick = () => pick('b');
  q('#mkMode').querySelectorAll('button').forEach(b => { b.classList.toggle('on', b.dataset.m === G.mode); b.onclick = () => { G.mode = b.dataset.m; q('#mkMode').querySelectorAll('button').forEach(x => x.classList.toggle('on', x === b)); prev(); }; });
  q('#mkG').onchange = e => { const v = Math.abs(parseNum(e.target.value)); if (isFinite(v)) G.gain = clamp(+v.toFixed(1), 0.5, 20); q('#mkG').value = G.gain; prev(); };
  q('#mkG').onkeydown = q('#mkA').onkeydown = q('#mkB').onkeydown = q('#gFreqN').onkeydown = q('#gLvlN').onkeydown = e => e.stopPropagation();
  q('#mkAdd').onclick = () => {
    const r = range(); if (!r) return toast('Mark both a start and an end first'); if (S.lockEdit) return;
    pushHist(); act().push({ on: true, t: 'PK', f: +r.fc.toFixed(1), g: (G.mode === 'dip' ? -1 : 1) * G.gain, q: r.Q, lock: false }); selectOnly(act().length - 1); changed(); toast(`Added ${G.mode === 'dip' ? 'cut' : 'boost'} at ${fmtF(r.fc)}, Q ${r.Q}`);
  };
  q('#mkClr').onclick = () => { S.mk.a = S.mk.b = null; draw(); renderTab(); };
  prev();
}
function tabChain(p) {
  const c = S.conv;
  p.innerHTML = `<h4>Convolution <i>FIR / impulse response</i></h4>
  <div class="frow"><button id="cvLoad" class="pri">${c.path ? 'Replace WAV…' : 'Load WAV…'}</button>${c.path ? '<button id="cvX">Remove</button>' : ''}</div>
  ${c.path ? `<p class="note"><b>${esc(c.name)}</b>${c.info ? '<br>' + esc(c.info) : ''}</p>
  <label class="chk"><input type="checkbox" id="cvOn" ${c.on ? 'checked' : ''}> Convolution on</label>
  <label class="chk"><input type="checkbox" id="cvSwap" ${c.swap ? 'checked' : ''}> Swap left / right</label>` : '<p class="note">Load a mono or stereo WAV impulse response (e.g. a room-correction or headphone filter). Its sample rate must match your playback device in Windows, or Equalizer APO ignores it.</p>'}
  <p class="note">The impulse response is drawn as a dashed line on the graph. The parametric EQ runs alongside it.</p>
  <h4>Headroom</h4>
  <p class="note"><b>Auto</b>, next to Preamp at the top, lowers the preamp by the largest boost across the active filters, tilt, contrast and crossfeed, so nothing clips. Turn it off to set the preamp yourself.</p>`;
  const q = s => p.querySelector(s);
  q('#cvLoad').onclick = async () => {
    try { const f = await api.loadIR(); if (!f) return; // read and analysed by the Rust backend
      Object.assign(c, { path: f.path, name: f.name, info: f.info, on: true, resp: Float64Array.from(f.resp) }); update(true); toast('Impulse response loaded'); }
    catch (e) { toast('Could not read WAV: ' + (e.message || e)); }
  };
  if (c.path) { q('#cvX').onclick = () => { Object.assign(c, { path: '', name: '', resp: null, info: '' }); update(true); }; q('#cvOn').onchange = e => { c.on = e.target.checked; update(true); }; q('#cvSwap').onchange = e => { c.swap = e.target.checked; update(false); }; }
}

/* ================= quick fit (guided Auto-EQ with a strength slider) ================= */
let qfBase = null, qfT = 0;
window.qfSetBase = () => { qfBase = { L: clone(S.L), R: clone(S.R), M: clone(S.M), S: clone(S.S) }; };
function qfCard() {
  const o = S.matchOpt, st = o.strength == null ? 100 : o.strength, m = S.meas[0];
  const chips = (S.site && S.site.targets || []).filter(t => !/^[Δ∆]/.test(t.name)).slice(0, 5).map(t => `<button class="chip2 ${S.target && S.target.name === t.name ? 'on' : ''}" data-t="${esc(t.name)}">${esc(t.name)}</button>`).join('');
  return `<div class="qf"><h4>Auto-EQ</h4><ol class="steps">
   <li class="${m ? 'done' : ''}"><b>${m ? ic('check') : 1}</b><span>Your headphone</span>${m ? `<em class="v">${esc(m.name.replace(/\s[LR]$/, ''))}</em>` : '<div class="frow"><button class="pri" id="qfMeas">Browse squig.link…</button><button id="qfFile">Import file…</button></div>'}</li>
   <li class="${S.target ? 'done' : ''}"><b>${S.target ? ic('check') : 2}</b><span>What to aim for</span>${S.target ? `<em class="v">${esc(S.target.name)}</em>` : (chips ? `<div class="frow">${chips}</div>` : '') + '<div class="frow"><button id="qfTgt">Import target…</button></div>'}</li>
   <li><b>3</b><span>How strongly to correct</span><div class="frow"><input type="range" id="qfSl" min="0" max="100" step="5" value="${st}"><input class="num" id="qfN" value="${st}" data-unit="%"></div><button class="pri wide" id="qfApply">Apply EQ</button><p class="note">0% leaves your headphone alone, 100% matches the target as closely as it can. After applying, drag the slider to hear the in-between.</p></li>
  </ol>
  <p class="note">No measurement of your headphone? <button class="link" id="qfEar">Tune it by ear</button> instead: you only compare loudness.</p>
  <div class="frow"><button id="aExport" title="Save or copy this EQ for another app">Export EQ…</button><button id="aClear" title="Remove every filter on every channel, plus tilt and contrast">Clear EQ</button></div>
  <details class="opts"><summary>Options</summary>
   <div class="frow"><label>Bands</label><input class="num" type="number" id="aN" min="1" max="30" value="${o.n}"></div>
   <div class="frow"><label>Correct from</label><input class="num" id="aLo" value="${o.lo || 20}" data-unit="Hz"><label>to</label><input class="num" id="aHi" value="${o.hi || 20000}" data-unit="Hz"></div>
   <p class="note">Outside this range the EQ is kept flat. For example, set the upper limit to 5000 Hz to leave the treble alone. The ignored areas are shaded on the graph.</p>
   <label class="chk"><input type="checkbox" id="aShelf" ${o.shelf ? 'checked' : ''}> Use a low shelf where it helps</label>
   <label class="chk"><input type="checkbox" id="aPres" ${o.preserve ? 'checked' : ''}> Keep my existing filters (add on top)</label>
   <label class="chk"><input type="checkbox" id="aInd" ${o.indep ? 'checked' : ''}> Correct left and right separately</label>
  </details></div>`;
}
function qfWire(p) {
  const q = s => p.querySelector(s), bind = (id, fn) => { const e = q(id); if (e) e.onclick = fn; };
  p.querySelectorAll('.chip2').forEach(b => b.onclick = () => pickSiteTarget(b.dataset.t));
  bind('#qfMeas', squigOpen); bind('#qfFile', importMeasFile); bind('#qfTgt', importTargetFile); bind('#qfEar', () => earMatchOpen());
  bind('#qfApply', () => { window.qfSetBase(); runAutoEQ(); });
  const sl = q('#qfSl'), nm = q('#qfN');
  const setSt = (v, live) => { v = clamp(Math.round(v), 0, 100); S.matchOpt.strength = v; sl.value = v; nm.value = v; if (live) qfLive(); };
  sl.oninput = e => setSt(+e.target.value, true); nm.onchange = e => { const v = parseNum(e.target.value); if (isFinite(v)) setSt(v, true); }; nm.onkeydown = e => e.stopPropagation();
}
function qfLive() { // re-fit while the slider moves, as long as the EQ is still exactly what the last fit produced
  clearTimeout(qfT);
  qfT = setTimeout(() => {
    if (!qfBase || !S.autoSig) return;
    if (JSON.stringify([S.L, S.R, S.M, S.S]) !== S.autoSig) return toast('You changed the EQ by hand since the last fit — press Apply EQ to fit again');
    runAutoEQ({ quiet: true, base: qfBase });
  }, 60);
}

/* ================= blind test (loudness-matched, random X) ================= */
const binomTail = (k, n) => { let t = 0; for (let i = k; i <= n; i++) { let c = 1; for (let j = 1; j <= i; j++) c = c * (n - i + j) / j; t += c; } return t / Math.pow(2, n); };
function abxOpen() {
  if (!(apoSt && apoSt.exists && apoSt.included)) return toast('Connect Equalizer APO first: the blind test switches the EQ you actually hear');
  const o = outBands(S); if (![o.A, o.B].some(b => sumCurve(b).some(v => Math.abs(v) > 0.005))) return toast('Add some EQ first — there is nothing to compare yet');
  const N = 10; S.abx = { cur: 'A', xIsEq: Math.random() < .5, n: N, trial: 1, hits: 0, done: false, clamped: false };
  const html = `<p>Play some music, then switch between <b>A</b> (EQ off) and <b>B</b> (EQ on). Both are matched to the same loudness, so only the tone differs. <b>X</b> is secretly one of them. Decide which, and answer. Keys: <b>A</b>, <b>B</b>, <b>X</b>.</p>
  <div class="abxbar"><button data-m="A">A · EQ off</button><button data-m="B">B · EQ on</button><button data-m="X">X · ?</button></div>
  <p class="abxq" id="abQ"></p><div class="abxbar"><button id="abXA" class="pri">X is A</button><button id="abXB" class="pri">X is B</button></div>
  <p id="abRes" class="note"></p><p class="note">Each switch takes a moment while Equalizer APO reloads. Close this window to go back to normal.</p>`;
  const done = modal({ title: 'Blind test: can you hear your EQ?', html, wide: true, buttons: [{ label: 'Close', value: false }] });
  const root = document.querySelector('#modalRoot .ovl:last-child'), q = s => root.querySelector(s), ab = S.abx;
  const paint = () => {
    root.querySelectorAll('.abxbar button[data-m]').forEach(b => b.classList.toggle('on', b.dataset.m === ab.cur));
    q('#abXA').disabled = q('#abXB').disabled = ab.done;
    q('#abQ').textContent = ab.done ? 'Finished.' : `Trial ${ab.trial} of ${ab.n} — which one is X?  (${ab.hits} correct so far)`;
    const res = q('#abRes');
    if (ab.done) { const p = binomTail(ab.hits, ab.n); res.innerHTML = `<b>${ab.hits} / ${ab.n} correct.</b> ` + (p <= 0.05 ? `The chance of guessing that well is ${(p * 100).toFixed(1)}%, so you can really hear the difference.` : `The chance of guessing that well is ${(p * 100).toFixed(0)}%, so you could be guessing. The EQ may be too subtle to hear on your music, or try more trials.`) + ' <button id="abAgain">Run again</button>'; q('#abAgain').onclick = () => { Object.assign(ab, { trial: 1, hits: 0, done: false, xIsEq: Math.random() < .5, cur: 'A' }); doWrite(); paint(); }; }
    else res.textContent = ab.clamped ? 'Note: EQ-off could not be raised all the way to match the loudness without risking clipping, so the match is slightly short.' : '';
  };
  const setCur = c => { if (ab.done) return; ab.cur = c; doWrite(); paint(); };
  root.querySelectorAll('.abxbar button[data-m]').forEach(b => b.onclick = () => setCur(b.dataset.m));
  const answer = isB => { if (ab.done) return; if (isB === ab.xIsEq) ab.hits++; if (ab.trial >= ab.n) ab.done = true; else { ab.trial++; ab.xIsEq = Math.random() < .5; ab.cur = 'A'; } doWrite(); paint(); };
  q('#abXA').onclick = () => answer(false); q('#abXB').onclick = () => answer(true);
  const key = e => { if (e.target.tagName === 'INPUT' || e.ctrlKey) return; const k = e.key.toLowerCase(); if (k === 'a' || k === 'b' || k === 'x') setCur(k.toUpperCase()); };
  document.addEventListener('keydown', key); paint(); doWrite();
  done.then(() => { S.abx = null; document.removeEventListener('keydown', key); doWrite(); });
}

/* ================= export to other apps ================= */
function graphicEqText() {
  const curve = sumCurve(outBands(S).A), peak = Math.max(0, ...Array.from(curve));
  return graphicEq(curve, S.autoPre ? -peak : S.trim);
}
async function exportDialog() {
  const html = `<p>Pick the format your other app understands.</p>
  <label class="opt"><input type="radio" name="xf" value="param" checked> <span><b>Parametric filters (text)</b><br><em>Equalizer APO, Peace, squig.link's tool, and apps that read AutoEQ / Equalizer APO text. Check your app's import menu.</em></span></label>
  <label class="opt"><input type="radio" name="xf" value="graphic"> <span><b>Graphic EQ curve</b> (one <code>GraphicEQ:</code> line, 127 points, 20 Hz–20 kHz)<br><em>Android apps such as Wavelet and JamesDSP, and Equalizer APO's GraphicEQ. It's the exact curve of your EQ, so tilt and contrast are included. Left channel only.</em></span></label>`;
  const modalP = modal({ title: 'Export EQ', html, buttons: [{ label: 'Cancel', value: false }, { label: 'Copy', value: 'copy' }, { label: 'Save file…', primary: true, value: 'save' }] });
  const root = document.querySelector('#modalRoot .ovl:last-child'); const r = await modalP; if (!r) return;
  const fmt = (root.querySelector('input[name=xf]:checked') || {}).value || 'param'; const text = fmt === 'graphic' ? graphicEqText() : buildConfig(false);
  if (r === 'copy') { try { await navigator.clipboard.writeText(text); toast('Copied'); } catch { toast('Could not copy'); } }
  else if (await api.saveFile(fmt === 'graphic' ? 'sculpt-eq-graphic.txt' : 'sculpt-eq-preset.txt', text)) toast('Exported');
}

/* ================= settings window ================= */
async function openSettings() {
  const s = apoSt || {}, light = () => isLight() ? 'light' : 'dark';
  const swatches = () => Object.keys(ACCENTS).map(k => `<button class="sw ${S.accent === k ? 'on' : ''}" data-a="${k}" title="${ACCENTS[k].name}" style="background:${ACCENTS[k][light()][0]}${k === 'system' ? ';color:' + (lumc(hex2rgb(ACCENTS[k][light()][0])) > 0.55 ? '#000' : '#fff') + '' : ''}">${k === 'system' ? '<i>W</i>' : ''}</button>`).join('');
  const html = `<div class="set">
   <h4>Appearance</h4>
   <div class="srow"><label>Theme</label><div class="seg" id="stTheme"><button data-v="dark">Dark</button><button data-v="light">Light</button><button data-v="system">System</button></div></div>
   <p class="note" style="margin:-2px 0 6px">System follows your Windows light/dark setting. The swatch marked W follows your Windows accent colour (Settings → Personalization → Colors).</p>
   <div class="srow"><label>Accent colour</label><div class="sws" id="stSw">${swatches()}</div></div>
   <div class="srow"><label>Interface size</label><select id="stZoom"><option value="0.85">85%</option><option value="1">100%</option><option value="1.15">115%</option><option value="1.3">130%</option><option value="1.5">150%</option></select></div>
   <div class="srow"><label>Curve thickness</label><input type="range" id="stLine" min="0.5" max="3" step="0.1"><b id="stLineV" class="num-ro"></b></div>
   <label class="chk"><input type="checkbox" id="stLabels"> Show curve labels on the graph</label>
   <h4>Behaviour</h4>
   <label class="chk"><input type="checkbox" id="stIndep"> Auto-EQ corrects left and right separately (off = one linked EQ)</label>
   <label class="chk"><input type="checkbox" id="stAhr"> Include automatic headroom (AHR) in exported presets</label>
   <label class="chk"><input type="checkbox" id="stTray"> Closing the window keeps Sculpt EQ running in the tray (your EQ stays on either way)</label>
   <h4>Equalizer APO</h4>
   <p class="note">Config folder: <code>${esc(s.dir || '?')}</code><br>Output file: <code>${esc(s.file || '')}</code><br>Sculpt EQ writes its own file and includes it from <code>config.txt</code>, the way Peace does. The EQ keeps running after you close this app.</p>
   <div class="frow"><button id="stDir">Change folder…</button><button id="stDisc">Disconnect</button><button id="stConn">Reconnect</button></div>
   <h4>Shortcuts</h4>
   <p class="note">Ctrl+Z and Ctrl+Y undo and redo · Delete removes the selected bands · Shift-click or drag a box to select several · Shift while dragging is fine · mouse wheel over a band changes its width (Q) · Ctrl+wheel zooms the graph vertically · with the graph focused: arrows move the selected band, [ and ] change its width, comma and full stop pick the previous or next band · Inspect in the band editor solos one band.</p>
   <h4>Data</h4>
   <div class="frow"><button id="stReset">Reset all settings and saved data…</button></div>
   <h4>About</h4>
   <p class="note">Sculpt EQ <b id="stVer">…</b> · MIT licence · github.com/HazimFiroz/sculpt-eq</p>
   <div class="frow"><button id="stUpd">Check for updates</button></div>
  </div>`;
  modal({ title: 'Settings', html, wide: true, buttons: [{ label: 'Close', primary: true, value: true }] });
  const root = document.querySelector('#modalRoot .ovl:last-child'), q = x => root.querySelector(x);
  const themeBtns = () => q('#stTheme').querySelectorAll('button').forEach(b => b.classList.toggle('on', b.dataset.v === S.theme));
  api.version().then(v => { q('#stVer').textContent = 'v' + v; });
  themeBtns(); q('#stZoom').value = String(S.zoom || 1); q('#stLine').value = S.lineW || 1; q('#stLabels').checked = S.labels; q('#stIndep').checked = !!S.matchOpt.indep; q('#stAhr').checked = !!S.ahrExport; q('#stTray').checked = S.closeToTray !== false;
  q('#stTheme').querySelectorAll('button').forEach(b => b.onclick = () => { S.theme = b.dataset.v; applyTheme(); themeBtns(); q('#stSw').innerHTML = swatches(); wireSw(); update(false); });
  const wireSw = () => q('#stSw').querySelectorAll('.sw').forEach(b => b.onclick = () => { S.accent = b.dataset.a; applyAppearance(); q('#stSw').innerHTML = swatches(); wireSw(); update(false); }); wireSw();
  q('#stZoom').onchange = e => { S.zoom = +e.target.value; applyAppearance(); persist(); };
  const lineV = () => { q('#stLineV').textContent = (S.lineW || 1).toFixed(1) + '×'; }; lineV();
  q('#stLine').oninput = e => { S.lineW = +e.target.value; lineV(); draw(); persist(); };
  q('#stLabels').onchange = e => { S.labels = e.target.checked; update(false); };
  q('#stIndep').onchange = e => { S.matchOpt.indep = e.target.checked; persist(); };
  q('#stAhr').onchange = e => { S.ahrExport = e.target.checked; persist(); };
  q('#stTray').onchange = e => { S.closeToTray = e.target.checked; S.trayNoticeShown = true; if (api.setCloseToTray) api.setCloseToTray(S.closeToTray); persist(); };
  q('#stDir').onclick = async () => { apoSt = Object.assign(apoSt || {}, await api.chooseDir()); await refreshApo(); doWrite(); toast('Config folder updated'); };
  q('#stDisc').onclick = async () => { if (!(await modal({ title: 'Disconnect from Equalizer APO?', html: '<p>Your EQ stops applying to all audio straight away. Your bands stay here, and Reconnect turns them back on.</p>', buttons: [{ label: 'Cancel', value: false }, { label: 'Disconnect', primary: true, value: true }] }))) return; await api.disconnect(); await refreshApo(); toast('Disconnected. Your EQ is no longer applied'); };
  q('#stConn').onclick = async () => { const x = await api.connect(); await refreshApo(); doWrite(); toast(x.ok ? 'Connected' : x.error); };
  q('#stUpd').onclick = () => checkForUpdate(true);
  q('#stReset').onclick = async () => {
    const ok = await modal({ title: 'Reset everything?', html: '<p>This clears your settings, presets, loaded curves and the current EQ, then restarts the interface. Your Equalizer APO config file is left as it is.</p>', buttons: [{ label: 'Cancel', value: false }, { label: 'Reset', primary: true, value: true }] });
    if (ok) { await store.clear(); location.reload(); }
  };
}

/* ================= init ================= */
document.querySelectorAll('#tabs button[data-t]').forEach(b => b.onclick = () => { S.tab = b.dataset.t; renderTab(); persist(); });
// the impulse response's curve isn't saved: re-analyse the WAV (in Rust) so it is back after a restart
if (S.conv.path && !S.conv.resp && api.irReload) api.irReload(S.conv.path).then(f => { Object.assign(S.conv, { info: f.info, resp: Float64Array.from(f.resp) }); update(true); }, () => { S.conv.info = 'The WAV file could not be read. Load it again.'; });
const _update = update;
update = function (full) { _update(full); renderStrip(); };
$('#abxBtn').onclick = abxOpen; $('#exportCfg').onclick = exportDialog;
renderTab(); update(true); renderStrip();
