# Interface parity checklist

Every control and behaviour of the JavaScript interface (0.3.2 plus the unreleased database-discovery fix), for checking the Leptos port described in [leptos-port-plan.md](leptos-port-plan.md). Tick a line only after seeing it work in the Rust interface.

**(quiet)** marks rules that nothing on screen announces, which makes them the easiest to lose. Where it helps, the JavaScript name is in brackets. Section 20 lists odd behaviour that a port could "fix" by accident.

Both interfaces were compared automatically (page structure, screenshots, saved data, the Equalizer APO text, sounds) before the JavaScript one was removed. `cargo test --workspace` keeps checking the golden files.

## 1. State, saving and starting

### Files and keys
- [ ] The store has three keys: `state`, `presets` and `squig` (the last database address, a plain string). The backend refuses any other key.
- [ ] Stored data is read from `window.__SCULPT_STORE__`. Without it (a plain browser), `localStorage` keys `sculpt.<key>` are used.
- [ ] `state` holds exactly the `PERSIST` keys plus `meas`, `target`, `bounds`, `conv` and the flags `nz2`, `ui2`, `ui4`, `ui5` (all 1).
- [ ] **(quiet)** Saved curve data (`meas[].data`, `target.data`, `bounds.up/lo/df`) is rounded to 2 decimals.
- [ ] **(quiet)** `target` keeps only `name`, `off` and `data`; `conv` keeps only `path`, `name`, `on` and `swap`. The impulse response's curve and description are not saved.
- [ ] **(quiet)** Measurements are saved with every field they have (`id, name, data, ch, on, res, color, customColor, pre, off, src, srcName, site, item`), so unknown fields must survive a round trip.
- [ ] Bands keep `on, t, f, g, q, lock` and the optional `name`. Fields the port doesn't know must survive.
- [ ] Not saved, so back to defaults on every start: selection, undo history, A/B slots and current slot, inspect, connection test, blind test, tone generator, resonance marks, lock editing, impulse-response curve, the last Auto-EQ signature (`autoSig`).

### When it saves
- [ ] 400 ms after the last change (`update()` restarts the timer).
- [ ] At once when the page is hidden, before quitting (`before-quit`), before closing the window and before installing an update. The pending timer is cancelled each time.
- [ ] At once for: tab switch, panel width and visibility, interface size, curve thickness, export headroom, separate left/right, close-to-tray.
- [ ] A failed save is logged to the console and never interrupts the user.

### Restoring
- [ ] First run (no `state`): flat bands at 60, 1000 and 8000 Hz on both channels.
- [ ] Missing keys keep their defaults, one by one.
- [ ] **(quiet)** Without `ui4`, and not in Mid/Side, with different L and R: R becomes a copy of L, editing is Linked.
- [ ] **(quiet)** Without `ui2`: `matchOpt.indep` is turned off, and editing is Linked if L equals R (and not Mid/Side).
- [ ] **(quiet)** Without `nz2`: normalise is reset to dB mode, 40 phon, 500 Hz.
- [ ] **(quiet)** Without `ui5`: the accent `white` becomes `signal`. An unknown accent always becomes `signal`.
- [ ] An unknown tab becomes `bands`.
- [ ] **(quiet)** A curve whose colour isn't in any scheme gets the Steel and amber colour for its position, unless `customColor` is set.
- [ ] New measurement ids continue from the highest restored id. Restored curves without an id get one.
- [ ] A saved impulse response is re-analysed at start (`ir_reload`). If the WAV can't be read, the Chain tab says "The WAV file could not be read. Load it again."
- [ ] Start-up order: restore, theme, presets, panel, first draw, `apo_status`, then the EQ is written if the folder exists and is writable.
- [ ] The 0.2.x import is done by the backend before the page loads. The interface only sees the result, which has none of the newer flags.

## 2. Editing model

