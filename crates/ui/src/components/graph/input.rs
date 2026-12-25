//! The mouse and the keyboard on the graph.

use super::paint::{Layout, Shown, View};
use crate::audio::Tone;
use crate::model::eq::Band;
use crate::model::{js, state::State};
use crate::session::restart;
use crate::{overlay::Overlay, session::Session};
use leptos::leptos_dom::helpers::TimeoutHandle;
use leptos::{html, prelude::*};
use std::time::Duration;
use web_sys::{KeyboardEvent, MouseEvent, PointerEvent, WheelEvent};

/// Key presses closer together than this make one undo step.
const ONE_NUDGE: Duration = Duration::from_millis(600);
/// The vertical ranges the wheel goes through, in dB above and below the centre.
const RANGES: [f64; 4] = [10.0, 15.0, 20.0, 25.0];

/// The bands being dragged, as they were at the start.
#[derive(Clone)]
struct Drag {
    x0: f64,
    y0: f64,
    /// From the ruler, only the frequency changes.
    ruler: bool,
    from: Vec<(usize, Band)>,
}

/// The tone follows the pointer.
#[derive(Clone, Copy)]
struct Sweep {
    pointer: f64,
    /// Where the tone is. With Shift it moves slower than the pointer.
    x: f64,
    /// It was playing before, so it goes on afterwards.
    keep: bool,
}

#[derive(Clone, Copy)]
pub struct Input {
    session: Session,
    overlay: Overlay,
    tone: Tone,
    sweeping: StoredValue<Option<Sweep>>,
    canvas: NodeRef<html::Canvas>,
    view: RwSignal<View>,
    layout: StoredValue<Layout>,
    moving: StoredValue<Option<Drag>>,
    /// The selection box adds to the selection.
    adding: StoredValue<bool>,
    nudging: StoredValue<Option<TimeoutHandle>>,
    pub cursor: RwSignal<&'static str>,
    pub hint: RwSignal<Option<&'static str>>,
    /// The frequency and level under the pointer, shown while it is over the plot.
    pub reading: RwSignal<String>,
    pub over: RwSignal<bool>,
}

fn with_modifier(e: &MouseEvent) -> bool {
    e.ctrl_key() || e.shift_key() || e.meta_key()
}

impl Input {
    pub fn new(session: Session, overlay: Overlay, tone: Tone, canvas: NodeRef<html::Canvas>, view: RwSignal<View>, layout: StoredValue<Layout>) -> Self {
        Input {
            session, overlay, tone, sweeping: StoredValue::new(None), canvas, view, layout, moving: StoredValue::new(None), adding: StoredValue::new(false), nudging: StoredValue::new(None),
            cursor: RwSignal::new(""), hint: RwSignal::new(None), reading: RwSignal::new(String::new()), over: RwSignal::new(false),
        }
    }
    fn at(self, e: &MouseEvent) -> (f64, f64) {
        self.canvas.get_untracked().map_or((0.0, 0.0), |c| {
            let r = c.get_bounding_client_rect();
            (e.client_x() as f64 - r.left(), e.client_y() as f64 - r.top())
        })
    }
    fn state<T>(self, f: impl FnOnce(&State) -> T) -> T {
        self.session.state.with_untracked(f)
    }
    fn band_at(self, x: f64, y: f64) -> Option<usize> {
        self.layout.with_value(|l| self.state(|s| l.band_at(s.bands(), x, y)))
    }
    fn hz_at(self, x: f64) -> f64 {
        self.layout.with_value(|l| l.plot.hz_at(x)).clamp(20.0, 20000.0)
    }
    fn capture(self, e: &PointerEvent) {
        if let Some(c) = self.canvas.get_untracked() {
            let _ = c.set_pointer_capture(e.pointer_id());
        }
    }

    pub fn press(self, e: PointerEvent) {
        if e.button() != 0 {
            return;
        }
        let (x, y) = self.at(&e);
        let session = self.session;
        // placing a resonance mark takes the click and does nothing else
        if self.state(|s| s.live.placing.is_some()) {
            let f = js::round(self.layout.with_value(|l| l.plot.hz_at(x)).clamp(20.0, 20000.0));
            return session.state.update(|s| {
                if let Some(which) = s.live.placing.take() {
                    s.live.marks[which] = Some(f);
                }
            });
        }
        if (e.alt_key() || self.state(State::sweeps)) && self.layout.with_value(|l| l.plot.contains(x, y)) {
            let keep = self.tone.playing.get_untracked();
            self.sweeping.set_value(Some(Sweep { pointer: x, x, keep }));
            self.capture(&e);
            return self.tone.sweep_from(self.hz_at(x));
        }
        let tick = self.layout.with_value(|l| l.tick_at(x, y));
        let Some(band) = tick.or_else(|| self.band_at(x, y)) else {
            if let Some(n) = self.layout.with_value(|l| l.name_at(x, y).map(|i| l.names[i].clone())) {
                let gone = n.on_cross(x);
                session.change(|s| if gone { s.remove_curve(&n.curve) } else { s.toggle_curve(&n.curve) });
                if gone {
                    self.overlay.toast(format!("Removed {}", n.label));
                }
                self.view.update(|v| v.hover = None);
            } else if y < self.layout.with_value(|l| l.plot.bottom()) {
                self.adding.set_value(with_modifier(&e));
                self.view.update(|v| v.marquee = Some([x, y, x, y]));
                self.capture(&e);
            }
            return;
        };
        if with_modifier(&e) {
            return session.change(|s| s.toggle_selected(band));
        }
        // one of several selected bands drags them all; the grabbed one goes to the editor
        session.change(|s| {
            if s.is_selected(band) {
                s.toggle_selected(band);
                s.toggle_selected(band);
            } else {
                s.select(Some(band));
            }
        });
        if self.state(|s| !s.live.locked && !s.bands()[band].lock) {
            session.remember();
            let from = self.state(|s| s.live.selected.iter().map(|i| (*i, s.bands()[*i].clone())).collect());
            self.moving.set_value(Some(Drag { x0: x, y0: y, ruler: tick.is_some(), from }));
            self.capture(&e);
        }
    }

