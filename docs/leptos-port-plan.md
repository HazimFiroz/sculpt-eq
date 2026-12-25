# Plan: port the Sculpt EQ interface from JavaScript to Rust (Leptos)

## Goal

Replace the interface's hand-written JavaScript (`ui/app.js`, `ui/panels.js`, `ui/earmatch.js`, `ui/dsp.js`,
`ui/update.js`, `ui/bridge.js`, about 160 KB) with a Rust interface built on [Leptos](https://leptos.dev), running in
the existing Tauri webview. When it's done, the app looks and behaves exactly as 0.3.x does, and the only non-Rust
code left is the stylesheet, the page skeleton and the fonts.

## What does not change

- **The design.** `ui/styles.css`, `ui/fonts.css`, `ui/fonts/` and the class names in `ui/index.html` are the visual
  contract. DESIGN.md (and `.impeccable/design.json`) describe it. The Leptos components emit the same DOM structure
  and classes, so the stylesheet keeps working unchanged.
- **Tauri and everything around it.** `src-tauri` keeps the commands it has today (`apo_status`, `apo_write`,
  `apo_connect`, `apo_disconnect`, `apo_choose_dir`, `file_open`, `file_save`, `ir_load`, `ir_reload`, `fetch_text`,
  `store_set`, `store_clear`, `app_version`, `sys_accent`, `set_close_to_tray`,
  `tray_state`, `update_check`, `update_install`), the tray, close-to-tray, single instance, signed updater and
  installer hooks.
- **The maths.** `crates/dsp` is not modified: filters, grid, ISO 226 / IEC 60268-1 loudness, the Auto-EQ fitter,
  WAV impulse responses, Equalizer APO text. The new interface calls it directly as a Rust dependency instead of
  through `crates/dsp-wasm`'s shared buffers.
- **Saved data.** `state.json` and `presets.json` in `%APPDATA%\com.sculpt.eq` keep exactly the same schema (see
  `PERSIST`, `persist()` and `restore()` in `ui/app.js`, including the one-time migration flags `nz2`, `ui2`, `ui4`,
  `ui5`). Existing users must open the Rust version and find their presets, session, squig.link address, colours and
  panel width untouched. The store is also fed to the page as `window.__SCULPT_STORE__`.
- **The Equalizer APO output.** For the same state, the generated `sculpt-eq.txt` must be byte-identical to what the
  JavaScript writes (`buildConfig()` in `ui/app.js`).

## Approach: build it alongside, switch when it matches

Mixing Leptos islands into the JavaScript page would mean two owners of one shared state, which is fragile. Instead:

1. Build the Leptos interface as a new crate, `crates/ui`, compiled to WebAssembly with Trunk into `ui-dist/`. It links
   `ui/styles.css` and `ui/fonts/` from the existing folder, so there is one copy of the design.
2. Releases keep shipping from the JavaScript interface (`frontendDist: ../ui`) until the Rust one reaches parity.
3. During development, `tauri.conf.json` gets a dev-only configuration (or an environment switch) that points the
   webview at `ui-dist/` instead, so the Rust interface can be run inside the real app.
4. At parity: point `frontendDist` and `beforeBuildCommand` at the Trunk build, delete the JavaScript files and
   `crates/dsp-wasm` plus `scripts/build-wasm.mjs`, and release.

## Architecture of `crates/ui`

- **State:** one `State` struct mirroring the JavaScript `S` object (bands for L, R, M and S; edit mode; preamp and
  volume; tone (tilt, contrast, crossfeed, polarity, mono); measurements; target; comparison slots A and B; squig.link
  site; view options; panel width and visibility; theme and accent; curve colour scheme), held in Leptos signals
  (`RwSignal` or a store) with the same field names as the JSON so serde reads and writes it directly.
- **Undo and redo:** a history of state snapshots, as `pushHist()`, `undo()` and `redo()` do now.
- **Tauri calls:** a small `tauri.rs` module that calls `window.__TAURI__.core.invoke` through `wasm-bindgen`
  (`withGlobalTauri` is already on). Wrap each command in a typed async function. Events (`tray-cmd`, `accent`,
  `before-quit`, `update-progress`, `update-installing`) go through `window.__TAURI__.event.listen`.
- **Writing the EQ:** the same debounce as `scheduleWrite()` and `doWrite()`, calling `crates/dsp`'s Equalizer APO
  text builder, then `apo_write`.
- **Graph:** a `<canvas>` drawn through `web-sys`' `CanvasRenderingContext2d`, porting `draw()` line for line (curve
  colours from CSS variables, the band ruler, the vertical legend in the bottom-left corner, state marks), plus
  pointer, wheel and keyboard handling (`hit()`, `rulerHit()`, marquee selection, nudging). The curve thickness
  setting scales every curve.
- **Audio:** the tone generator, EQ by ear and blind test use Web Audio through `web-sys` (`AudioContext`,
  `BiquadFilterNode`, `GainNode`, buffer sources), mirroring `ui/earmatch.js` and the generator code in
  `ui/panels.js`.
- **Components** (one module each), matching today's sections:
  `header` (brand, APO status chip, update chip, preset picker, preamp, red Auto-EQ key, theme, settings, window
  buttons), `tools_row` (curves summary, Import menu, squig.link, normalise, zoom, View menu), `setup_strip`,
  `graph`, `band_list`, `band_editor` (flat dials, sliders, key switches), `multi_editor`, `tab_rail` (the waveform
  canvas), `tabs::{tone, curves, tests, chain}`, `quick_fit`, `dock` (edit, compare with the loudness-match menu,
  volume, mute and bypass), `status_bar`, `modal`, `toast`, `squig_browser`, `blind_test`, `eq_by_ear`, `export`,
  `settings`, `colours` (schemes and custom colours with clash warnings).