- [ ] Linked editing copies L to R after every band change (`changed()`), so R always follows.
- [ ] Choosing Linked while L and R differ copies L over R, can be undone, and says "Linked: the right channel now follows the left. Ctrl+Z undoes it."
- [ ] Mid/Side edits separate M and S lists. L and R are kept and come back when it's switched off.
- [ ] Switching Mid/Side on selects Mid and shows a toast. Switching it off gives Linked if L equals R, else L.
- [ ] Undo covers L, R, M, S, preamp, tilt, contrast, Mid/Side, crossfeed and volume, and holds 150 steps.
- [ ] **(quiet)** An undo step is only added if something differs from the last one. Adding one clears redo.
- [ ] Undo and redo clear the selection and correct the edit mode if it no longer applies (`fixEdit()`).
- [ ] The undo and redo buttons are disabled when there is nothing to undo or redo.
- [ ] **(quiet)** After each update, selected indexes that no longer exist are dropped and the last remaining one becomes current.
- [ ] Undoable deletions say so in a toast: "Band deleted. Ctrl+Z brings it back.", "Bands deleted…", "All bands deleted…", "EQ cleared…", EQ by ear.
- [ ] Limits: frequency 10–22000 Hz typed and 20–20000 Hz dragged; gain ±30 dB; Q 0.05–50.
- [ ] Gain only applies to peak and shelves. Other types ignore gain edits and sit on the 0 dB line.

## 3. Equalizer APO output

- [ ] Every golden case is byte-identical, for the live file, the parametric export and the GraphicEQ export.
- [ ] **(quiet)** Preamp numbers follow JavaScript's `toFixed(1)`: decided on the exact binary value, ties away from zero, and `-0.0` is possible. `sculpt_dsp::apo::fixed` multiplies first, so it gives `-0.2` for −0.15 where JavaScript gives `-0.1` (golden case `preamp-rounding-is-exact`).
- [ ] Priority: blind test, connection test, EQ by ear, bypass, inspect, normal.
- [ ] Normal order: preamp, convolution, L/R swap, polarity, mono, then filters.
- [ ] Auto preamp is minus the largest boost of either processed channel, including tilt, contrast and crossfeed (never above 0). Volume and the loudness-match gain are added on top.
- [ ] Mute writes −120 dB and keeps the filters. Bypass writes no filters at all.
- [ ] Contrast scales peak filters only.
- [ ] Smooth tilt adds two shelves of half the amount each, centred on 633 Hz. Exact tilt is one `GraphicEQ:` line.
- [ ] **(quiet)** Crossfeed uses mid/side processing and the left EQ for both sides, unless Mid/Side is on.
- [ ] **(quiet)** Channels are written separately if the band lists differ in any field, including a name.
- [ ] Exports leave out convolution, polarity, mono, mute, bypass, volume and slot matching. The preamp is 0 with Auto on, unless "Include automatic headroom" is on.
- [ ] Writes happen 100 ms after the last change. Inspect, tests, EQ by ear and connection changes write at once.
- [ ] The result of every write updates the status chip and status bar.

## 4. Header

- [ ] The header and empty space drag the window. Buttons and fields don't.
- [ ] Minimise, maximise/restore (icon and tooltip change) and close work. They're hidden in a plain browser.

### Status chip
- [ ] Texts and lamps: "APO not found · set up" (fault), "No permission · fix" (fault), "Not connected · connect" (warning), "Write failed · details" (fault), "Live", "Live · bypassed", "Live · muted", "Live · inspecting" (live).
- [ ] Clicking opens the dialog for that state: write error; not found, with "Choose folder…"; no permission; connect; or the connection test.
- [ ] The connection test drops the level for 3 seconds, then restores it.
- [ ] Connecting explains the `Include:` line, the backup, and that other includes stack.

