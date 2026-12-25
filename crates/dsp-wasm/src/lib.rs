//! A small, dependency-free WebAssembly interface to `sculpt-dsp` (glue: `ui/dsp.js`).
//!
//! Calling convention: JavaScript writes arguments into an input buffer (`f64_in` for numbers,
//! `str_in` for UTF-8 text), calls a function, then reads the output buffer (`out_f64_*` or
//! `out_str_*`). Hot paths (curves, every frame) are pure numbers; the rest use JSON.
//! The module is single-threaded, so the buffers are plain statics behind a `RefCell`-free cell.

use sculpt_dsp::{apo, filters, fit, grid, loudness, Band};
use std::cell::UnsafeCell;

struct Bufs {
    f_in: Vec<f64>,
    s_in: Vec<u8>,
    f_out: Vec<f64>,
    s_out: Vec<u8>,
}
struct Cell(UnsafeCell<Bufs>);
// SAFETY: wasm32-unknown-unknown without threads: there is only ever one thread.
unsafe impl Sync for Cell {}
static B: Cell = Cell(UnsafeCell::new(Bufs { f_in: Vec::new(), s_in: Vec::new(), f_out: Vec::new(), s_out: Vec::new() }));
#[allow(clippy::mut_from_ref)]
fn b() -> &'static mut Bufs {
    // SAFETY: single-threaded, and no export holds a reference across calls.
    unsafe { &mut *B.0.get() }
}

const TYPE_CODES: [&str; 9] = ["PK", "LSC", "HSC", "LP", "HP", "BP", "NO", "AP", "TILT"];

/// Bands packed as 6 numbers each: type code, on (0/1), f, g, q, slope.
fn bands_in(n: usize) -> Vec<Band> {
    b().f_in[..n * 6]
        .chunks_exact(6)
        .map(|r| Band {
            on: r[1] != 0.0,
            t: TYPE_CODES.get(r[0] as usize).copied().unwrap_or("PK").to_string(),
            f: r[2],
            g: r[3],
            q: r[4],
            slope: Some(r[5]),
            lock: false,
        })
        .collect()
}
fn set_f(v: Vec<f64>) -> usize {
    let n = v.len();
    b().f_out = v;
    n
}
fn set_s(s: String) -> usize {
    let n = s.len();
    b().s_out = s.into_bytes();
    n
}
fn text_in(len: usize) -> &'static str {
    std::str::from_utf8(&b().s_in[..len]).unwrap_or("")
}
fn pts_in(n: usize) -> Vec<(f64, f64)> {
    b().f_in[..n * 2].chunks_exact(2).map(|p| (p[0], p[1])).collect()
}

