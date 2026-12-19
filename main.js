const { app, BrowserWindow, ipcMain, dialog, Tray, Menu, nativeImage, net, systemPreferences } = require('electron');
const fs = require('fs');
const path = require('path');

const OUR_FILE = 'sculpt-eq.txt';
const INCLUDE = 'Include: ' + OUR_FILE;
const settingsPath = () => path.join(app.getPath('userData'), 'settings.json');
function loadSettings() { try { return JSON.parse(fs.readFileSync(settingsPath(), 'utf8')); } catch { return {}; } }
function saveSettings(s) { fs.writeFileSync(settingsPath(), JSON.stringify(s, null, 2)); }
function configDir() {
  const s = loadSettings();
  if (s.configDir) return s.configDir;
  const pf = process.env.ProgramFiles || 'C:\\Program Files';
  return path.join(pf, 'EqualizerAPO', 'config');
}
function status() {
  const dir = configDir();
  const r = { dir, exists: fs.existsSync(dir), writable: false, included: false, file: path.join(dir, OUR_FILE) };
  if (!r.exists) return r;
  try { fs.accessSync(dir, fs.constants.W_OK); r.writable = true; } catch {}
  try {
    const cfg = fs.readFileSync(path.join(dir, 'config.txt'), 'utf8');
    r.included = cfg.split(/\r?\n/).some(l => l.trim().toLowerCase() === INCLUDE.toLowerCase());
  } catch {}
  return r;
}

let tray = null, mainWin = null;
function createWindow() {
  const win = new BrowserWindow({
    width: 1400, height: 880, minWidth: 1050, minHeight: 700,
    backgroundColor: '#0e0e10',
    title: 'Sculpt EQ',
    titleBarStyle: 'hidden',
    titleBarOverlay: { color: '#0e0e10', symbolColor: '#c9c9cd', height: 48 },
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false }
  });
  mainWin = win;
  win.setMenuBarVisibility(false);
  win.loadFile('index.html');
  ipcMain.removeHandler('ui:overlay');
  ipcMain.handle('ui:overlay', (_e, c) => { try { win.setTitleBarOverlay({ color: c.color, symbolColor: c.symbol, height: 48 }); } catch {} });
}

