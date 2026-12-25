# Sculpt EQ

A desktop parametric EQ for Windows that drives [Equalizer APO](https://sourceforge.net/projects/equalizerapo/). It adds a graph you can drag, [squig.link](https://squig.link) measurement import, and an Auto-EQ that fits your headphones to a target.

Since 0.3 it is written in Rust: the filter maths, loudness and Auto-EQ are a Rust library that runs as WebAssembly inside the interface, and the app around it is [Tauri](https://tauri.app) instead of Electron. The installer is a fraction of the size and Auto-EQ is about 15 times faster.

It does not process audio itself. It writes a config file (`sculpt-eq.txt`) into Equalizer APO's `config` folder and includes it from `config.txt`, the same way Peace does. Equalizer APO applies the EQ system-wide, and it keeps running after you close this app.

![Sculpt EQ in the dark theme: a 7Hz Zero 2 measurement, a 5128 target, the Auto-EQ result and seven filters](docs/screenshots/eq-dark.png)

<table><tr>
<td><img src="docs/screenshots/eq-light.png" alt="The same EQ in the light theme"></td>
<td><img src="docs/screenshots/curves-tab.png" alt="The Curves tab: measurements, target and Auto-EQ"></td>
</tr><tr>
<td align="center">Light theme</td>
<td align="center">Curves tab</td>
</tr></table>

<sub>Measurement and target from <a href="https://squig.link">squig.link</a>.</sub>

## Install

1. Download **[Sculpt-EQ-Setup-0.3.2.exe](https://github.com/HazimFiroz/sculpt-eq/releases/download/v0.3.2/Sculpt-EQ-Setup-0.3.2.exe)** (from the [0.3.2 release](https://github.com/HazimFiroz/sculpt-eq/releases/tag/v0.3.2)) and run it. After this, Sculpt EQ updates itself.
2. Install [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) if you haven't, and tick your playback device in its Configurator.
3. Open Sculpt EQ and click the status chip at the top to connect.

The installer is not code-signed, so Windows SmartScreen may show "Windows protected your PC" the first time. Choose **More info**, then **Run anyway**. The source is all here if you'd rather check it first.

**Upgrading from 0.2.x:** the first time 0.3 starts it copies your presets, last session, squig.link address and Equalizer APO folder from the old version (it only reads the old data and never changes it). Settings now live in plain JSON files in `%APPDATA%\com.sculpt.eq`, with a backup of your presets kept each day for two weeks in its `backups` folder.

## Features

- **Interactive EQ graph.** Drag bands for frequency and gain, scroll for Q, shift-click or box-select several bands, lock editing, undo/redo. Peak, low/high shelf, LP, HP, BP, notch and all-pass filters.
- **Stereo options.** Linked, independent left/right, and Mid/Side EQ.
- **squig.link browser.** Paste any squig.link site, search its database and add left/right measurements and targets. Handles the common site layouts, multi-sample sites, and preference bounds. Squig.link-style normalization (loudness in phon, or level at a frequency), smoothing, compensation, Y-axis scale, curve labels.
- **Import and manage curves.** Import ▾ on the graph loads a measurement, a target or EQ filters, or drop files onto the window. Click a curve's name on the graph to hide or show it, or its × to remove it (the Curves tab has the same controls). Recolour offers four colour schemes (one colour-blind safe) or custom colours.
- **Auto-EQ.** Fits peak filters (plus an optional low shelf) to a target, with a correction-strength slider, a frequency range limit, and separate left/right correction.
- **EQ by ear.** For when sweeps don't work for you (many people can't tell a change in pitch from a change in loudness): you only compare the loudness of two bands of noise, ten times, and the app turns your answers into filters using the ISO 226 equal-loudness contours.
- **Tone controls.** Tilt (smooth shelves, or an exact dB/octave slope through Equalizer APO's GraphicEQ), contrast, mono, polarity, crossfeed.
- **Blind test.** Loudness-matched A/B/X test of your EQ against flat.
- **A/B compare** with loudness matching: K-weighted, A-weighted or unweighted, assuming music with the IEC 60268-1 programme spectrum (the default) or pink noise.
- **Tone generator** with a "find and fix a resonance" helper.
- **Convolution** (WAV impulse response) alongside the parametric EQ.
- **Export** as parametric text (Equalizer APO, Peace, squig.link and apps that read AutoEQ text) or as a `GraphicEQ:` curve (Wavelet, JamesDSP).
- **Updates itself.** When a new version is out, a button appears at the top; one click downloads it, installs it silently and reopens the app. Updates are signed, and the app refuses anything that isn't.
- Presets, system tray (closing the window keeps it running there), light and dark themes.

## Requirements

- Windows 10/11 (64-bit)
- [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) installed on the playback device you listen to (use its Configurator)

## Run from source (developers)

Needs [Rust](https://rustup.rs) (stable, with `rustup target add wasm32-unknown-unknown`), Node.js 18+ and the Visual Studio C++ build tools.

```
npm install
npm start
```

or double-click `start.bat`. `npm test` runs the Rust tests and rebuilds the WebAssembly.

## Build the installer

```
npm run dist
```

The installer is written to `target/release/bundle/nsis/`. It is not code-signed, so Windows SmartScreen may warn on first run.

## Release an update

```
node scripts/release.mjs 0.3.1 --notes "What changed" --publish
```

This sets the version everywhere, builds, signs the installer with the updater key, writes `latest.json` and creates the GitHub release with all three files. Leave out `--publish` to only build into `release/0.3.1/`. Installed copies check `https://github.com/HazimFiroz/sculpt-eq/releases/latest/download/latest.json` a few seconds after starting and every six hours, so the release must be marked Latest.

The private signing key lives at `%USERPROFILE%\.tauri\sculpt-eq-updater.key` (or `TAURI_SIGNING_PRIVATE_KEY`). Never commit it, and keep a backup: without it, installed copies can't be updated. The public key is in `src-tauri/tauri.conf.json`.

The installer also removes Sculpt EQ 0.2.x (the Electron version) if it's installed, keeping its saved data so 0.3 can import the presets.

## First launch

Click the status chip at the top. If it says "Not connected", confirm and the app adds `Include: sculpt-eq.txt` to Equalizer APO's `config.txt` (a backup is saved as `config.txt.sculpt-backup`). Click the chip again once connected to run a short audible test.

## How loudness matching works

A/B compare and the blind test match levels from the EQ's own response: it is weighted (K, A or none) and averaged over the assumed spectrum of the music, then the difference is applied to the other side. The default spectrum is IEC 60268-1's simulated programme signal, pink noise shaped like typical music (less weight below about 100 Hz and above about 2 kHz); plain pink noise is available too. It accounts for the EQ only, not your headphone's own response, and it isn't level-dependent the way equal-loudness contours are.

## Notes and limits

- Audio played in exclusive mode or through ASIO bypasses Equalizer APO.
- Exact tilt uses GraphicEQ, an FIR filter, so it adds a little latency. Smooth-shelf tilt does not.
- Crossfeed and Mid/Side are written as Equalizer APO `Copy:` commands.
- Some squig.link sites (for example Crinacle's hangout.audio) encrypt their measurement files and can't be imported directly; export a curve from the site and use Import file instead.
- Preference bounds, targets and compensation come from the squig.link site you load.
- Made almost entirely with claude lol. Was created for my own use and decided it might be useful to some poor soul out there. Heavily inspired by graphworks eq. Check them out here https://graph.headphones.com/eq

## Layout

| Path | What it does |
| --- | --- |
| `crates/dsp` | The Rust core: filters, the frequency grid, ISO 226 loudness and equal-loudness contours, IEC 60268-1 weighting, Auto-EQ fitting, WAV impulse responses, Equalizer APO text |
| `crates/dsp-wasm` | Its WebAssembly interface for the UI (`scripts/build-wasm.mjs` embeds it in `ui/dsp_wasm.js`) |
| `src-tauri` | The desktop app: Equalizer APO files, file dialogs, downloads, storage, the 0.2.x import, tray |
| `ui/index.html`, `ui/styles.css` | Interface |
| `ui/dsp.js`, `ui/bridge.js` | UI helpers and the calls into Rust (WebAssembly and app commands) |
| `ui/app.js` | State, graph, band editing, Equalizer APO config output |
| `ui/panels.js`, `ui/earmatch.js` | Curves, Tone, Tests and Chain tabs, squig.link browser, blind test, export, EQ by ear |
| `scripts/parity.mjs` | Checks the Rust maths against the 0.2.x JavaScript it replaced |

## License

MIT. See [LICENSE](LICENSE). You can use, modify and share this freely, as long as the copyright notice stays with it.