    pub fn drag(self, e: PointerEvent) {
        let (x, y) = self.at(&e);
        let plot = self.layout.with_value(|l| l.plot.clone());
        let over = plot.contains(x, y);
        self.over.set(over);
        if over {
            self.reading.set(format!("{} Hz · {} dB", js::round(plot.hz_at(x)), js::to_fixed(plot.db_at(y), 1)));
        }
        if let Some(was) = self.sweeping.get_value() {
            let now = Sweep { pointer: x, x: was.x + (x - was.pointer) * if e.shift_key() { 0.2 } else { 1.0 }, ..was };
            self.sweeping.set_value(Some(now));
            let f = self.hz_at(now.x);
            self.over.set(false); // the tone's own label shows where it is
            return self.tone.glide(|t| t.freq = f);
        }
        if self.view.with_untracked(|v| v.marquee.is_some()) {
            return self.view.update(|v| v.marquee = v.marquee.map(|[x0, y0, ..]| [x0, y0, x, y]));
        }
        let Some(d) = self.moving.get_value() else { return self.point_at(x, y) };
        let slow = if e.shift_key() { 0.2 } else { 1.0 };
        let (dx, dy) = ((x - d.x0) * slow, if d.ruler { 0.0 } else { (y - d.y0) * slow });
        let ratio = (dx / plot.width() * (plot.hz[1] / plot.hz[0]).log2()).exp2();
        let db = -dy / plot.height() * 2.0 * plot.range;
        self.session.change(|s| {
            for (i, was) in d.from.iter().filter(|(_, b)| !b.lock) {
                let Some(b) = s.bands_mut().get_mut(*i) else { continue };
                b.f = (was.f * ratio).clamp(20.0, 20000.0);
                if b.has_gain() {
                    b.g = (js::round((was.g + db) * 10.0) / 10.0).clamp(-30.0, 30.0);
                }
            }
        });
    }
    /// The pointer moves without a button: show what it could grab.
    fn point_at(self, x: f64, y: f64) {
        if self.state(State::sweeps) && self.layout.with_value(|l| l.plot.contains(x, y)) {
            self.cursor.set("ew-resize");
            return self.hint.set(Some("Drag to sweep the tone. Hold Shift for fine steps, press Esc to stop sweeping."));
        }
        let (name, tick, removable) = self.layout.with_value(|l| {
            let n = l.name_at(x, y);
            (n, l.tick_at(x, y).is_some(), n.is_some_and(|i| l.names[i].removable))
        });
        self.cursor.set(match () {
            _ if name.is_some() => "pointer",
            _ if tick => "ew-resize",
            _ if self.band_at(x, y).is_some() => "grab",
            _ => "",
        });
        if self.view.with_untracked(|v| v.hover != name) {
            self.view.update(|v| v.hover = name);
            self.hint.set(Some(match name {
                Some(_) if removable => "Click to hide or show this curve. Click × to remove it.",
                Some(_) => "Click to hide or show",
                None => "",
            }));
        }
    }

    pub fn release(self) {
        if let Some(s) = self.sweeping.get_value() {
            self.sweeping.set_value(None);
            if !s.keep {
                self.tone.stop();
            }
            return;
        }
        self.moving.set_value(None);
        let Some([x0, y0, x1, y1]) = self.view.with_untracked(|v| v.marquee) else { return };
        self.view.update(|v| v.marquee = None);
        let (adding, plot) = (self.adding.get_value(), self.layout.with_value(|l| l.plot.clone()));
        let click = (x1 - x0).hypot(y1 - y0) < 4.0;
        self.session.change(|s| {
            if !adding {
                s.select(None);
            }
            let inside = |b: &Band| (x0.min(x1)..=x0.max(x1)).contains(&plot.x(b.f)) && (y0.min(y1)..=y0.max(y1)).contains(&plot.band_y(b));
            let found: Vec<usize> = s.bands().iter().enumerate().filter(|(i, b)| !click && inside(b) && !s.is_selected(*i)).map(|(i, _)| i).collect();
            s.live.selected.extend(found);
        });
    }