// ---- buffers ----
#[no_mangle]
pub extern "C" fn f64_in(n: usize) -> *mut f64 {
    let v = &mut b().f_in;
    if v.len() < n {
        v.resize(n, 0.0);
    }
    v.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn str_in(n: usize) -> *mut u8 {
    let v = &mut b().s_in;
    if v.len() < n {
        v.resize(n, 0);
    }
    v.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn out_f64_ptr() -> *const f64 {
    b().f_out.as_ptr()
}
#[no_mangle]
pub extern "C" fn out_str_ptr() -> *const u8 {
    b().s_out.as_ptr()
}

// ---- curves (numbers in, numbers out; each returns the output length) ----
#[no_mangle]
pub extern "C" fn dsp_grid() -> usize {
    set_f(grid::grid().to_vec())
}
#[no_mangle]
pub extern "C" fn dsp_sum_curve(nbands: usize) -> usize {
    set_f(filters::sum_curve(&bands_in(nbands)))
}
#[no_mangle]
pub extern "C" fn dsp_band_curve() -> usize {
    set_f(filters::band_curve(&bands_in(1)[0]))
}
#[no_mangle]
pub extern "C" fn dsp_smooth(len: usize, n: f64) -> usize {
    set_f(grid::smooth(&b().f_in[..len], n))
}
#[no_mangle]
pub extern "C" fn dsp_normalize_1k(len: usize) -> usize {
    set_f(grid::normalize_1k(&b().f_in[..len]))
}
#[no_mangle]
pub extern "C" fn dsp_amp_avg(ncurves: usize) -> usize {
    let all = &b().f_in[..ncurves * grid::NG];
    let cs: Vec<&[f64]> = all.chunks_exact(grid::NG).collect();
    set_f(grid::amp_avg(&cs))
}
#[no_mangle]
pub extern "C" fn dsp_grid_from_pts(npts: usize, normalise: u32) -> usize {
    let p = pts_in(npts);
    set_f(if normalise != 0 { grid::grid_from_pts(&p) } else { grid::grid_raw(&p) })
}
#[no_mangle]
pub extern "C" fn dsp_roughness(len: usize) -> f64 {
    grid::roughness(&b().f_in[..len])
}
#[no_mangle]
pub extern "C" fn dsp_phon_offset(len: usize, target: f64) -> f64 {
    loudness::phon_offset(&b().f_in[..len], target)
}
/// weighting: 0 none, 1 A, 2 K; programme: 0 pink, 1 IEC 60268-1.
#[no_mangle]
pub extern "C" fn dsp_weighted_level(len: usize, weighting: u32, programme: u32) -> f64 {
    let w = [loudness::Weighting::None, loudness::Weighting::A, loudness::Weighting::K][weighting.min(2) as usize];
    let p = if programme == 0 { loudness::Programme::Pink } else { loudness::Programme::Iec };
    loudness::weighted_level(&b().f_in[..len], w, p)
}
/// ISO 226 equal-loudness contour: dB SPL at `f` that sounds as loud as 1 kHz at `phon`.
#[no_mangle]
pub extern "C" fn dsp_equal_loudness(f: f64, phon: f64) -> f64 {
    loudness::equal_loudness_spl(f, phon)
}
#[no_mangle]
pub extern "C" fn dsp_weighting_db(f: f64, weighting: u32) -> f64 {
    [loudness::Weighting::None, loudness::Weighting::A, loudness::Weighting::K][weighting.min(2) as usize].db(f)
}

// ---- text (UTF-8 in, numbers or UTF-8/JSON out) ----
/// Frequency-response text -> flat `[f0, dB0, f1, dB1, …]`.
#[no_mangle]
pub extern "C" fn dsp_parse_fr(len: usize) -> usize {
    set_f(grid::parse_fr(text_in(len)).into_iter().flat_map(|(f, v)| [f, v]).collect())
}
/// Equalizer APO / Peace / AutoEQ text -> JSON `{L, R, pre, split}`.
#[no_mangle]
pub extern "C" fn dsp_parse_config(len: usize) -> usize {
    set_s(serde_json::to_string(&apo::parse_config(text_in(len))).unwrap_or_default())
}
/// JSON bands -> Equalizer APO lines joined with `\n`.
#[no_mangle]
pub extern "C" fn dsp_filter_lines(len: usize) -> usize {
    let bands: Vec<Band> = serde_json::from_str(text_in(len)).unwrap_or_default();
    set_s(apo::filter_lines(&bands).join("\n"))
}
/// Curve in `f64_in` (NG values) -> one GraphicEQ line.
#[no_mangle]
pub extern "C" fn dsp_graphic_eq(pre: f64) -> usize {
    set_s(apo::graphic_eq(&b().f_in[..grid::NG], pre))
}

#[derive(serde::Deserialize)]
struct FitIn {
    meas: Vec<f64>,
    target: Vec<f64>,
    existing: Vec<Band>,
    opts: fit::FitOptions,
}
/// JSON `{meas, target, existing, opts}` -> JSON `{bands, before, after}` (or `{error}`).
#[no_mangle]
pub extern "C" fn dsp_fit_bands(len: usize) -> usize {
    let out = match serde_json::from_str::<FitIn>(text_in(len)) {
        Ok(a) if a.meas.len() == grid::NG && a.target.len() == grid::NG => {
            serde_json::to_string(&fit::fit_bands(&a.meas, &a.target, &a.existing, &a.opts)).unwrap_or_default()
        }
        Ok(_) => r#"{"error":"curves must have one value per grid point"}"#.into(),
        Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
    };
    set_s(out)
}
