# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(A Windows desktop app: Tauri 2 with the interface in WebView2. The interface is Rust too, built with Leptos and compiled to WebAssembly together with the signal maths. Its styles are plain CSS in `ui/`.)

## Users

Headphone and IEM listeners on Windows who want their gear to sound right everywhere, not only in one player. Two groups, both first-class:

- **Enthusiasts** who already read frequency-response graphs, browse squig.link databases, know targets (Harman, diffuse field, IEF), and think in Q, shelves and dB. They want speed, precision and control.
- **Beginners** who just bought headphones or IEMs and want them to sound better without first learning EQ vocabulary. Auto-EQ and EQ by ear are their way in; the detailed controls must not stand in their way.

The job in both cases: pick a headphone and a target (or listen and judge), get a good EQ, hear it applied system-wide, and fine-tune or compare it.

## Product Purpose

Sculpt EQ is a front end for Equalizer APO. It never processes audio itself: it writes `sculpt-eq.txt` into Equalizer APO's config folder and includes it from `config.txt`, the way Peace does, so the EQ applies to everything Windows plays and keeps running after the app closes.

Success means a listener goes from "I have these headphones" to "they sound how I want, everywhere" in minutes, and trusts what they hear (loudness-matched comparisons, a blind test, curves that match squig.link).

## Positioning

- **All in one desktop app.** Measurements, targets, Auto-EQ, manual editing and the system-wide EQ live in one place, instead of a graph website, Peace, and copying filter text between them.
- **A GraphWorks-style graph that drives the whole system.** The draggable, squig.link-style graph experience (heavily inspired by GraphWorks EQ, graph.headphones.com/eq), applied to everything played on Windows rather than inside a web page.

## Operating Context

- Used next to music playing through the default Windows output; changes are heard within moments as Equalizer APO reloads the file.
- Requires Equalizer APO installed on the listener's playback device; exclusive-mode and ASIO audio bypass it.
- Measurement data comes from squig.link databases (the app browses any squig.link site, including multi-sample and preference-bound sites) or from exported `.txt`/`.csv` files. Some sites encrypt their data and can't be imported.
- Results travel to other tools: export as Equalizer APO / Peace / AutoEQ parametric text or as a `GraphicEQ:` line (Wavelet, JamesDSP).
- Distributed as a free installer on GitHub releases and shared on Reddit; it updates itself from GitHub.

## Capabilities and Constraints

- **Editing:** draggable graph (frequency, gain; wheel for Q), band list, dials or sliders, multi-select, undo/redo, lock. Peak, low/high shelf, LP, HP, BP, notch, all-pass. Linked, L/R and Mid/Side.
- **Curves:** squig.link browser, file import, drag and drop; squig.link-style normalisation (phon or Hz), smoothing, compensation, preference bounds, curve labels that hide/remove curves.
- **Auto-EQ:** fits peaks (plus an optional low shelf) to a target with strength, range and L/R options.
- **EQ by ear:** loudness matching of noise bands against a 1 kHz reference, for people who can't tell pitch from loudness in sweeps; converted to filters via ISO 226 equal-loudness contours.
- **Comparison:** A/B with loudness matching (K/A/none weighting, IEC 60268-1 programme spectrum or pink noise) and a loudness-matched blind ABX test.
- **Tone:** tilt (shelves or exact GraphicEQ slope), contrast, mono, polarity, crossfeed; tone generator with a resonance finder; convolution (WAV impulse responses).
- **App:** presets that remember their headphone, tray (closing the window keeps it running), light/dark/system theme and accent colour, signed in-app updates.
- **Constraints:** Windows 10/11 only; Equalizer APO is required; the UI must stay usable from a 1050 × 700 window; settings live in JSON files in `%APPDATA%\com.sculpt.eq`. Terminology follows squig.link and Equalizer APO (target, compensate, normalise, preamp, Q, shelf).

## Brand Commitments

- **Voice: casual and honest.** Plain words, no marketing hype. Open that it was made almost entirely with Claude and that it is heavily inspired by GraphWorks EQ. Interface copy is direct and explains consequences ("Your EQ stays on either way").
- Existing identity, not declared binding: the name "Sculpt EQ", the S-curve logo (`src-tauri/app-icon.png`), MIT licence, free with no account.

## Evidence on Hand

- README and GitHub releases (`README.md`, github.com/HazimFiroz/sculpt-eq/releases).
- Real user feedback from the Reddit launch thread (shared as screenshots, not stored in the repo): requests for target import and curve removal, a better loudness-matching weighting (IEC 60268-1), and a user who can't EQ by sweep. Users compared it favourably with Fletcher.
- No testimonials, ratings, download counts or benchmarks beyond the measured Auto-EQ speed-up should be claimed.

## Product Principles

1. **Trust what you hear.** Comparisons are loudness-matched, curves match squig.link, and nothing changes the sound without the listener knowing.
2. **Fast for experts, kind to beginners.** Dense controls are fine as long as there is always a guided way through (Auto-EQ, EQ by ear) that needs no EQ vocabulary.
3. **One place, system-wide.** Everything from measurement to applied EQ happens in the app; the result reaches every sound on Windows.
4. **Never lose the listener's work.** Presets, sessions and the live EQ are kept safe across restarts, updates and upgrades.
5. **Plain and honest.** Say what happens and what it can't do; no hype.