### Presets
- [ ] The list shows "name — headphone" (28 characters) for presets that know their headphone. The first entry is "Unsaved EQ".
- [ ] A red square marks unsaved changes. Save is disabled when a chosen preset has none, and its tooltip says why. With no preset, Save asks for a name.
- [ ] "Save as…" stores the EQ, tone and preamp, but not volume, with the visible headphones and where to download them again.
- [ ] **(quiet)** Saving under an existing name replaces it without asking.
- [ ] Choosing "Unsaved EQ" clears the EQ, can be undone, and says so.
- [ ] A preset made for another headphone asks: Cancel, Apply anyway, or "Load … and apply" when it can be downloaded.
- [ ] **(quiet)** A preset from before headphones were remembered asks once: Cancel, Apply once, Works with any headphone, It's for …. The answer is saved in the preset (`generic` or `for`).
- [ ] **(quiet)** If no headphone is visible and the preset knows its own, it's loaded without asking. If that fails, the EQ is applied anyway and a toast says so.
- [ ] If the preset's headphone is already loaded, only that one stays shown; the others are hidden, with a toast. "Apply anyway" leaves the graph and the target alone.
- [ ] A preset brings its headphone's site back: the targets under the graph, and the preset's own target. A target of the previous site that the new one doesn't have is removed.
- [ ] Cancelling puts the previous preset back in the list.
- [ ] A warning mark appears while the chosen preset doesn't match the loaded headphone, with both names in its tooltip.
- [ ] **(quiet)** Applying a preset with different L and R uses the left one for both, and says so.

### Preamp
- [ ] Moving the slider or typing turns Auto off. Typed values are limited to −60…+20 dB, the slider covers −30…+12.
- [ ] Turning Auto off keeps its last value as the manual one.
- [ ] While the field has focus, updates don't overwrite what's being typed.

### Other
- [ ] "Inspecting band n" badge while inspecting. Clicking it stops.
- [ ] The red key names the next step: "Pick a headphone" (opens squig.link), "Pick a target" (opens Curves), then "Auto-EQ to …" (28 characters).
- [ ] The theme button switches between light and dark (and leaves System mode). Its icon shows the current theme.
- [ ] Settings opens the settings window.

## 5. Tools row

- [ ] Summary: headphone name (or "n headphones"), visible channels, "→ target", or "No headphone loaded".
- [ ] Import menu: Measurement…, Target…, EQ filters….
- [ ] squig.link opens the browser.
- [ ] Normalise by dB (10–120 phon, steps of 1) or Hz (50–15000; steps of 10 below 200, 50 below 1000, then 100): buttons, arrows, wheel, arrow keys, typing. Changing a value also selects that mode.
- [ ] Zoom: All, Bass (20–400), Mids (200–6000), Treble (2000–20000).
- [ ] View menu: smoothing (raw, 1/24, 1/12, 1/6, 1/3), vertical scale (cycles 20, 30, 40, 50 dB), compensate, labels, preference bounds, recolour, copy image.
- [ ] Compensate is disabled without a target.
- [ ] Preference bounds reads "Load" until bounds for the visible database are loaded, then On/Off.
- [ ] Copy graph image puts a PNG with the background colour on the clipboard.
- [ ] One menu open at a time. A click elsewhere or Escape closes it; clicks inside don't.

## 6. Setup strip

- [ ] Four steps: Connect Equalizer APO, Pick your headphone, Pick a target, Run Auto-EQ. Done steps get a tick, the next one a Go button.
- [ ] Shown until the first three are done, or hidden for good with ×.
- [ ] Go does the step: the status chip, squig.link, the Curves tab, Auto-EQ.

## 7. Graph

