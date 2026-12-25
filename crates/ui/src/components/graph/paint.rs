//! Drawing, in the same order as the JavaScript interface did it.

use crate::dom::{self, Css};
use crate::model::bands;
use crate::model::curves::is_flat;
use crate::model::eq::Band;
use crate::model::state::{Slot, State};
use crate::model::{colours, js};
use sculpt_dsp::{filters, grid};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// Space around the plot; the bottom holds the band ruler and frequency labels.
const PAD_L: f64 = 54.0;
const PAD_R: f64 = 20.0;
const PAD_T: f64 = 16.0;
const PAD_B: f64 = 84.0;
/// The band ruler sits this far above the canvas bottom, frequency labels below it.
const RULER: f64 = 34.0;
/// Height of a line in the legend.
const LINE: f64 = 20.0;

const MONO: &str = "\"Martian Mono\",monospace";
const SANS: &str = "\"Archivo\",sans-serif";
/// The dot-matrix display face.
const DOTS: &str = "\"Doto\",\"Martian Mono\",monospace";

const TICKS: [u32; 31] = [
    20, 30, 40, 50, 60, 70, 80, 90, 100, 150, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 1500, 2000, 3000, 4000, 5000, 6000, 7000, 8000,
    9000, 10000, 15000, 20000,
];
const MAJORS: [u32; 10] = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];

/// What the pointer adds to the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// The selection box being drawn, corner to corner.
    pub marquee: Option<[f64; 4]>,
    /// The name in the legend under the pointer, as an index into `Layout::names`.
    pub hover: Option<usize>,
}

