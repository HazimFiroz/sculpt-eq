'use strict';
/* ================= in-app updates =================
   A chip in the header appears when GitHub has a newer signed release. One click downloads it (with
   progress), saves the session, and installs it silently; Sculpt EQ then reopens on the new version.
   Equalizer APO keeps applying the EQ throughout, so the sound doesn't change while it updates. */
const UPD = { info: null, busy: false };
function paintUpdate(label, pct) {
  const b = $('#updChip'); if (!b) return;
  b.hidden = !UPD.info; if (!UPD.info) return;
  b.classList.toggle('busy', UPD.busy); b.style.setProperty('--p', (pct == null ? 0 : pct) + '%');
  $('#updText').textContent = label || `Update ${UPD.info.version} available · Install`;
  b.title = UPD.busy ? '' : `Sculpt EQ ${UPD.info.version} (you have ${UPD.info.current}). Click to download and install it; the app reopens by itself.` + (UPD.info.notes ? '\n\n' + UPD.info.notes : '');
}
async function checkForUpdate(manual) {
  if (UPD.busy) return;
  if (!api.updateCheck) { if (manual) toast('Updates work in the installed app'); return; }
  try {
    UPD.info = await api.updateCheck(); paintUpdate();
    if (manual) toast(UPD.info ? `Sculpt EQ ${UPD.info.version} is available. Click the update button at the top to install it.` : "You're on the latest version");
  } catch (e) { if (manual) toast('Could not check for updates: ' + e); } // offline etc.: quietly try again later
}
async function installUpdate() {
  if (UPD.busy || !UPD.info) return;
  UPD.busy = true; paintUpdate('Downloading…', 0);
  clearTimeout(saveT); persist(); // the session is saved before the installer closes the app
  try { await api.updateInstall(); }
  catch (e) { UPD.busy = false; paintUpdate(); toast('The update could not be installed: ' + e); }
}
if ($('#updChip')) {
  $('#updChip').onclick = installUpdate;
  if (api.onUpdateProgress) api.onUpdateProgress(p => { if (!UPD.busy) return; const pct = p.total ? Math.min(100, Math.round(p.downloaded / p.total * 100)) : null; paintUpdate(pct == null ? `Downloading… ${(p.downloaded / 1048576).toFixed(1)} MB` : `Downloading… ${pct}%`, pct); });
  if (api.onUpdateInstalling) api.onUpdateInstalling(() => paintUpdate('Installing… Sculpt EQ will reopen', 100));
  setTimeout(() => checkForUpdate(false), 4000);
  setInterval(() => checkForUpdate(false), 6 * 3600 * 1000);
}