    pub fn add_band(self, e: MouseEvent) {
        let (x, y) = self.at(&e);
        let plot = self.layout.with_value(|l| l.plot.clone());
        if e.alt_key() || self.state(|s| s.live.locked || s.sweeps()) || self.band_at(x, y).is_some() || !plot.level_with(y) {
            return;
        }
        let g = js::round((plot.db_at(y) - plot.centre) * 10.0) / 10.0;
        self.session.edit(|s| s.add_band(Band { g, ..Band::at(plot.hz_at(x).clamp(20.0, 20000.0)) }));
    }

    pub fn delete_band(self, e: MouseEvent) {
        e.prevent_default();
        let (x, y) = self.at(&e);
        if let Some(band) = self.band_at(x, y).filter(|_| self.state(|s| !s.live.locked)) {
            self.session.edit(|s| if s.live.selected.len() > 1 && s.is_selected(band) { s.delete_selected() } else { s.delete_band(band) });
        }
    }

    pub fn wheel(self, e: WheelEvent) {
        let up = e.delta_y() < 0.0;
        if e.ctrl_key() {
            e.prevent_default();
            return self.session.change(|s| {
                let i = RANGES.iter().position(|r| *r == s.range).unwrap_or(2);
                s.range = RANGES[if up { i.saturating_sub(1) } else { (i + 1).min(RANGES.len() - 1) }];
            });
        }
        let (x, y) = self.at(&e);
        let Some(band) = self.band_at(x, y).or_else(|| self.state(State::current)).filter(|_| self.state(|s| !s.live.locked)) else { return };
        e.prevent_default();
        let k = if e.shift_key() { 1.02 } else { 1.1 };
        self.session.edit(|s| {
            if !s.is_selected(band) {
                s.select(Some(band));
            }
            let k = if up { k } else { 1.0 / k };
            for i in s.live.selected.clone() {
                s.bands_mut().get_mut(i).into_iter().filter(|b| !b.lock).for_each(|b| b.q = (b.q * k).clamp(0.05, 50.0));
            }
        });
    }

    pub fn key(self, e: KeyboardEvent) {
        let (n, current) = self.state(|s| (s.bands().len(), s.current()));
        let (key, fine) = (e.key(), e.shift_key());
        if n > 0 && (key == "," || key == ".") {
            e.prevent_default();
            let to = current.map_or(0, |i| (i + if key == "." { 1 } else { n - 1 }) % n);
            return self.session.change(|s| s.select(Some(to)));
        }
        if self.state(|s| s.live.locked || s.current_band().is_none_or(|b| b.lock)) {
            return;
        }
        let octaves = f64::exp2(if fine { 1.0 / 96.0 } else { 1.0 / 24.0 });
        let width = if fine { 1.02 } else { 1.1 };
        let gain = |b: &mut Band, db: f64| {
            if b.has_gain() {
                b.g = (js::round((b.g + db) * 10.0) / 10.0).clamp(-30.0, 30.0);
            }
        };
        let db = if fine { 0.1 } else { 0.5 };
        let change: Box<dyn FnOnce(&mut Band)> = match key.as_str() {
            "ArrowLeft" => Box::new(move |b| b.f = (b.f / octaves).clamp(20.0, 20000.0)),
            "ArrowRight" => Box::new(move |b| b.f = (b.f * octaves).clamp(20.0, 20000.0)),
            "ArrowUp" => Box::new(move |b| gain(b, db)),
            "ArrowDown" => Box::new(move |b| gain(b, -db)),
            "[" => Box::new(move |b| b.q = (b.q / width).clamp(0.05, 50.0)),
            "]" => Box::new(move |b| b.q = (b.q * width).clamp(0.05, 50.0)),
            _ => return,
        };
        e.prevent_default();
        e.stop_propagation();
        if self.nudging.with_value(Option::is_none) {
            self.session.remember();
        }
        restart(self.nudging, ONE_NUDGE, move || self.nudging.set_value(None));
        self.session.change(|s| {
            if let Some(b) = s.current_band_mut() {
                change(b);
            }
        });
    }
}

impl State {
    /// Dragging on the graph sweeps the tone. Only on the Tests tab, where the button for it is.
    fn sweeps(&self) -> bool {
        self.live.sweep && self.tab == "gen"
    }
    fn toggle_curve(&mut self, curve: &Shown) {
        match curve {
            Shown::Bounds => self.show_bounds = !self.show_bounds,
            Shown::Target => self.show_target = !self.show_target,
            Shown::Meas(members) => {
                let on = !members.iter().any(|i| self.meas[*i].on);
                members.iter().for_each(|i| self.meas[*i].on = on);
            }
        }
    }
    fn remove_curve(&mut self, curve: &Shown) {
        match curve {
            Shown::Bounds => {}
            Shown::Target => {
                self.target = None;
                self.flat = false;
            }
            Shown::Meas(members) => {
                let mut i = 0;
                self.meas.retain(|_| {
                    i += 1;
                    !members.contains(&(i - 1))
                });
            }
        }
    }
}