/// Where things are on the canvas, for the pointer to find.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub plot: Plot,
    pub names: Vec<Name>,
    /// The band ruler's ticks: band and x.
    pub ticks: Vec<(usize, f64)>,
}
/// A name in the legend that can be clicked.
#[derive(Clone, Debug)]
pub struct Name {
    pub curve: Shown,
    pub label: String,
    pub removable: bool,
    x0: f64,
    x1: f64,
    /// Where its × starts.
    cross: f64,
    y0: f64,
    y1: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    Bounds,
    Target,
    /// Indices into the measurements.
    Meas(Vec<usize>),
}
impl Layout {
    pub fn name_at(&self, x: f64, y: f64) -> Option<usize> {
        self.names.iter().position(|n| x >= n.x0 && x <= n.x1 && y >= n.y0 && y <= n.y1)
    }
    pub fn tick_at(&self, x: f64, y: f64) -> Option<usize> {
        let ruler = self.plot.h - RULER;
        if y < ruler - 40.0 || y > ruler + 12.0 {
            return None;
        }
        nearest(self.ticks.iter().map(|t| (t.0, (t.1 - x).abs())), 9.0)
    }
    pub fn band_at(&self, bands: &[Band], x: f64, y: f64) -> Option<usize> {
        nearest(bands.iter().enumerate().map(|(i, b)| (i, (self.plot.x(b.f) - x).hypot(self.plot.band_y(b) - y))), 14.0)
    }
}
impl Name {
    pub fn on_cross(&self, x: f64) -> bool {
        self.removable && x >= self.cross
    }
}
/// The closest within reach.
fn nearest(all: impl Iterator<Item = (usize, f64)>, reach: f64) -> Option<usize> {
    all.filter(|(_, d)| *d < reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// What the plot shows, and where.
#[derive(Clone, Debug, Default)]
pub struct Plot {
    pub w: f64,
    pub h: f64,
    /// dB above and below the centre.
    pub range: f64,
    /// The level in the middle of the y axis.
    pub centre: f64,
    /// Frequency range in Hz.
    pub hz: [f64; 2],
}
impl Plot {
    pub fn x(&self, f: f64) -> f64 {
        PAD_L + (f / self.hz[0]).log10() / (self.hz[1] / self.hz[0]).log10() * self.width()
    }
    pub fn y(&self, g: f64) -> f64 {
        PAD_T + (1.0 - (g - self.centre + self.range) / (2.0 * self.range)) * self.height()
    }
    pub fn hz_at(&self, x: f64) -> f64 {
        self.hz[0] * 10f64.powf((x - PAD_L) / self.width() * (self.hz[1] / self.hz[0]).log10())
    }
    pub fn db_at(&self, y: f64) -> f64 {
        (1.0 - (y - PAD_T) / self.height()) * 2.0 * self.range - self.range + self.centre
    }
    pub fn width(&self) -> f64 {
        self.w - PAD_L - PAD_R
    }
    pub fn height(&self) -> f64 {
        self.h - PAD_T - PAD_B
    }
    pub fn right(&self) -> f64 {
        self.w - PAD_R
    }
    pub fn bottom(&self) -> f64 {
        self.h - PAD_B
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x > PAD_L && x < self.right() && y > PAD_T && y < self.bottom()
    }
    /// Within the plot's height, at any x.
    pub fn level_with(&self, y: f64) -> bool {
        y >= PAD_T && y <= self.bottom()
    }
    /// A band's handle.
    pub fn band_y(&self, b: &Band) -> f64 {
        self.y(self.centre + if b.has_gain() { b.g } else { 0.0 })
    }
}

/// Fit the canvas to its box at the screen's pixel ratio and draw it. Returns where everything is.
pub fn paint(cv: &HtmlCanvasElement, s: &State, view: &View, light: bool) -> Option<Layout> {
    let (r, d) = (cv.get_bounding_client_rect(), dom::pixel_ratio());
    let (w, h) = (r.width(), r.height());
    if w == 0.0 {
        return None;
    }
    let size = ((w * d) as u32, (h * d) as u32);
    if (cv.width(), cv.height()) != size {
        cv.set_width(size.0);
        cv.set_height(size.1);
    }
    let ctx = dom::context_2d(cv);
    let _ = ctx.set_transform(d, 0.0, 0.0, d, 0.0, 0.0);
    let plot = Plot { w, h, range: s.range, centre: s.y_centre(), hz: s.x_range };
    let mut p = Painter { ctx, ink: Inks::now(), light, s, layout: Layout { plot, ..Layout::default() } };
    p.ctx.clear_rect(0.0, 0.0, w, h);
    p.scales();
    let shows = p.curves();
    p.handles();
    p.ruler();
    if let Some(m) = view.marquee {
        p.marquee(m);
    }
    if s.labels {
        p.legend(&shows, view.hover);
    }
    p.marks();
    Some(p.layout)
}

/// A copy of the graph as drawn, on its background.
pub fn copy_image(cv: &HtmlCanvasElement) -> Option<HtmlCanvasElement> {
    let copy: HtmlCanvasElement = dom::document().create_element("canvas").ok()?.dyn_into().ok()?;
    copy.set_width(cv.width());
    copy.set_height(cv.height());
    let ctx = dom::context_2d(&copy);
    ctx.set_fill_style_str(&Css::now().var("--graphbg"));
    ctx.fill_rect(0.0, 0.0, cv.width() as f64, cv.height() as f64);
    ctx.draw_image_with_html_canvas_element(cv, 0.0, 0.0).ok()?;
    Some(copy)
}

/// The theme's colours.
struct Inks {
    ink: String,
    ink2: String,
    muted: String,
    dim: String,
    grid0: String,
    hair: String,
    red: String,
    red_text: String,
    back: String,
}
impl Inks {
    fn now() -> Self {
        let css = Css::now();
        let v = |n| css.var(n);
        Inks {
            ink: v("--ink"), ink2: v("--ink2"), muted: v("--mut"), dim: v("--dim"), grid0: v("--grid0"),
            hair: v("--hair2"), red: v("--red"), red_text: v("--redtx"), back: v("--bg"),
        }
    }
}

/// What `curves` drew, for the legend.
struct Drawn {
    result: bool,
    eq: bool,
}
struct Entry {
    text: String,
    colour: String,
    shown: bool,
    /// What a click does, the curve's name in messages, and whether it has an ×.
    action: Option<(Shown, String, bool)>,
    line: Line,
}
#[derive(Clone, Copy, PartialEq)]
enum Line {
    /// A sentence, without a sample of the line.
    None,
    Solid(f64),
    Dotted,
}

struct Painter<'a> {
    ctx: CanvasRenderingContext2d,
    ink: Inks,
    light: bool,
    s: &'a State,
    layout: Layout,
}
impl Painter<'_> {
    fn dash(&self, d: &[f64]) {
        let a: js_sys::Array = d.iter().map(|v| wasm_bindgen::JsValue::from(*v)).collect();
        let _ = self.ctx.set_line_dash(&a);
    }
    fn stroke(&self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.ctx.begin_path();
        self.ctx.move_to(x0, y0);
        self.ctx.line_to(x1, y1);
        self.ctx.stroke();
    }
    /// A grid line of single dots, `gap` px apart.
    fn dots(&self, x0: f64, y0: f64, x1: f64, y1: f64, gap: f64) {
        self.ctx.set_stroke_style_str(&self.ink.dim);
        self.dash(&[1.0, gap - 1.0]);
        self.stroke(x0, y0, x1, y1);
        self.dash(&[]);
    }
    fn text(&self, t: &str, x: f64, y: f64) {
        let _ = self.ctx.fill_text(t, x, y);
    }
    fn width_of(&self, t: &str) -> f64 {
        self.ctx.measure_text(t).map_or(0.0, |m| m.width())
    }
    /// Fill with a see-through colour.
    fn tint(&self, colour: &str, alpha: f64, f: impl FnOnce(&CanvasRenderingContext2d)) {
        self.ctx.set_global_alpha(alpha);
        self.ctx.set_fill_style_str(colour);
        f(&self.ctx);
        self.ctx.set_global_alpha(1.0);
    }
    /// Start a path along a curve.
    fn trace(&self, curve: impl Iterator<Item = f64>) {
        let p = &self.layout.plot;
        self.ctx.begin_path();
        for (i, (f, v)) in grid::grid().iter().zip(curve).enumerate() {
            let (x, y) = (p.x(*f), p.y(v));
            if i == 0 { self.ctx.move_to(x, y) } else { self.ctx.line_to(x, y) }
        }
    }
    fn line(&self, curve: &[f64], colour: &str, width: f64, dash: &[f64]) {
        let (c, far) = (self.layout.plot.centre, self.s.range * 3.0);
        self.trace(curve.iter().map(|v| c + (v - c).clamp(-far, far)));
        self.ctx.set_stroke_style_str(colour);
        self.ctx.set_line_width(width);
        self.dash(dash);
        self.ctx.stroke();
        self.dash(&[]);
    }

    fn scales(&self) {
        let (ctx, p, ink) = (&self.ctx, &self.layout.plot, &self.ink);
        // horizontal grid, dB scale and its calibration ticks
        ctx.set_font(&format!("400 10px {MONO}"));
        ctx.set_line_width(1.0);
        ctx.set_fill_style_str(&ink.muted);
        ctx.set_text_align("right");
        let step = db_step(p.range);
        let n = (p.range / step).floor() as i32;
        for k in -n..=n {
            let g = p.centre + k as f64 * step;
            let y = crisp(p.y(g));
            if k == 0 {
                ctx.set_stroke_style_str(&ink.grid0);
                self.stroke(PAD_L, y, p.right(), y);
            } else {
                self.dots(PAD_L, y, p.right(), y, 6.0);
            }
            self.text(&db_label(g, p.centre), PAD_L - 10.0, y + 3.5);
        }
        ctx.set_stroke_style_str(&ink.dim);
        let mut g = (p.centre - p.range).ceil();
        while g <= p.centre + p.range {
            let y = crisp(p.y(g));
            self.stroke(PAD_L - if g % 5.0 != 0.0 { 3.0 } else { 6.0 }, y, PAD_L, y);
            g += 1.0;
        }

        // frequency grid, ruler calibration and labels (minor labels only when zoomed in, and none that would collide)
        let ruler = p.h - RULER;
        ctx.set_stroke_style_str(&ink.hair);
        self.stroke(PAD_L, ruler + 0.5, p.right(), ruler + 0.5);
        ctx.set_text_align("center");
        let [lo, hi] = p.hz;
        let mut last_label = f64::NEG_INFINITY;
        for f in TICKS {
            let hz = f as f64;
            if hz < lo * 0.999 || hz > hi * 1.001 {
                continue;
            }
            let (x, major) = (crisp(p.x(hz)), MAJORS.contains(&f));
            self.dots(x, PAD_T, x, p.bottom(), if major { 3.0 } else { 6.0 });
            ctx.set_stroke_style_str(if major { &ink.muted } else { &ink.dim });
            self.stroke(x, ruler, x, ruler + if major { 8.0 } else { 4.0 });
            let label = hz_label(f);
            if (major || hi / lo < 40.0) && x - last_label > self.width_of(&label) + 14.0 {
                self.text(&label, x, ruler + 22.0);
                last_label = x;
            }
        }
    }

    fn curves(&self) -> Drawn {
        let (s, ctx, p, ink) = (self.s, &self.ctx, &self.layout.plot, &self.ink);
        let (top, bottom, height) = (PAD_T, p.bottom(), p.bottom() - PAD_T);
        ctx.save();
        ctx.begin_path();
        ctx.rect(PAD_L, top, p.width(), height);
        ctx.clip();
        let target = if s.show_target { s.target_curve() } else { None };
        // Compensate: everything relative to the target
        let base = target.as_ref().filter(|_| s.flat);
        let less = |c: Vec<f64>| match base {
            Some(b) => c.iter().zip(b).map(|(v, t)| v - t).collect(),
            None => c,
        };
        let raised = |c: &[f64]| -> Vec<f64> { c.iter().map(|v| v + p.centre).collect() };

        if let Some((up, lo)) = s.bounds_curves().filter(|_| s.show_bounds) {
            let (up, lo) = (less(up), less(lo));
            self.trace(up.into_iter());
            for (f, v) in grid::grid().iter().zip(&lo).rev() {
                ctx.line_to(p.x(*f), p.y(*v));
            }
            ctx.close_path();
            self.tint(&ink.ink, 0.14, |c| c.fill());
        }
        if s.tab == "meas" {
            // the range Auto-EQ leaves alone
            let (lo, hi) = (or(s.match_opt.lo, 20.0), or(s.match_opt.hi, 20000.0));
            self.tint(&ink.ink, 0.07, |c| {
                if lo > 20.0 {
                    c.fill_rect(PAD_L, top, (p.x(lo) - PAD_L).max(0.0), height);
                }
                if hi < 20000.0 {
                    c.fill_rect(p.x(hi), top, p.right() - p.x(hi), height);
                }
            });
        }
        let marks = s.live.marks.map(|m| m.filter(|m| *m != 0.0));
        if let [Some(a), Some(b)] = marks {
            self.tint(&ink.ink, 0.08, |c| c.fill_rect(p.x(a.min(b)), top, (p.x(b) - p.x(a)).abs(), height));
        }
        for m in marks.into_iter().flatten() {
            ctx.set_stroke_style_str(&ink.ink);
            self.dash(&[4.0, 4.0]);
            self.stroke(p.x(m), top, p.x(m), bottom);
            self.dash(&[]);
        }
        if let Some(f) = s.live.tone.filter(|f| *f > 0.0) {
            ctx.set_stroke_style_str(&ink.red);
            self.stroke(p.x(f), top, p.x(f), bottom);
            // its frequency beside the line, on the side with room and below the marks and the setup strip
            let label = bands::hz_label(f);
            ctx.set_font(&format!("800 14px {DOTS}"));
            ctx.set_fill_style_str(&ink.red_text);
            ctx.set_text_align("left");
            let w = self.width_of(&label);
            let x = if p.x(f) + 10.0 + w > p.right() { p.x(f) - 8.0 - w } else { p.x(f) + 8.0 };
            self.text(&label, x, top + 76.0);
        }

        let thick = or(s.line_width, 1.0);
        if let Some(t) = &target {
            let flat = vec![0.0; grid::NG];
            self.line(if base.is_some() { &flat } else { t }, &ink.muted, 1.4 * thick, &[2.0 * thick, 4.0 * thick]);
        }
        if let Some(ir) = s.live.ir.as_ref().filter(|_| s.conv.on && !s.conv.path.is_empty()) {
            self.line(&raised(&ir.resp), &ink.dim, 1.2 * thick, &[6.0, 3.0]);
        }
        for set in s.meas_sets() {
            if let Some(c) = s.visible_curve(&set.members) {
                self.line(&less(c), &colours::shown(&set.color, self.light), 1.5 * thick, &[]);
            }
        }
        if let Some(b) = s.current_band().filter(|b| b.on) {
            let c = raised(&filters::band_curve(&b.into()));
            self.trace(c.iter().copied());
            ctx.line_to(p.x(grid::grid()[grid::NG - 1]), p.y(p.centre));
            ctx.line_to(p.x(grid::grid()[0]), p.y(p.centre));
            ctx.close_path();
            self.tint(&ink.red, 0.1, |c| c.fill());
            self.line(&c, &ink.red, thick, &[]);
        }
        let eq = s.edited_curve();
        let mut result = false;
        if !s.bypass && s.show_result {
            for members in s.headphones(true) {
                if let Some(c) = s.result_curve(&members) {
                    self.line(&less(c), &ink.ink, 2.6 * thick, if result { &[9.0, 5.0] } else { &[] });
                    result = true;
                }
            }
        }
        let shows_eq = !is_flat(&eq) && if result { s.show_eq_over } else { s.show_eq };
        if !s.bypass && shows_eq {
            self.line(&raised(&eq), &ink.red, if result { 1.2 } else { 2.2 } * thick, &[]);
        }
        ctx.restore();
        Drawn { result, eq: shows_eq }
    }

    /// The bands' handles: numbered when selected; switched-off bands stay in place, dashed.
    fn handles(&self) {
        let (s, ctx, p, ink) = (self.s, &self.ctx, &self.layout.plot, &self.ink);
        ctx.set_font(&format!("400 9.5px {MONO}"));
        for (i, b) in s.bands().iter().enumerate() {
            let (x, y, picked) = (p.x(b.f), p.band_y(b), s.is_selected(i));
            if x < PAD_L - 6.0 || x > p.right() + 6.0 || y < PAD_T - 6.0 || y > p.bottom() + 6.0 {
                continue;
            }
            let r = if picked { 5.5 } else { 4.5 };
            ctx.begin_path();
            let _ = ctx.arc(x, y, r, 0.0, 7.0);
            ctx.set_fill_style_str(if picked { &ink.red } else { &ink.back });
            ctx.fill();
            self.dash(if b.on { &[] } else { &[2.0, 2.0] });
            ctx.set_stroke_style_str(match (picked, b.on) {
                (true, _) => &ink.red,
                (_, true) => &ink.ink,
                _ => &ink.muted,
            });
            ctx.set_line_width(1.4);
            ctx.stroke();
            self.dash(&[]);
            if b.lock {
                ctx.set_stroke_style_str(if picked { &ink.red } else { &ink.ink });
                ctx.set_line_width(1.0);
                ctx.stroke_rect(x - r - 3.5, y - r - 3.5, 2.0 * r + 7.0, 2.0 * r + 7.0);
            }
            if picked {
                ctx.set_fill_style_str(&ink.red_text);
                ctx.set_text_align("left");
                self.text(&format!("{:02}", i + 1), x + 8.0, y - 7.0);
            }
        }
    }

    /// One tick per band under the plot: solid on, dashed off, doubled red when selected.
    fn ruler(&mut self) {
        let (s, ctx, p, ink) = (self.s, &self.ctx, &self.layout.plot, &self.ink);
        let ruler = p.h - RULER;
        ctx.set_font(&format!("900 13px {DOTS}"));
        let mut all: Vec<_> = s.bands().iter().enumerate().map(|(i, b)| (i, b.on, p.x(b.f))).collect();
        all.sort_by(|a, b| a.2.total_cmp(&b.2));
        let (mut last, mut lane, mut ticks) = (f64::NEG_INFINITY, 0, Vec::new());
        for (i, on, x) in all {
            if x < PAD_L - 2.0 || x > p.right() + 2.0 {
                continue;
            }
            // numbers that would touch take turns on two lanes
            lane = if x - last < 24.0 { (lane + 1) % 2 } else { 0 };
            last = x;
            let picked = s.is_selected(i);
            if picked {
                ctx.set_stroke_style_str(&ink.red);
                ctx.set_line_width(1.4);
                for d in [-2.0, 2.0] {
                    self.stroke(x + d, ruler - 22.0, x + d, ruler + 7.0);
                }
            } else {
                ctx.set_stroke_style_str(if on { &ink.ink } else { &ink.muted });
                ctx.set_line_width(1.2);
                self.dash(if on { &[] } else { &[3.0, 2.0] });
                self.stroke(x, ruler - 20.0, x, ruler + 6.0);
                self.dash(&[]);
            }
            ctx.set_fill_style_str(match (picked, on) {
                (true, _) => &ink.red_text,
                (_, true) => &ink.ink,
                _ => &ink.muted,
            });
            ctx.set_text_align("center");
            self.text(&format!("{:02}", i + 1), x, ruler - 26.0 - lane as f64 * 11.0);
            ticks.push((i, x));
        }
        self.layout.ticks = ticks;
    }

    fn marquee(&self, [x0, y0, x1, y1]: [f64; 4]) {
        let (x, y, w, h) = (x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs());
        self.tint(&self.ink.ink, 0.08, |c| c.fill_rect(x, y, w, h));
        self.ctx.set_global_alpha(0.6);
        self.ctx.set_stroke_style_str(&self.ink.ink);
        self.ctx.set_line_width(1.0);
        self.ctx.stroke_rect(x + 0.5, y + 0.5, w, h);
        self.ctx.set_global_alpha(1.0);
    }

    fn entries(&self, drawn: &Drawn) -> Vec<Entry> {
        let (s, ink) = (self.s, &self.ink);
        let mut all = Vec::new();
        if s.mixes_rigs() {
            all.push(Entry { text: "Curves from different rigs are shown together".into(), colour: ink.red_text.clone(), shown: true, action: None, line: Line::None });
        }
        if s.fitting_bounds().is_some() {
            all.push(Entry {
                text: "Preference bounds".into(), colour: ink.muted.clone(), shown: s.show_bounds, action: Some((Shown::Bounds, String::new(), false)), line: Line::Solid(1.6),
            });
        }
        if let Some(t) = &s.target {
            all.push(Entry {
                text: t.label() + if s.flat { " (compensated)" } else { "" }, colour: ink.muted.clone(), shown: s.show_target,
                action: Some((Shown::Target, format!("{} target", t.name), true)), line: Line::Dotted,
            });
        }
        for set in s.meas_sets() {
            all.push(Entry {
                text: set.label.clone(), colour: colours::shown(&set.color, self.light), shown: set.members.iter().any(|i| s.meas[*i].on),
                action: Some((Shown::Meas(set.members), set.label, true)), line: Line::Solid(1.6),
            });
        }
        if drawn.result {
            let text = if s.flat && s.target.is_some() { "Result with EQ (compensated)" } else { "Result with EQ" };
            all.push(Entry { text: text.into(), colour: ink.ink.clone(), shown: true, action: None, line: Line::Solid(2.6) });
        }
        let on = |b: &[Band]| b.iter().filter(|b| b.on).count();
        let n = on(s.bands());
        // a tilt alone also draws the line, but there are no filters to count then
        if drawn.eq && n > 0 {
            let count = if s.shows_both_sides() { format!("L {}, R {} filters", on(&s.eq.l), on(&s.eq.r)) } else { format!("{n} filter{}", if n > 1 { "s" } else { "" }) };
            all.push(Entry { text: format!("EQ · {count}"), colour: ink.red.clone(), shown: true, action: None, line: Line::Solid(1.6) });
        }
        all
    }

    /// The names of the curves, in the bottom-left corner of the plot, growing upwards. A flat backing keeps them
    /// readable over the curves.
    fn legend(&mut self, drawn: &Drawn, hover: Option<usize>) {
        let (ctx, p, ink) = (&self.ctx, &self.layout.plot, &self.ink);
        ctx.set_font(&format!("500 12.5px {SANS}"));
        ctx.set_text_align("left");
        let most = p.width() * 0.45;
        let entries: Vec<_> = self.entries(drawn).into_iter().map(|mut e| {
            let full = e.text.chars().count();
            while self.width_of(&e.text) > most && e.text.chars().count() > 8 {
                e.text.pop();
                e.text.pop();
            }
            if e.text.chars().count() != full {
                e.text.push('…');
            }
            let w = self.width_of(&e.text);
            (e, w)
        }).collect();
        if entries.is_empty() {
            return;
        }
        let rows = entries.len() as f64;
        let row_width = |(e, w): &(Entry, f64)| if e.line == Line::None { 0.0 } else { 22.0 } + w + if e.action.as_ref().is_some_and(|a| a.2) { 22.0 } else { 0.0 };
        let widest = entries.iter().map(row_width).fold(f64::NEG_INFINITY, f64::max);
        let top = p.bottom() - 12.0 - (rows - 1.0) * LINE;
        self.tint(&ink.back, 0.86, |c| c.fill_rect(PAD_L + 8.0, top - 15.0, widest + 16.0, rows * LINE + 6.0));

        let mut names = Vec::new();
        for (i, (e, w)) in entries.into_iter().enumerate() {
            let (x, y) = (PAD_L + 16.0, top + i as f64 * LINE);
            let text_x = if e.line == Line::None { x } else { x + 22.0 };
            let hovered = e.action.is_some() && hover == Some(names.len());
            ctx.set_global_alpha(if e.shown { 1.0 } else { 0.4 });
            if e.line != Line::None {
                ctx.set_stroke_style_str(&e.colour);
                ctx.set_line_width(if let Line::Solid(w) = e.line { w } else { 1.6 });
                self.dash(if e.line == Line::Dotted { &[2.0, 3.0] } else { &[] });
                self.stroke(x, y - 4.0, x + 14.0, y - 4.0);
                self.dash(&[]);
            }
            ctx.set_fill_style_str(match e.line {
                Line::None => &e.colour,
                _ if e.shown => &ink.ink2,
                _ => &ink.muted,
            });
            self.text(&e.text, text_x, y);
            if hovered {
                ctx.fill_rect(text_x, y + 4.0, w, 1.0);
            }
            let Some((curve, label, removable)) = e.action else { continue };
            if removable {
                let (cx, cy) = (text_x + w + 12.0, y - 4.0);
                ctx.set_global_alpha(if hovered { 1.0 } else { 0.4 });
                ctx.set_stroke_style_str(&ink.ink);
                ctx.set_line_width(1.2);
                ctx.begin_path();
                ctx.move_to(cx - 3.0, cy - 3.0);
                ctx.line_to(cx + 3.0, cy + 3.0);
                ctx.move_to(cx + 3.0, cy - 3.0);
                ctx.line_to(cx - 3.0, cy + 3.0);
                ctx.stroke();
            }
            let x1 = text_x + w + if removable { 20.0 } else { 4.0 };
            names.push(Name { curve, label, removable, x0: x - 4.0, x1, cross: text_x + w + 4.0, y0: y - 14.0, y1: y + 6.0 });
        }
        ctx.set_global_alpha(1.0);
        self.layout.names = names;
    }

    /// In the top right corner: comparing slot B, editing locked.
    fn marks(&self) {
        let (s, ctx, right) = (self.s, &self.ctx, self.layout.plot.right());
        ctx.set_font(&format!("800 13px {DOTS}"));
        ctx.set_text_align("right");
        let slot = (s.live.slot == Slot::B).then_some((if s.cmp.flat { "LISTENING TO B · EQ OFF" } else { "EDITING B" }, &self.ink.red_text));
        let locked = s.live.locked.then_some(("EDITING LOCKED", &self.ink.muted));
        for (i, (t, colour)) in slot.into_iter().chain(locked).enumerate() {
            let (w, y) = (self.width_of(t) + 18.0, PAD_T + 18.0 + i as f64 * 28.0);
            ctx.set_stroke_style_str(colour);
            ctx.set_line_width(1.0);
            ctx.stroke_rect(right - 10.0 - w + 0.5, y - 13.5, w, 20.0);
            ctx.set_fill_style_str(colour);
            self.text(t, right - 19.0, y);
        }
    }
}