const gotLock = app.requestSingleInstanceLock();
if (!gotLock) app.quit();
else app.whenReady().then(() => {
  ipcMain.handle('apo:status', () => status());
  ipcMain.handle('app:version', () => app.getVersion());
  const accentHex = () => { try { return '#' + String(systemPreferences.getAccentColor()).slice(0, 6); } catch { return '#0078d4'; } };
  ipcMain.handle('sys:accent', () => accentHex());
  try { systemPreferences.on('accent-color-changed', (_e, c) => { if (mainWin) mainWin.webContents.send('sys:accent', '#' + String(c).slice(0, 6)); }); } catch {}
  ipcMain.handle('apo:write', (_e, text) => {
    const st = status();
    try { fs.writeFileSync(st.file, text, 'utf8'); return { ok: true, file: st.file }; }
    catch (e) { return { ok: false, error: e.code === 'EPERM' || e.code === 'EACCES' ? 'No permission to write to ' + st.dir : String(e.message) }; }
  });
  ipcMain.handle('apo:connect', () => {
    const st = status();
    try {
      const cfgPath = path.join(st.dir, 'config.txt');
      let cfg = '';
      try { cfg = fs.readFileSync(cfgPath, 'utf8'); } catch {}
      const bak = cfgPath + '.sculpt-backup';
      if (!fs.existsSync(bak) && cfg) fs.writeFileSync(bak, cfg);
      if (!st.included) fs.writeFileSync(cfgPath, cfg.replace(/\s*$/, '') + (cfg ? '\r\n' : '') + INCLUDE + '\r\n');
      return { ok: true };
    } catch (e) { return { ok: false, error: String(e.message) }; }
  });
  ipcMain.handle('apo:disconnect', () => {
    const st = status();
    try {
      const cfgPath = path.join(st.dir, 'config.txt');
      const cfg = fs.readFileSync(cfgPath, 'utf8');
      const out = cfg.split(/\r?\n/).filter(l => l.trim().toLowerCase() !== INCLUDE.toLowerCase()).join('\r\n');
      fs.writeFileSync(cfgPath, out);
      return { ok: true };
    } catch (e) { return { ok: false, error: String(e.message) }; }
  });
  ipcMain.handle('apo:chooseDir', async () => {
    const r = await dialog.showOpenDialog({ properties: ['openDirectory'], title: 'Select the Equalizer APO config folder' });
    if (r.canceled) return status();
    const s = loadSettings(); s.configDir = r.filePaths[0]; saveSettings(s);
    return status();
  });
  ipcMain.handle('file:open', async (_e, title) => {
    const r = await dialog.showOpenDialog({ title, properties: ['openFile'], filters: [{ name: 'Text / CSV', extensions: ['txt', 'csv', 'tsv'] }, { name: 'All files', extensions: ['*'] }] });
    if (r.canceled) return null;
    return { name: path.basename(r.filePaths[0]), text: fs.readFileSync(r.filePaths[0], 'utf8') };
  });
  ipcMain.handle('file:save', async (_e, name, text) => {
    const r = await dialog.showSaveDialog({ defaultPath: name, filters: [{ name: 'Text', extensions: ['txt'] }] });
    if (r.canceled) return false;
    fs.writeFileSync(r.filePath, text); return true;
  });
  ipcMain.handle('file:openBinary', async (_e, title) => {
    const r = await dialog.showOpenDialog({ title, properties: ['openFile'], filters: [{ name: 'WAV', extensions: ['wav'] }] });
    if (r.canceled) return null;
    return { name: path.basename(r.filePaths[0]), path: r.filePaths[0], data: fs.readFileSync(r.filePaths[0]) };
  });
  ipcMain.handle('net:fetchText', async (_e, url) => {
    try {
      const u = new URL(url); if (u.protocol !== 'https:') return { ok: false, error: 'Only https:// addresses are allowed' };
      const ac = new AbortController(); const t = setTimeout(() => ac.abort(), 20000);
      const r = await net.fetch(url, { signal: ac.signal }); clearTimeout(t);
      if (!r.ok) return { ok: false, error: 'HTTP ' + r.status };
      const text = await r.text(); if (text.length > 20 * 1024 * 1024) return { ok: false, error: 'Response too large' };
      return { ok: true, text };
    } catch (e) { return { ok: false, error: String(e.message || e) }; }
  });
  let trayState = { bypass: false, mute: false };
  const buildTray = () => tray && tray.setContextMenu(Menu.buildFromTemplate([
    { label: 'Show Sculpt EQ', click: () => { if (mainWin) { mainWin.show(); mainWin.focus(); } } },
    { type: 'separator' },
    { label: 'Bypass', type: 'checkbox', checked: trayState.bypass, click: () => mainWin && mainWin.webContents.send('tray:cmd', 'bypass') },
    { label: 'Mute', type: 'checkbox', checked: trayState.mute, click: () => mainWin && mainWin.webContents.send('tray:cmd', 'mute') },
    { type: 'separator' }, { label: 'Quit', click: () => app.quit() }]));
  ipcMain.on('tray:state', (_e, st) => { trayState = st; buildTray(); });
  createWindow();
  try { tray = new Tray(nativeImage.createFromPath(path.join(__dirname, 'tray.png'))); tray.setToolTip('Sculpt EQ'); tray.on('click', () => { if (mainWin) { mainWin.show(); mainWin.focus(); } }); buildTray(); } catch {}
});
app.on('second-instance', () => { const w = BrowserWindow.getAllWindows()[0]; if (w) { if (w.isMinimized()) w.restore(); w.focus(); } });
app.on('window-all-closed', () => app.quit());
