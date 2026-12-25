//! Sculpt EQ's signal maths. Everything here is pure (no I/O) so the same code runs natively in the
//! desktop backend and as WebAssembly inside the interface.

pub mod apo;
pub mod filters;
pub mod fit;
pub mod grid;
pub mod loudness;
pub mod tables;
pub mod wav;

pub use filters::{band_curve, sum_curve, Band};
pub use grid::{grid, Curve, NG};

/// Reference sample rate used for drawing and fitting (Equalizer APO runs at the device rate,
/// but the curves are indistinguishable in the audible band).
pub const FS: f64 = 48_000.0;

pub(crate) fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}