### Drawing
- [ ] Redraws on resize and at the screen's pixel ratio.
- [ ] Grid spacing by range: 1 dB up to ±6, 2 up to ±12, 5 up to ±25, else 10. A small tick every dB, longer every 5.
- [ ] The y axis is centred on the normalise level (60 in Hz mode), or on 0 when compensated. A plus sign only appears when the centre is 0.
- [ ] Frequency labels drop out when they would touch. Minor ones appear only when zoomed in (less than a 40-fold range).
- [ ] Order: bounds, ignored Auto-EQ range (Curves tab only), resonance marks, tone marker, target, impulse response, measurements, selected band, result, EQ.
- [ ] Line forms: target dotted 1.4, measurements 1.5, result 2.6 (a second headphone's dashed), EQ 2.2 or 1.2 under a result, selected band 1.0 with a 10% fill, impulse response dashed 1.2. Curve thickness scales all of them.
- [ ] Two or more visible headphones: one line each, averaging left and right as amplitudes. One headphone: its channels separately.
- [ ] **(quiet)** Left and right of the same headphone share one normalisation offset, from their average.
- [ ] The result uses each curve's own channel when L and R are edited separately.
- [ ] Results and the EQ line are hidden while bypassed, and when the EQ is flat (within 0.005 dB).
- [ ] **(quiet)** "Show EQ" is remembered separately for with and without a result on screen (`showEQover`, `showEQ`).
- [ ] Bounds show only if they belong to the visible curves' database (or, with no such curves, the current site).
- [ ] Handles: solid outline on, dashed off, red selected with its number, square frame when locked.
- [ ] Band ruler: solid on, dashed off, doubled red selected, numbers on two lanes when bands are under 24 px apart.
- [ ] Marks at the top right: "EDITING B", "LISTENING TO B · EQ OFF", "EDITING LOCKED".

### Legend
- [ ] A vertical list at the bottom left of the plot, growing upwards, on a backing. Long names are cut to 45% of the plot width.
- [ ] Clicking a name hides or shows the curve, × removes it (with a toast). Hovering underlines it and changes the tooltip.
- [ ] Removing the target also turns Compensate off.
- [ ] Hidden curves are dimmed. A curve offset is shown as "(+2 dB)".
- [ ] "Curves from different rigs are shown together" appears when visible curves come from different databases.
- [ ] The EQ entry counts active filters, per channel when they're edited separately.

### Mouse
- [ ] Drag a band for frequency and gain, a ruler tick for frequency only. Shift moves at a fifth of the speed.
- [ ] Dragging one of several selected bands moves them all. Locked ones stay.
- [ ] Ctrl, Shift or Win click adds or removes a band from the selection.
- [ ] Drag empty space to box-select (with a modifier, adds). A plain click clears the selection.
- [ ] Double-click empty space to add a peak there.
- [ ] Right-click a band to delete it, or the whole selection if it's part of it.
- [ ] Wheel over a band (or with one selected) changes Q by 1.1×, 1.02× with Shift, for all selected bands.
- [ ] Ctrl+wheel changes the vertical range (±10, 15, 20, 25).
- [ ] The pointer's frequency and level are shown at the top right, inside the plot only.
- [ ] Cursors: pointer on names, left-right on ruler ticks, grab on bands, copy while placing a mark.
- [ ] **(quiet)** While placing a resonance mark, the next click sets it and does nothing else.
- [ ] Hit distance is 14 px for bands and 9 px for ruler ticks. The ruler wins.

### Keyboard, with the graph focused
- [ ] Left and right: 1/24 octave (Shift 1/96). Up and down: 0.5 dB (Shift 0.1). [ and ]: Q by 1.1× (Shift 1.02×).
- [ ] Comma and full stop select the previous or next band, wrapping round.
- [ ] **(quiet)** Presses less than 600 ms apart make one undo step.

### Dropping files
- [ ] Files dropped anywhere on the window are read, with a dashed outline on the graph while dragging.
- [ ] Filter text becomes the EQ. Other data asks "Measurement or target?", with the likelier one highlighted from the file name.
- [ ] Files over 20 MB, or with nothing usable in them, are refused with a toast.

## 8. Target strip

- [ ] Shows the current site's targets under the graph, grouped by type. Hidden when there are none.
- [ ] Clicking loads a target. Clicking the active one removes it.

## 9. Side panel and tabs

- [ ] Drag the edge to resize (320–620 px). Double-click resets to 404. Arrow keys move it by 16 px.
- [ ] The tab on the edge hides the panel, and one at the window edge brings it back.
- [ ] Tabs: Bands, Tone, Curves, Tests, Chain. The open one is remembered.
- [ ] The rail's waveform rises over each tab: 20 px open (red), 15 hovered, 10 others, eased. Jumps without animation when reduced motion is on.
- [ ] Bars keep a fixed texture and redraw to fit any width.
- [ ] Switching tab scrolls to the top. Redrawing the same tab keeps the scroll position.
- [ ] **(quiet)** A tab isn't rebuilt while one of its sliders is being dragged.

## 10. Bands tab

### List
- [ ] Heading: "n bands, n on", plus "n selected" when more than one.
- [ ] Row: on/off, number, type icon, name, Off stamp, frequency, gain ("—" and disabled without gain), Q, delete.
- [ ] Automatic names come from frequency and gain ("Bass lift", "Presence cut", "Mids (flat)", "Notch · treble").
- [ ] Double-click a name to rename it (40 characters), or go back to the automatic name.
- [ ] Click selects; Ctrl, Shift or Win click adds. Focusing a row selects it. Up and down move between rows.
- [ ] Fields select their text on focus and accept "1.5k", "200 Hz", "-3 dB". Enter commits. Keys don't reach the app's shortcuts.
- [ ] Empty: "No bands yet. Double-click the graph to add one, or run Auto-EQ."
- [ ] Buttons: import filters, export, add band, sort by frequency.
- [ ] **(quiet)** Add band places it at the largest gap to the target below 12 kHz if a curve is visible, else at 1 kHz.

### Editor, one band
- [ ] Hint text when nothing is selected.
- [ ] Number, name (double-click renames), and "Use sliders" / "Use dials" (remembered).
- [ ] Type switch for the three common types, "More types" for the other five.
- [ ] Dials: drag round, wheel, arrow keys (Shift for fine), double-click or right-click to reset (1 kHz, 0 dB, Q 1), typing underneath.
- [ ] Dial scales: 20 Hz–20 kHz and Q 0.1–20 logarithmic, ±20 dB linear. Typing can go beyond them.
- [ ] **(quiet)** A locked band's dials don't move, and the gain dial is disabled for types without gain.
- [ ] Keys: Band on/off, Inspect, Lock, move to the other channel, delete.
- [ ] Moving in Linked mode is refused with an explanation.
- [ ] Inspect plays only that band's region (Q at least 0.5) and stops with the same key or the badge.

### Editor, several bands
- [ ] Gain ±10%, invert, ±0.5 dB, frequency ±1/12 octave, on/off, move, delete. Locked bands are skipped, except by move and delete.

## 11. Tone tab

- [ ] Tilt: Smooth shelves (±6 dB; full spectrum, bass/treble, midrange only) or Exact slope (±3 dB per octave). Switching resets the amount.
- [ ] The tilt slider responds to the wheel in 0.1 steps (Shift 0.01).
- [ ] Contrast −100…+100%.
- [ ] "Bake into bands" writes tilt and contrast into the bands. It refuses when there is nothing to bake, or for an exact tilt.
- [ ] Mono output and Invert polarity.
- [ ] Crossfeed: Chu Moy (700 Hz, 6 dB), Jan Meier (650 Hz, 9.5 dB) or custom (100–3000 Hz, 1–20 dB). Editing a value selects Custom.

## 12. Curves tab

- [ ] A note explains averaging when several headphones are visible.
- [ ] Each curve: colour, name, channel (L+R, L, R), offset (±60 dB), show/hide, with EQ, remove, and its source, plus "smoothed" when the data looks smoothed already.
- [ ] "unknown source" is shown only when sources are mixed.
- [ ] Rows for "Result with EQ" (show/hide) and "EQ curve" (show/hide, remove all filters on every channel).
- [ ] Target: Compensate, offset, show/hide, remove, "Import target…".
- [ ] Target adjustments, as on squig.link: tilt (±3 dB per octave) and a gain per filter (bass, treble, ear gain, and any others the site defines), each with a slider and a field. They affect the target, Compensate and what Auto-EQ aims for, not the sound.
- [ ] A target the site lets visitors adjust arrives with the site's defaults. Any other target, and any imported file, starts at zero. Settings are read from `config.js` without running it (`tiltableTargets`, `default_*`, `harmanFilters`, or modernGraphTool's `TARGET_CUSTOMIZER`).
- [ ] "Adjust" lists Site default, No adjustments and the site's presets, and says Custom otherwise. Reset goes back to the site's defaults. Double-clicking a slider resets that one.
- [ ] The level is normalised after the adjustments. The legend names them.
- [ ] They are saved with the session and with presets. A preset brings back its target with them (see Presets), and changing them marks the preset as changed. Undo doesn't cover them.
- [ ] Imported files ending in " L" or " R" get that channel. " Target" is dropped from target names.
- [ ] A measurement needs 20 points, a target 10.

