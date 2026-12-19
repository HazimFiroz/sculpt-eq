# Sculpt EQ

A desktop parametric EQ for Windows that drives [Equalizer APO](https://sourceforge.net/projects/equalizerapo/). It adds a graph you can drag, [squig.link](https://squig.link) measurement import, and an Auto-EQ that fits your headphones to a target.

It does not process audio itself. It writes a config file (`sculpt-eq.txt`) into Equalizer APO's `config` folder and includes it from `config.txt`, the same way Peace does. Equalizer APO applies the EQ system-wide, and it keeps running after you close this app.

## Install

1. Download **Sculpt-EQ-Setup-x.y.z.exe** from the [latest release](https://github.com/HazimFiroz/sculpt-eq/releases/latest) and run it.
2. Install [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) if you haven't, and tick your playback device in its Configurator.
3. Open Sculpt EQ and click the status chip at the top to connect.

The installer is not code-signed, so Windows SmartScreen may show "Windows protected your PC" the first time. Choose **More info**, then **Run anyway**. The source is all here if you'd rather check it first.

## Features

- **Interactive EQ graph.** Drag bands for frequency and gain, scroll for Q, shift-click or box-select several bands, lock editing, undo/redo. Peak, low/high shelf, LP, HP, BP, notch and all-pass filters.
- **Stereo options.** Linked, independent left/right, and Mid/Side EQ.
- **squig.link browser.** Paste any squig.link site, search its database and add left/right measurements and targets. Handles the common site layouts, multi-sample sites, and preference bounds. Squig.link-style normalization (loudness in phon, or level at a frequency), smoothing, compensation, Y-axis scale, curve labels.
- **Auto-EQ.** Fits peak filters (plus an optional low shelf) to a target, with a correction-strength slider, a frequency range limit, and separate left/right correction.
- **Tone controls.** Tilt (smooth shelves, or an exact dB/octave slope through Equalizer APO's GraphicEQ), contrast, mono, polarity, crossfeed.
- **Blind test.** Loudness-matched A/B/X test of your EQ against flat.
- **A/B compare** with K-weighted, A-weighted or unweighted loudness matching.
- **Tone generator** with a "find and fix a resonance" helper.
- **Convolution** (WAV impulse response) alongside the parametric EQ.
- **Export** as parametric text (Equalizer APO, Peace, squig.link and apps that read AutoEQ text) or as a `GraphicEQ:` curve (Wavelet, JamesDSP).
- Presets, system tray, light and dark themes.

## Requirements

- Windows 10/11 (64-bit)
- [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) installed on the playback device you listen to (use its Configurator)

## Run from source (developers)

Needs Node.js 18+.

```
npm install
npm start
```

or double-click `start.bat`.

## Build the installer

```
npm run dist
```

The installer is written to `dist/`. It is not code-signed, so Windows SmartScreen may warn on first run.

## First launch

Click the status chip at the top. If it says "Not connected", confirm and the app adds `Include: sculpt-eq.txt` to Equalizer APO's `config.txt` (a backup is saved as `config.txt.sculpt-backup`). Click the chip again once connected to run a short audible test.

## Notes and limits

- Audio played in exclusive mode or through ASIO bypasses Equalizer APO.
- Exact tilt uses GraphicEQ, an FIR filter, so it adds a little latency. Smooth-shelf tilt does not.
- Crossfeed and Mid/Side are written as Equalizer APO `Copy:` commands.
- Some squig.link sites (for example Crinacle's hangout.audio) encrypt their measurement files and can't be imported directly; export a curve from the site and use Import file instead.
- Preference bounds, targets and compensation come from the squig.link site you load.
- Made almost entirely with claude lol. Was created for my own use and decided it might be useful to some poor soul out there. Heavily inspired by graphworks eq. Check them out here https://graph.headphones.com/eq

## Layout

| File | What it does |
| --- | --- |
| `main.js`, `preload.js` | Electron main process: config file access, file dialogs, network requests, tray |
| `index.html`, `styles.css` | Interface |
| `dsp.js` | Filter maths, loudness normalization, Auto-EQ fitting |
| `app.js` | State, graph, band editing, Equalizer APO config output |
| `panels.js` | Curves, Tone, Tone Gen and Chain tabs, squig.link browser, blind test, export |

## License

MIT. See [LICENSE](LICENSE). You can use, modify and share this freely, as long as the copyright notice stays with it.
