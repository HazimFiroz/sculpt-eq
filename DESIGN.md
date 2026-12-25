---
name: Sculpt EQ
description: A parametric EQ for Equalizer APO, built as a calibrated instrument rather than a plugin skin.
colors:
  charcoal: "#121212"
  charcoal-raised: "#181817"
  bone: "#e8e4da"
  bone-soft: "#c9c5bb"
  ash: "#9d998f"
  smoke: "#5c5a55"
  hairline: "#242423"
  hairline-strong: "#3a3936"
  grid-minor: "#1c1c1b"
  grid-major: "#302f2c"
  signal-red: "#ff3d2e"
  signal-red-text: "#ff5d4f"
  signal-wash: "#1f1a19"
  steel: "#7fa6c2"
  paper: "#efece4"
  paper-raised: "#e7e3d9"
  paper-ink: "#1a1918"
  paper-ink-soft: "#34322e"
  paper-ash: "#5c5953"
  paper-smoke: "#9a958a"
  paper-hairline: "#dad5c9"
  paper-hairline-strong: "#bcb6a8"
  paper-grid-minor: "#e3dfd4"
  paper-grid-major: "#c7c1b3"
  paper-red: "#e0301e"
  paper-red-text: "#b5251a"
  paper-wash: "#f4e4df"
  paper-steel: "#3d6f93"
typography:
  body:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 500
    lineHeight: 1.35
    fontFeature: "\"tnum\" 1"
  title:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: 1.3
  band-name:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 600
  label:
    fontFamily: "Archivo Narrow, Archivo, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0.14em"
  wordmark:
    fontFamily: "Archivo Narrow, Archivo, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0.3em"
  numeric:
    fontFamily: "Martian Mono, ui-monospace, monospace"
    fontSize: "12px"
    fontWeight: 400
  numeric-readout:
    fontFamily: "Martian Mono, ui-monospace, monospace"
    fontSize: "19px"
    fontWeight: 400
    letterSpacing: "-0.02em"
  status-dot:
    fontFamily: "Doto, Martian Mono, monospace"
    fontSize: "13px"
    fontWeight: 800
    lineHeight: 1
    letterSpacing: "0.06em"
rounded:
  none: "0px"
spacing:
  xs: "4px"
  sm: "6px"
  md: "10px"
  lg: "16px"
  gutter: "22px"
components:
  button:
    backgroundColor: "transparent"
    textColor: "{colors.bone}"
    rounded: "{rounded.none}"
    padding: "0 10px"
    height: "28px"
  button-plain:
    backgroundColor: "transparent"
    textColor: "{colors.ash}"
    rounded: "{rounded.none}"
    padding: "0 10px"
    height: "28px"
  red-key:
    backgroundColor: "{colors.signal-red}"
    textColor: "{colors.charcoal}"
    rounded: "{rounded.none}"
    padding: "0 16px"
    height: "32px"
  key:
    backgroundColor: "transparent"
    textColor: "{colors.bone-soft}"
    rounded: "{rounded.none}"
    padding: "0 22px 0 10px"
    height: "28px"
  key-on:
    backgroundColor: "{colors.bone}"
    textColor: "{colors.charcoal}"
  seg-option:
    backgroundColor: "transparent"
    textColor: "{colors.ash}"
    padding: "0 10px"
    height: "26px"
  seg-option-on:
    backgroundColor: "{colors.bone}"
    textColor: "{colors.charcoal}"
  field:
    backgroundColor: "{colors.charcoal}"
    textColor: "{colors.bone}"
    typography: "{typography.numeric}"
    rounded: "{rounded.none}"
    padding: "0 8px"
    height: "28px"
  band-row:
    backgroundColor: "transparent"
    textColor: "{colors.ash}"
    typography: "{typography.numeric}"
    height: "34px"
  band-row-selected:
    backgroundColor: "{colors.signal-wash}"
    textColor: "{colors.bone}"
  modal:
    backgroundColor: "{colors.charcoal}"
    textColor: "{colors.bone}"
    rounded: "{rounded.none}"
    padding: "22px 24px"
    width: "min(540px, 90vw)"