## Order of work (each phase ends with something runnable)

0. **Baseline.** Write `docs/ui-parity-checklist.md`: every control and behaviour of 0.3.x, grouped by area, including
   the quiet rules that are easy to lose:
   - a preset remembers its headphone, and asks when you apply it to a different one
   - linked editing copies L to R
   - slot B can be "EQ off"
   - Auto preamp
   - loudness matching weights
   - EQ by ear starts paused, confirms before closing, and its results
   - squig.link generation tokens, so a slow load can't overwrite a newer one
   - squig.link database discovery (sites with several databases, front pages that only link to them)
   - recolour schemes and clash warnings
   - dialogs anchored at the top, growing downward
   - undo toasts
   - close-to-tray notice
   - the 0.2.x import, done on the Rust side

   Add automated checks where possible: a Node script that runs the JavaScript `buildConfig()` on a set of saved states
   and stores the outputs as golden files, for phase 2 to compare against.
1. **Scaffold.** `crates/ui` with Leptos (client-side rendering), Trunk config, the dev switch in Tauri, and the static
   page shell rendered from components (header, tools row, graph area, panel, dock and status bar, all empty), styled
   by the existing CSS. Check it renders identically with `impeccable shot` against the JavaScript version.
2. **State, persistence and output.** `State` with serde, loading from `window.__SCULPT_STORE__`, saving with
   `store_set` (debounced 400 ms, plus on hide and before quit), undo and redo, preset save, load and update, and
   writing the Equalizer APO config. Pass the golden-file comparison from phase 0.
3. **Header and dock.** Preset picker and the headphone-mismatch dialog, preamp and Auto, the APO status chip and its
   dialogs (connect, test, errors), theme and accent, edit modes (L, Linked, R, Mid/Side), undo, redo, clear and lock,
   A/B compare and loudness match, volume, mute and bypass, status bar, tray state.
4. **Band list and editor.** Rows, renaming, keyboard navigation, the dials (drag, wheel, arrows, double-click to
   reset), sliders mode, type switch and More types, key switches, Inspect, move to the other channel, and the
   multi-selection editor.
5. **Graph.** Port `draw()` and its input handling exactly. Compare screenshots of both interfaces with the same saved
   state, in both themes, at 1440×900 and 1050×700.
6. **Panels.** Tone, Curves (offsets, channel picker, eye and with-EQ toggles, target tilt, compensate), Quick fit
   (Auto-EQ card with strength slider), Chain (convolution), Export, Settings, the waveform tab rail, panel resize and
   collapse.
7. **squig.link browser.** Site resolution through `squigsites.json`, config probing for old and modern tools, phone
   books, multi-sample averaging, targets, preference bounds, database discovery and caching, and the generation token
   that discards stale loads.
8. **Audio tools.** Tone generator and resonance marker, EQ by ear, blind test.
9. **Updater and first run.** Update chip and progress, setup strip, close-to-tray notice.
10. **Switch over.** Run through the whole parity checklist in the real app, then switch `frontendDist`, remove the
    JavaScript, `crates/dsp-wasm` and `scripts/build-wasm.mjs`, update the README (layout table, the "written in Rust"
    paragraph) and DESIGN.md if anything moved, and release.

    As part of the new build pipeline, make updater signing optional for `npm run dist`. Today
    `createUpdaterArtifacts: true` in `src-tauri/tauri.conf.json` makes the build fail at the end for anyone without
    the maintainer's signing key. `npm run dist` should build a working, unsigned-for-updates installer when no key is
    available (no `TAURI_SIGNING_PRIVATE_KEY` in the environment and no key file), for example by passing
    `--config '{"bundle":{"createUpdaterArtifacts":false}}'` to `tauri build`. It should print one line saying update
    signatures were skipped. With a key, it builds and signs as now. `scripts/release.mjs` must keep requiring the key,
    because a release without signatures would strand installed copies. Update the README's "Build the installer"
    section to say an installer built from source doesn't produce update signatures, without naming any key location
    or release steps.

## How to test

- `cargo test --workspace` stays green throughout. Add unit tests for the state model, preset logic, the APO output
  (golden files), squig.link parsing, and colour clash rules, since these are now plain Rust.
- Visual parity: `impeccable shot` of both interfaces with an injected demo state. `docs/screenshots/` shows the
  expected look; the demo used a public 7Hz Zero 2 measurement from squig.link with its 5128 target.
- Real-app checks run through the installer, started from the user's Terminal panel.

## Process rules for this repository (from earlier sessions)

- **Never launch Sculpt EQ from Claude's own shell.** Its virtualised AppData once made Chromium delete the user's
  real presets. Install and run the app only through the Terminal panel (`run_in_terminal`), which runs outside that
  container, and prefer test data.
- Building, signing and releasing: follow `RELEASING.local.md` in the repository root. It's a local-only file
  (ignored through `.git/info/exclude`), so never copy its contents, the signing key's location or the release steps
  into tracked files.
- Commit and push only when the user asks. Releases need the user's go-ahead.

## Risks

- **Web Audio and canvas through `web-sys`** are verbose, but they map one to one. Keep the JavaScript open beside the
  port.
- **Reactivity during drags:** band drags fire on every pointer move. Batch updates and redraw the canvas once per
  frame, rather than re-rendering components.
- **Bundle size and start-up time:** check the release WebAssembly size (use `opt-level = "z"` and `wasm-opt` if
  needed) and that the window still opens without a visible delay.
- **Silent behaviour loss:** the checklist from phase 0 is the defence. Don't skip it.
