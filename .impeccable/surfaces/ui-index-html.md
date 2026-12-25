---
version: 1
slug: "ui-index-html"
primary_target: "ui/index.html"
related_targets: ["ui/styles.css","ui/app.js","ui/panels.js"]
---

# Surface brief: Sculpt EQ main window (and its dialogs)

- **Mode:** Operate. Whole app: main window plus every dialog (squig.link, Settings, Export, Blind test, EQ by ear, connect/test, update chip).
- **Audience and scene:** beginners and EQ enthusiasts on Windows; reference scene is an evening tuning session at a desk in a dim room, headphones on. Dark is the reference theme; light is designed to the same standard.
- **Job:** load a headphone and a target, run Auto-EQ, fine-tune a band, compare A/B or blind-test, then leave it running system-wide through Equalizer APO.
- **Constraints:** graph maths, existing interactions (drag, wheel for Q, shortcuts), DSP, the Auto-EQ algorithm, functionality, information density and expert workflows stay untouched. Works from a 1050×700 window. Fonts bundled offline (Archivo, Martian Mono, Doto). Signature red accent by default; the accent picker stays. WCAG AA contrast in both themes. Critique findings P0–P2 from `.impeccable/critique/2026-12-25T13-44-39Z__ui-index-html.md` are in scope (F11's filter pruning excluded: it would change the Auto-EQ algorithm).
- **Chosen composition:** `.impeccable/mocks/decision/hybrid.html` (Numbered panel layout in the Spectrogram rail look, with the user's corrections).
- **Open decisions:** none.

## Direction contract

**THESIS:** Sculpt EQ is a calibrated instrument, not a plugin skin: the frequency axis is a ruler and every band is a numbered tick whose line form is its state, while the controls are flat, printed, tactile objects. It refuses the category default of colourful glowing nodes on rounded floating panels.

**OWN-WORLD:** Flat charcoal ground (#121212) split only by hairlines, bone ink (#e8e4da), raised secondary grey (~#9d998f, AA), one signal red (#ff3d2e) reserved for what can be pressed or is active. Curves: left bone, right steel blue (#7fa6c2), target dashed grey, result heavy bone, EQ red. Sentence-case Archivo for names, condensed tracked caps only for small section labels, Martian Mono only for numbers, Doto for a few dot-matrix status marks. Flat rotary dials with printed 270° calibration rings and a single red index line; calibrated sliders with fine ticks and a red index; segmented switches with a filled bone active segment; square key switches that print their state inside and light a red dot when on. Light theme inverts to warm paper (#efece4) with charcoal ink and the same red.

**STORY:** The listener sees at once that the EQ is live system-wide, which headphone and target are loaded, and that "Auto-EQ to <target>" is the next step. They tune a band by dragging it on the graph or turning its dials in the side panel, compare A/B at matched loudness, and trust that nothing changes without them seeing it.

**FIRST VIEWPORT:** Header row: wordmark, live status, preset name, calibrated preamp slider with Auto toggle, the red Auto-EQ key, Settings, window controls. Tools row over the graph: loaded curves, Import, squig.link, Normalise, Zoom, View. The graph fills the left area with numbered band handles and the band ruler under the plot (solid on, dashed off, doubled red open). Right panel (resizable, collapsible): tick-rail tabs; the open band's name, type switch, three flat dials with readouts and key switches; the numbered band list. Bottom control strip: Edit, Compare, Volume, Mute, Bypass. Status bar beneath.

**FORM:** Re-roll round 1, candidate 3 (mid-century hi-fi instruction leaflet, "Numbered panel") supplying the layout, fused at the user's direction with the round's competitive challenger operate-c-emission-line-rail ("Spectrogram rail") supplying the look, translated into the user-pinned brief and steer (Record sleeve palette and technical type, Teenage Engineering-style tactile controls). seed:0d294a8ead6d2a70

**FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