---

# Design System: Sculpt EQ

## Overview

**Creative North Star: "The Calibrated Instrument"**

Sculpt EQ looks like a piece of measuring gear, not a plugin skin. The frequency axis is a ruler. Every band is a numbered tick, and the form of its line tells you its state. The controls are flat, printed objects you can feel: rotary dials with a calibration ring printed around them, sliders whose row of dots swells into a waveform under the cursor, key switches that print their own state. A flat charcoal ground is divided only by hairlines. Ink is bone. One signal red is kept for whatever can be pressed or is active, so the eye always lands on the part that matters right now.

The reference scene is an evening tuning session in a dim room with headphones on, so dark is the reference theme. Light is designed to the same standard: it swaps the charcoal for warm paper and the bone for charcoal ink, and keeps the same red. Density is high on purpose, because enthusiasts read graphs, while the next step ("Auto-EQ to <target>") stays obvious for beginners.

The world rejects the category default of glowing colourful nodes on rounded floating panels. That means no gradients, no glass, no rounded cards, no drop shadows on surfaces, and no emoji or typed glyphs standing in for icons.

**Key Characteristics:**
- Flat charcoal (or paper) ground, divided by 1px hairlines, never by boxes or elevation.
- One signal accent, used for the pressable and the active; the user may swap it in Settings, but there is only ever one.
- Three type voices with strict jobs: Archivo for names, tracked Archivo Narrow caps for small labels, Martian Mono for numbers. Doto is the display face.
- Square corners everywhere (0px).
- Band state shown by line form: solid when on, dashed when off, doubled red when selected.
- Authored SVG icons only, drawn at a 1.4 stroke with square caps and mitred joins.

## Colors

A near-monochrome instrument palette: bone ink on charcoal, plus one signal red. Measurement curves take their own data colours, kept apart from both.

