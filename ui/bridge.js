'use strict';
/* The interface's link to the Rust backend (src-tauri). Defines window.apo, which dsp.js picks up as `api`.
   Without Tauri (the page opened in a plain browser) nothing is defined and dsp.js uses its stub. */
(() => {
  const T = window.__TAURI__; if (!T) { document.documentElement.classList.add('nowin'); return; }
  const inv = T.core.invoke, listen = T.event.listen, win = T.window.getCurrentWindow(), wv = T.webview.getCurrentWebview();
  let tray = '';
  window.apo = {
    status: () => inv('apo_status'),
    write: text => inv('apo_write', { text }),
    connect: () => inv('apo_connect'),
    disconnect: () => inv('apo_disconnect'),
    chooseDir: () => inv('apo_choose_dir'),
    openFile: title => inv('file_open', { title }),
    saveFile: (name, text) => inv('file_save', { name, text }),
    loadIR: () => inv('ir_load'),
    irReload: path => inv('ir_reload', { path }),
    fetchText: url => inv('fetch_text', { url }),
    onTray: cb => listen('tray-cmd', e => cb(e.payload)),
    trayState: s => { const k = JSON.stringify(s); if (k !== tray) { tray = k; inv('tray_state', s); } },
    version: () => inv('app_version'),
    systemAccent: () => inv('sys_accent'),
    onAccent: cb => listen('accent', e => cb(e.payload)),
    setZoom: f => wv.setZoom(f),
    storeSet: (key, value) => inv('store_set', { key, value }).catch(e => console.error('could not save', key, e)),
    storeClear: () => inv('store_clear'),
    setCloseToTray: on => inv('set_close_to_tray', { on }),
    onBeforeQuit: cb => listen('before-quit', cb),
    updateCheck: () => inv('update_check'),
    updateInstall: () => inv('update_install'),
    onUpdateProgress: cb => listen('update-progress', e => cb(e.payload)),
    onUpdateInstalling: cb => listen('update-installing', () => cb()),
    win
  };
  // window buttons (the window has no system title bar, like the Electron version's overlay)
  const b = id => document.getElementById(id);
  b('wMin').onclick = () => win.minimize();
  b('wMax').onclick = () => win.toggleMaximize();
  b('wClose').onclick = () => (window.closeWindow ? window.closeWindow() : win.close());
  const maxIcon = async () => { const m = await win.isMaximized(); b('wMax').innerHTML = `<svg class="ic"><use href="#i-${m ? 'restore' : 'max'}"/></svg>`; b('wMax').title = m ? 'Restore' : 'Maximise'; };
  win.onResized(maxIcon); maxIcon();
})();