### Recolouring
- [ ] Four schemes with hints, "(current)" on the one in use, and Custom colours….
- [ ] A scheme gives each headphone the next colour, or each channel when there's one headphone. It replaces custom colours.
- [ ] New curves take the next colour of the current scheme.
- [ ] Every scheme colour has a partner for the light theme. Other greys are inverted.
- [ ] Custom colours warn when a choice is close to grey, close to the accent colour, or too dark or light for the theme.

## 13. Auto-EQ

- [ ] The card shows three steps: headphone, target (up to five of the site's targets, skipping Δ ones), strength.
- [ ] Options: number of bands (1–30), range, low shelf, keep existing filters, left and right separately. Also Export EQ… and Clear EQ.
- [ ] Refuses, with a reason: editing locked, no curve, several headphones visible, curves from different databases.
- [ ] **(quiet)** If an "L+R" curve is visible, only those are used; else left and right are averaged.
- [ ] Left and right separately needs both channels and isn't used in Mid/Side. It switches Linked to L.
- [ ] Results are sorted by frequency. A toast gives the average gap before and after, and says when the gain is small.
- [ ] **(quiet)** Moving the strength slider after a fit re-fits from the EQ as it was before that fit, 60 ms after the last movement, without adding undo steps.
- [ ] **(quiet)** If the EQ was edited by hand since, it doesn't, and says so.

## 13a. Another headphone as the target
- [ ] Picked with "Another headphone…" (under the graph, in the Target section and in Auto-EQ step 2), with "Use as target" in the browser, or with the crosshair on a curve. The first opens the browser on the shown headphone's own database.
- [ ] The target is the average of its sides, and its own curves are hidden. Auto-EQ, Compensate, offset and adjustments work as with any target.
- [ ] A headphone from another database than the shown one asks first.
- [ ] It is saved with the session, and with presets, which download it again.

## 14. squig.link browser

### Finding a site
- [ ] Accepts a site name ("kr0mka"), a name with a database ("aden headphones"), or an address. Suggestions come from `squigsites.json`.
- [ ] A name with no database prefers "IEMs", then the first. An unknown name is tried as `<name>.squig.link`.
- [ ] Opens the last database used, or kr0mka the first time.
- [ ] The configuration is looked for in `config.js`, then in scripts the page links to, then `assets/js/config.js`.
- [ ] Both the older tool (`DIR`, `PHONE_BOOK`) and the modern one (`const CONFIG = …`) work.
- [ ] **(quiet)** Names in configurations are unescaped (`\u2206`).
- [ ] A site's front page without a phone book offers its databases instead of failing.
- [ ] Other databases on the site are found from links, common folder names and the configuration (24 candidates at most), checked by loading their phone book, and remembered for the session.
- [ ] **(quiet)** Each load has a number. A newer load makes an older one stop, so a slow answer never mixes into the new site.
- [ ] **(quiet)** The previous list, targets and highlighted database are cleared as soon as a load starts.
- [ ] Being offline has its own message.

### Loading
- [ ] Search matches every word in the name, variant or file name, and shows 300 at most, with a note.
- [ ] Phone books: `name` as text or list, several `file`s, `suffix`, and entries without a brand. Duplicate files are skipped.
- [ ] File names are tried as "x L.txt", "x_L.txt", "xL.txt", then the model's name, then a single file without a channel.
- [ ] `default_channels` and `num_samples` are respected. Several samples are averaged, and the status says how many.
- [ ] Curves from another database ask first: Cancel, Keep both anyway, Replace the current curves.
- [ ] Targets are looked for in the target folder and the data folder, with and without " Target".
- [ ] Preference bounds load from the site. Refused, with a reason, if the site has none or the curves are from another database.

## 15. Tests tab

- [ ] Test tone: sine, pink noise, 1 octave, 1/3 octave; stereo, left or right; 20 Hz–20 kHz; −70 to −6 dB.
- [ ] Changing frequency or level while playing glides without clicks. Changing type or output restarts.
- [ ] Frequency is disabled for full-band noise. A red line on the graph follows the tone.
- [ ] Fix a resonance: mark start and end from the tone, the graph or by typing, see the filter that will be added, cut or boost by 0.5–20 dB, add, reset marks.
- [ ] **(quiet)** The filter is centred on the geometric mean of the marks, with Q from their distance (0.3–30).

### EQ by ear
- [ ] Refused when editing is locked. Stops the test tone.
- [ ] **(quiet)** Starts paused; the EQ is off while it's open and comes back however it's closed.
- [ ] Ten steps alternating a 1 kHz reference with a test band. Slider ±24 dB in 0.5 steps, Back, Skip, "Equally loud, next".
- [ ] Keys: arrows (Shift for 2 dB), Enter for next, Space to play or pause.
- [ ] **(quiet)** Clicking outside doesn't close it. Closing part-way asks "Stop EQ by ear?".
- [ ] Results need two matched bands. They show each correction and the number of filters, with strength (20–100%) and "Keep my existing filters". Apply can be undone.
- [ ] Corrections are limited to ±10 dB, smoothed by 1/3 octave, and fitted with 6 bands and a shelf from 40 Hz to 12 kHz.

### Blind test
- [ ] Refused unless Equalizer APO is connected and there is some EQ.
- [ ] A is EQ off, B is EQ on, X is random. Keys A, B and X. Ten trials.
- [ ] Both sides are matched with the Compare weighting and spectrum, ignoring bypass, mute and slot B.
- [ ] Says when EQ off couldn't be raised enough to match without clipping.
- [ ] The result gives the chance of guessing that well, with a 5% threshold, and "Run again".
- [ ] Closing it returns to the normal EQ.

## 16. Chain tab and export

- [ ] Load, replace and remove a WAV impulse response, with its description. On/off and swap left/right.
- [ ] The response is drawn as a dashed line.
- [ ] Export: parametric text or a `GraphicEQ:` line (left channel), copied or saved. Default names `sculpt-eq-preset.txt` and `sculpt-eq-graphic.txt`.
- [ ] Importing filters turns Mid/Side off and uses Linked. A right-only file is used for both; different sides use the left, and a toast says so.
- [ ] **(quiet)** An imported preamp is only used when Auto is off.

## 17. Control strip and status bar

- [ ] Edit: L, Linked, R (or Mid, Side), Mid/Side, undo, redo, delete all, lock editing.
- [ ] Locking blocks edits on the graph and in the editor and list, adding, sorting and deleting bands, Auto-EQ, Clear EQ and EQ by ear, and dims those controls. Undo, presets, filter imports, A/B and the Tone tab still work.
- [ ] Compare: A and B keep separate EQs for the session. Switching saves the one you leave.
- [ ] "B: EQ off" makes B a flat reference without losing B's own EQ, even when changed while listening to B.
- [ ] "Copy to B" / "Copy to A" follows the current slot.
- [ ] Match level raises or lowers B to A's loudness and shows the gain ("—" on A). Weighting K, A or none; spectrum IEC 60268-1 or pink; extra offset.
- [ ] Volume −30…0 dB. Double-click or right-click resets.
- [ ] Right-clicking any slider puts it back to its default (the preamp goes back to Auto). A slider shows a row of dots and a marker; its red peak rises only on hover, drag or keyboard focus.
- [ ] Mute and Bypass print their state ("Muted", "Bypassed") and stay in step with the tray menu, both ways.
- [ ] **(quiet)** The tray is only told when bypass or mute changes.
- [ ] Status bar left: "Writing to …", "Could not write the EQ: …" or "Config folder: …". Right: preamp, peak boost, and "may clip" when Auto is off and the sum is above 0.

## 18. Settings

- [ ] Theme: Dark, Light, System (follows Windows as it changes).
- [ ] Accent: Signal red, Amber, Green, Blue, Bone, or the Windows accent colour, which updates live and is adjusted to stay readable.
- [ ] Interface size 85–150%, curve thickness 0.5–3×, curve labels.
- [ ] Separate left and right, headroom in exports, closing to the tray.
- [ ] Equalizer APO: folder and file, Change folder…, Disconnect (asks first), Reconnect.
- [ ] Shortcuts list, version, Check for updates (always answers).
- [ ] "Reset all settings and saved data…" asks first, then clears and reloads. See section 20.

## 19. Dialogs, toasts, shortcuts, window and updates

### Dialogs
- [ ] **(quiet)** Anchored near the top and growing downward, so they don't jump when their content changes. The body scrolls, title and buttons stay.
- [ ] Focus starts on the text field (selected) or the main button, Tab stays inside, and focus returns afterwards.
- [ ] Escape and clicking outside cancel. Sticky dialogs ignore outside clicks. Enter confirms a text field.
- [ ] Dialogs can stack. Only the top one reacts to Escape.
- [ ] Toasts last 2.6 seconds, and a new one replaces the old.
- [ ] Names from files and websites are always shown as text, never as HTML.

### Shortcuts
- [ ] Ctrl+Z, Ctrl+Y, Ctrl+A (all bands), Delete (selected bands), Escape (clears the selection and cancels placing a mark).
- [ ] **(quiet)** Ignored while typing in a field or list, and while a dialog is open.

### Window and updates
- [ ] The first close explains the tray: OK or "Quit instead", which also changes the setting. Escape keeps the window open. Changing the setting by hand counts as having seen it.
- [ ] Checks for updates 4 seconds after starting and every 6 hours, silently.
- [ ] The chip offers the version, then shows progress in % (or MB if the size is unknown), then "Installing… Sculpt EQ will reopen".
- [ ] A failed update says so and offers it again.
- [ ] Narrow and short windows hide the same things as now (`styles.css` media queries), including the preamp slider while an update is offered.

## 20. Odd behaviour to decide on, not to change silently

Found while reading the code. Parity means keeping these unless the user decides otherwise.

1. **Undo doesn't restore Auto preamp.** Moving the preamp slider turns Auto off; Ctrl+Z restores the manual value but leaves Auto off.
2. **Locking a band can't be undone by itself**, but undoing an earlier change also undoes the lock.
3. **Every wheel tick over a band is its own undo step**, unlike the arrow keys.
4. **"B: EQ off" can write a positive preamp** (golden case `slot-b-eq-off`: +0.4 dB), which could clip. The blind test limits this, Compare doesn't.
5. **Locked bands can still be deleted**, switched off, renamed or changed from the list, and moved with "Move to".
6. **"Reset all settings and saved data" didn't fully reset (fixed 2026-12-25).** The reloaded page got the data captured when the window was created and saved it again, and `presets.json.bak` was used when `presets.json` was missing. Now `store_clear` also deletes the `.bak` (the dated copies in `backups/` stay). The page saves nothing between the reset and the reload, and `sessionStorage['sculpt.reset']` makes it ignore the start-up copy until the app restarts. The Rust interface must do the same. Checked with a unit test and in a headless browser with a stand-in backend, not in the app itself.
7. **A saved preset showed unsaved changes after a restart (fixed 2026-12-25).** `presetHash` was compared as text, but the backend stores objects with sorted keys, so the text differed although the EQ didn't. Now `sameJson` in `app.js` compares the parsed values, ignoring key order and a last-digit difference in numbers (relative 1e-12), like `same_value` in the Rust interface. The stored text is unchanged. `sameBands` had the same weakness (a band added again after a restart made equal sides count as different, so the filters were written once per channel) and uses the same comparison. Checked by running the JavaScript in node on re-sorted data, not in the app itself.
8. **"Copy to A" while B plays leaves B at the old level.** The JavaScript neither shows nor writes the new loudness-match gain until the next change. The Rust interface does both at once, so here it deliberately differs.