/// The saved value, or the default for a missing one.
fn or(v: f64, default: f64) -> f64 {
    if v == 0.0 { default } else { v }
}
/// dB between grid lines for a given range.
fn db_step(range: f64) -> f64 {
    match range {
        r if r <= 6.0 => 1.0,
        r if r <= 12.0 => 2.0,
        r if r <= 25.0 => 5.0,
        _ => 10.0,
    }
}
fn db_label(g: f64, centre: f64) -> String {
    let sign = if centre == 0.0 && g > 0.0 { "+" } else { "" };
    if (g - g.round()).abs() < 1e-9 {
        format!("{sign}{}", g.round() as i64)
    } else {
        format!("{sign}{}", js::to_fixed(g, 1))
    }
}
fn hz_label(f: u32) -> String {
    if f >= 1000 {
        format!("{}k", f as f64 / 1000.0)
    } else {
        f.to_string()
    }
}
/// Centre a 1px line on a pixel.
fn crisp(v: f64) -> f64 {
    js::round(v) + 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_read_like_the_javascript_ones() {
        assert_eq!([20, 150, 1000, 1500, 20000].map(hz_label), ["20", "150", "1k", "1.5k", "20k"]);
        assert_eq!([db_label(45.0, 40.0), db_label(5.0, 0.0), db_label(-5.0, 0.0), db_label(42.5, 37.5)], ["45", "+5", "-5", "42.5"]);
    }

    #[test]
    fn plot_corners_and_back() {
        let p = Plot { w: 1000.0, h: 600.0, range: 20.0, centre: 40.0, hz: [20.0, 20000.0] };
        assert!((p.x(20.0) - PAD_L).abs() < 1e-9 && (p.x(20000.0) - (1000.0 - PAD_R)).abs() < 1e-9);
        assert!((p.y(60.0) - PAD_T).abs() < 1e-9 && (p.y(20.0) - (600.0 - PAD_B)).abs() < 1e-9);
        assert!((p.hz_at(p.x(440.0)) - 440.0).abs() < 1e-6 && (p.db_at(p.y(33.0)) - 33.0).abs() < 1e-9);
    }

    #[test]
    fn the_nearest_within_reach() {
        assert_eq!(nearest([(0, 5.0), (1, 3.0), (2, 3.0)].into_iter(), 14.0), Some(1));
        assert_eq!(nearest([(0, 14.0)].into_iter(), 14.0), None);
    }
}
