const { contextBridge, ipcRenderer, webFrame } = require('electron');
contextBridge.exposeInMainWorld('apo', {
  status: () => ipcRenderer.invoke('apo:status'),
  write: t => ipcRenderer.invoke('apo:write', t),
  connect: () => ipcRenderer.invoke('apo:connect'),
  disconnect: () => ipcRenderer.invoke('apo:disconnect'),
  chooseDir: () => ipcRenderer.invoke('apo:chooseDir'),
  openFile: title => ipcRenderer.invoke('file:open', title),
  saveFile: (n, t) => ipcRenderer.invoke('file:save', n, t),
  openBinary: t => ipcRenderer.invoke('file:openBinary', t),
  fetchText: u => ipcRenderer.invoke('net:fetchText', u),
  onTray: cb => ipcRenderer.on('tray:cmd', (_e, c) => cb(c)),
  trayState: s => ipcRenderer.send('tray:state', s),
  version: () => ipcRenderer.invoke('app:version'),
  systemAccent: () => ipcRenderer.invoke('sys:accent'),
  onAccent: cb => ipcRenderer.on('sys:accent', (_e, c) => cb(c)),
  setZoom: f => webFrame.setZoomFactor(f),
  overlay: c => ipcRenderer.invoke('ui:overlay', c)
});
