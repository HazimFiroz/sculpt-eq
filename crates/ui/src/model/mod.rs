//! What the app knows and what it writes, without any page code: this part also builds and is tested natively.
//!
//! The saved JSON has the same shape as the JavaScript interface's, so either can read the other's data. The tests in
//! `tests/golden_*.rs` hold it to files made by running that interface.

pub mod actions;
pub mod bands;
pub mod colours;
pub mod config;
pub mod curves;
pub mod eq;
pub mod fit;
pub mod hearing;
pub mod history;
pub mod import;
pub mod js;
pub mod output;
pub mod presets;
pub mod site;
pub mod state;

/// Reads and writes a struct's fields under their saved names. A value of the wrong kind is skipped, so one bad entry
/// can't cost the user the rest of the session.
macro_rules! saved_fields {
    ($t:ty { $($key:literal => $($field:ident).+),* $(,)? }) => {
        impl $t {
            fn read_fields(&mut self, saved: &serde_json::Map<String, serde_json::Value>) {
                $(if let Some(v) = saved.get($key).and_then(|v| serde_json::from_value(v.clone()).ok()) {
                    self.$($field).+ = v;
                })*
            }
            fn write_fields(&self, out: &mut serde_json::Map<String, serde_json::Value>) {
                $(out.insert($key.into(), serde_json::json!(self.$($field).+));)*
            }
        }
    };
}
pub(crate) use saved_fields;