### Primary
- **Signal Red** (#ff3d2e dark, #e0301e light): the one accent. It fills the Auto-EQ key and lit Mute, lights key-switch indicators, marks the selected band (handle fill, doubled ruler tick, row outline), draws the EQ curve, and colours dial indexes, slider thumbs, focus rings, the caret and text selection.
- **Signal Red Text** (#ff5d4f dark, #b5251a light): the accent when it has to be read as text or used as a thin line on the ground (selected band numbers, gain readout, warnings, the quiet red key). It is a separate token so it can pass AA in both themes.
- **Signal Wash** (#1f1a19 dark, #f4e4df light): the tint behind a selected band row, the next setup step, and the update chip's progress fill.

### Secondary
- **Steel** (#7fa6c2 dark, #3d6f93 light): the default left-channel measurement colour. It is a data colour, not an interface accent.

### Neutral
- **Charcoal** (#121212) / **Paper** (#efece4): the ground and graph background, and the fill of inputs and the modal.
- **Charcoal Raised** (#181817) / **Paper Raised** (#e7e3d9): hover rows, menus, dial faces, code chips. This is the only tonal step above the ground.
- **Bone** (#e8e4da) / **Paper Ink** (#1a1918): primary ink, the left-channel curve, the heavy result curve, and the fill of on-state keys and segments.
- **Bone Soft** (#c9c5bb) / **Paper Ink Soft** (#34322e): secondary ink for key labels, band names and body copy in dialogs.
- **Ash** (#9d998f) / **Paper Ash** (#5c5953): muted text, caps labels, axis labels, switched-off bands, the target curve. This is the lowest colour allowed for readable text (AA).
- **Smoke** (#5c5a55) / **Paper Smoke** (#9a958a): non-text marks only, such as minor ticks, grip dots and disabled values.
- **Hairline** (#242423) / **Paper Hairline** (#dad5c9): dividers between regions and rows.
- **Hairline Strong** (#3a3936) / **Paper Hairline Strong** (#bcb6a8): control borders, the tab rail, the ruler baseline, unlit key indicators.
- **Grid Minor / Major** (#1c1c1b / #302f2c dark, #e3dfd4 / #c7c1b3 light): graph grid. Major is used for decades and the 0 dB line.

### Measurement curves
Measurement colours come from four schemes (`crates/ui/src/model/colours.rs`), each six colours with a tuned light-theme partner: **Steel and amber** (default: steel #7fa6c2 left, amber #e0a656 right), **Teal and violet**, **Green and blue**, and **Colour-blind safe** (Okabe-Ito, minus its vermilion). Schemes follow four rules: no neutrals (bone, white and grey belong to the result line and the target), no reds (red is the EQ), left and right on opposite hues at similar brightness, and a darker partner for paper. Each headphone, or each channel of a single headphone, takes the next colour. Custom colours are allowed per curve; the picker warns when a choice is near grey, near the accent's hue, or too dark or light for the theme.

### Accent options
The Settings accent picker replaces the four accent tokens (`--red`, `--redtx`, `--onred`, `--sel`) as one set: Signal red (default), Amber, Green, Blue, Bone (no colour), or the Windows accent colour, which is pushed lighter on charcoal or darker on paper so it stays readable. Each option still gives exactly one accent.

### Named Rules
**The One Signal Rule.** One accent colour exists at a time, and it means "pressable or active". If something red is neither, it is wrong.

**The Readable Curves Rule.** Measurement curves must stay distinguishable at a glance: L and R take two scheme colours at 1.5px, the target is dotted ash at 1.4px (2 on, 4 off), the result is heavy bone at 2.6px, and the EQ is red (2.2px alone, 1.2px under a result line). The curve-thickness setting (0.5 to 3×) scales every one of these. The legend is a vertical list in the bottom-left corner of the plot, straight on the graph: a 2.5px outline in the graph's own colour keeps curves off the letters, never a box. A new curve type gets a new line form before it gets a new colour.

**The Ash Floor Rule.** Text is never set lighter than Ash (Paper Ash on light). Smoke is for marks, not words.

## Typography

**UI Sans:** Archivo (bundled, weights 400–700), falling back to system-ui. Sentence-case names, buttons and copy.
**Label Caps:** Archivo Narrow (bundled, 500–700). Only for small tracked uppercase labels: field labels, stamps.
**Numeric Mono:** Martian Mono (bundled, 300–500). Numbers and data only: values, units, band identifiers, axis labels.
**Status Display:** Doto (bundled, 700–900), a dot-matrix face. Used for the wordmark, section heads, dial readouts, band and step numbers, and what the app is doing right now: the Equalizer APO status (`#apoText`), the state marks on the graph ("EDITING B"), the "Inspecting" badge, the pointer readout, the playing tone's frequency and the step in EQ by ear.

The body runs tabular figures (`font-variant-numeric: tabular-nums`) so columns of values line up even outside the mono face.

### Hierarchy
- **Title** (Archivo 600, 16px, 1.3): dialog headings.
- **Band Name** (Archivo 600, 15px): the open band's name in the editor.
- **Body** (Archivo 500, 13px, 1.35): the whole interface default, plus the canvas legend. Notes and hints drop to 12.5px at 1.5 line height in Ash; dialog prose is held to 68ch.
- **Label** (Archivo Narrow 600, 11px, 0.14em tracking, uppercase, Ash): dial and slider labels, strip labels, summaries.
- **Wordmark** (Doto 900, 16px, 0.06em tracking, uppercase, Bone).
- **Numeric** (Martian Mono 400, 11.5–12.5px): fields, band row values, status values. Units use 11px Ash.
- **Numeric Readout** (Doto 900, 22px, −0.02em; 18px in windows under 800px tall): the value under each dial. The gain readout is red text.
- **Canvas numerals** (Martian Mono 400, 10px axis labels, 9.5px beside a selected handle); band numbers on the ruler are Doto 900, 13px.
- **Status Dot** (Doto 800, 13–14px, no tracking, tightened word spacing): live status. Section heads are Doto 900 at 14px, the wordmark 16px and dial readouts 22px (18px in short windows).

### Named Rules
**The Numbers-Only Mono Rule.** Martian Mono is for numbers and data, never for words, headings or buttons. If a string would read the same in a sentence, it is set in Archivo.

**The Dot Display Rule.** Doto is a display face: live status, the wordmark, section heads, the dials' readouts, band numbers on the ruler and step numbers, always 13px or larger. Never buttons, prose, field labels or small values. The graph's grid stays thin, solid and faint. The dial rings, the sliders and the waveform over the tabs are dots; a slider only shows its peak while it is in use, so a panel full of them stays quiet.

## Layout

A fixed desktop window (usable from 1050×700) arranged as stacked bands, each separated by a hairline:

1. **Header** (52px, window drag region): wordmark, live status, preset, preamp slider with its Auto key, the red Auto-EQ key, Settings, then Windows caption buttons (46px wide) flush right.
2. **Main area**: the graph on the left (flex) with a 46px tools row above it; on the right, a 7px resize grip and then the **side panel**.
3. **Control strip** (12px 16px padding): groups divided by hairline rules (14px left padding each), last group pushed right.
4. **Status bar** (24px, 11.5px Ash).

The **side panel** defaults to 404px wide and can be dragged between 320px and 620px (arrow keys step 16px, double-click resets). It collapses completely and a 22×44px tab on the right edge brings it back. Inside it: a 46px tick-rail tab row, the band editor, then the band list.

The canvas reserves fixed margins (54px left for dB labels, 20px right, 16px top, 84px bottom for the band ruler and frequency labels).

**Spacing rhythm:** 4 / 6 / 10 / 16 / 22px. The 22px side gutter is shared by the tools row, side panel, tab panes and target strip, so the left edges line up. Inside a control group the gap is 6px; between groups it is 10–12px.

**Breakpoints (by giving up decoration before function):**
- ≤1366px wide: the header preamp slider and tools-row caps labels hide, and completed setup steps lose their text.
- ≤1280px: level and preamp sliders get narrower.
- ≤1150px: the wordmark text, "Save as", the Settings label and the loaded-source name hide, and the Auto-EQ key is capped at 150px.
- ≤800px tall: dials shrink to 60–70px and editor padding tightens so the band list keeps room.

## Elevation & Depth

The interface is flat. Depth comes from hairlines and one tonal step (Charcoal to Charcoal Raised), never from shadows on surfaces. Panels, the graph, the editor, rows and fields sit on the ground.

**Shadow Vocabulary:**
- **Modal lift** (`box-shadow: 0 18px 50px rgba(0,0,0,.45)`): the dialog only, over a dimmed overlay (rgba(8,8,8,.62) dark, rgba(30,28,24,.38) light).

### Named Rules
**The Flat Ground Rule.** Only the modal casts a shadow. Everything else separates by hairline or by the single raised tone.

## Shapes

Every corner is square (0px radius): buttons, fields, selects, segments, menus, the modal, the setup strip, LEDs and indicators. Borders are 1px; Hairline divides regions, Hairline Strong outlines controls. Focus is a 2px solid accent outline offset by 2px.

The recurring forms are the instrument's own marks:
- **Ticks**: on the tab rail (1×8px Ash; the open tab gets a doubled red tick 4×13px), the dial calibration rings and the band ruler.
- **Square indicators**: 5px key lamps, 7px status LEDs, the 6px unsaved-changes dot.
- **Line form as state**: solid, dashed, doubled.

Circles appear only where the instrument needs them: band handles on the graph (4.5px radius, 5.5px when selected), the slider marker and the dial's knob.

The only gradients are functional prints: the dots of the waveform sliders. They are marks, not shading.

## Components

### Buttons
Square, outlined, unfilled; they read as printed outlines.
- **Default** (28px tall, 0 10px, 1px Hairline Strong border, Bone text, gap 6px for an icon): on hover the border goes to Ash; disabled is 40% opacity.
- **Plain**: transparent border, Ash text; on hover the text turns Bone.
- **Icon button** (30×30px, or 28×28px small): a 16px stroke icon on its own. It never fills to show a state (see the lamp icon key).
- **Primary** (`.pri`): a filled Bone block with Charcoal text, weight 600. Used for the confirming action in dialogs and steps.
- **Red key** (`.redkey`, 32px tall, 0 16px, signal fill, 600): the single most important action on screen, Auto-EQ to the loaded target. It brightens 8% on hover. The quiet variant is outlined with red text.

### Key switches (on/off)
Printed keys that state their own condition. `.key` is the only on/off control: a default button with its label inside and a 5×5px square lamp 8px from the right edge (Hairline Strong when off). When on, the key fills Bone, the label turns Charcoal and the lamp lights red. Used for Auto preamp, Compensate, Labels, Bounds, Mid/Side, Match loudness, Mute and Bypass, and the editor's band keys. An on/off control that is only an icon (show/hide, with EQ, editing lock) is a **lamp icon key** (`.ibtn.lamp`): no fill; a 4×4px lamp sits in its top-right corner, Hairline Strong and with an Ash icon when off, red with a Bone icon when on. The 32px **big** variant sits in the control strip. Mute fills red when on, with a Charcoal lamp.

### Segmented switches (pick one)
`.seg` picks one option out of several, never on/off. It is a 1px Hairline Strong frame with 26px cells divided by hairlines; options are Ash, and the chosen one is a filled Bone cell with Charcoal text. Used for Zoom range, channel, A/B slot, filter type, theme, tilt shape and marker mode.

### Fields and selects
28px, Charcoal fill, 1px Hairline Strong border, square. Numeric fields set values in Martian Mono 12.5px, right-aligned, with the unit in 11px Ash inside the frame. On focus the border turns Bone; the caret is red.

### Rotary dial (signature)
A 96px dial (70 or 60px in short windows). Outside: a 270° ring of 31 small dots, nearly invisible (Hairline Strong) except those lit in Bone Soft from zero to the value; the gain's zero is at the top, so a small cut lights only a few. Inside, with clear space between: a knob that is one flat disc of Hairline colour with no outline, and a square-cut 2.4px red index at its rim, like a tick on the ruler. Nothing else on the knob: no gradient, teeth, hub, highlight, rounded ends or long needle. Hovering, turning or tabbing to it lifts the disc one tone and swells the dots inward into a red peak at the value, up to three rows deep, with the tab rail's uneven columns. The range ends are printed underneath in 10.5px mono, then an unframed readout field and a caps label. Drag it, use the wheel or arrows (Shift for fine steps), and right-click or double-click to reset.

### Waveform slider
The tab rail's dots on the same 4px pitch. At rest: one row of Smoke dots with a 5px round marker at the value, Ash at the default and Bone once moved. Hovering, dragging or tabbing to it raises a Signal Red peak of stepped columns, up to five dots high, with the marker as its handle. Every dot is whole, either lit or not: no glow, no fading edges, nothing below the row. Columns are tall, middling or short by a fixed texture, so the peak changes shape as it passes over them. The peak rises a row at a time in 0.16s (instantly with reduced motion) and moves a column at a time. Right-click resets to the default. Drawn in CSS alone: `--at` follows the thumb through a scroll-driven animation, so every range input gets it. 40% opacity when disabled.

### Band list row
A 34px grid row divided by hairlines: power key, two-digit band number, filter-type icon, name (Archivo 13px Bone Soft), an Off stamp, then frequency, gain and Q as borderless mono inputs (a border appears on hover or focus), then delete. Hovering a row raises it to Charcoal Raised. The **selected** row takes the Signal Wash fill, a 1px accent outline, a red band number and Bone name. An **off** row strikes through its name and values, slashes its power icon, and shows a dashed caps "Off" stamp.

### Band handles and band ruler (signature)
On the graph, each band is a small circle carrying its two-digit number. An on band has a Charcoal fill and a 1.4px Bone outline. An off band keeps its place but its outline is dashed in Ash. The selected band is filled red and draws its own curve in red with a 10% red fill. A locked band adds a square frame. Under the plot, the band ruler repeats every band as a tick on the frequency axis: **solid Bone = on, dashed Ash = off, doubled red = selected**, with numbers staggered on two lanes when bands crowd together.

### Tabs (waveform rail)
The tab rail is a waveform drawn across the full panel width: columns of 2.4px dots on a 4px pitch, with a fixed organic texture and a faint reflected dot under the baseline. The columns swell into a peak over each tab. The open tab's peak is tallest and red, a hovered tab's peak rises in Bone, and the others are Ash. Peaks ease between states (instantly with reduced motion), and the rail redraws to fit any panel width. Labels sit below. The panel's collapse tab peeks out of its left edge, centred on the resize grip, and the reopen tab peeks from the window's right edge.

### Status marks
Square LEDs: a solid accent square means live, an outlined Bone square means a warning, a red-text square struck through with a diagonal line means a fault. They sit beside the APO status, which is set in Doto.

### Modal
A Charcoal panel with a 1px Hairline Strong border, square, padded 22px 24px and 540px wide (740px for the wide version), with buttons right-aligned 32px tall. It is the only surface with a shadow.

### Menus
Charcoal Raised panels with a 1px Hairline Strong border; rows are divided by hairlines (View menu) or highlight with the Hairline tone on hover (picker menu). Menus cast no shadow; the border alone separates them from the ground.

## Do's and Don'ts

### Do:
- **Do** keep a single accent and spend it only on what can be pressed or is active (Auto-EQ key, lit lamps, the selected band, the EQ curve, focus).
- **Do** use `.key` with its red lamp for anything that is on or off, and `.seg` only for choosing one of several.
- **Do** set every number in Martian Mono and every word in Archivo or Archivo Narrow caps.
- **Do** use two-digit band numbers (01, 02, ...) as the one identifier linking a list row, its graph handle and its ruler tick.
- **Do** show band state by line form: solid for on, dashed for off, doubled red for selected.
- **Do** keep measurement curves distinguishable: L and R in two opposite-hue scheme colours, target dotted, result heavy bone (2.6px), EQ red. Never give a measurement a neutral or red colour.
- **Do** draw icons as authored inline SVG symbols (`#i-*`) at a 1.4 stroke, square caps, mitred joins, 16px by default.
- **Do** separate regions with 1px hairlines and keep every corner square (0px).
- **Do** let the side panel resize between 320px and 620px (default 404px) and collapse fully.
- **Do** design light (paper #efece4, ink #1a1918, red #e0301e) to the same standard as dark.

### Don't:
- **Don't** add a second accent colour, or use red for decoration.
- **Don't** use gradients (the waveform slider's dots are the only exception), glass or backdrop blur, rounded cards, or shadows on any surface except the modal.
- **Don't** use emoji or typed glyphs as icons.
- **Don't** add decorative catalogue numbering, kickers or eyebrow labels; numbers on screen are identifiers or values.
- **Don't** set words in Martian Mono, or use Doto for buttons, prose or small values.
- **Don't** use a filled toggle or a `.seg` for an on/off setting.
- **Don't** set readable text lighter than Ash (#9d998f dark, #5c5953 light).
- **Don't** change the graph maths, the DSP, or the Auto-EQ algorithm while restyling; they are outside the design system.
