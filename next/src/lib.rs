pub mod bridge;
pub mod catalog;
mod checks;
pub mod doctor;
pub mod edit;
pub mod host;
mod shape;
pub mod verse;
pub use serde_json::{json, Value};
#[cfg(feature = "handoff")]
pub mod handoff;
pub mod native;
#[cfg(feature = "packages")]
pub mod packages;
pub mod workflow;

pub fn parse_fields(s: &str) -> catalog::Result<Value> {
    Ok(serde_json::from_str(s)?)
}
pub fn pretty(v: &Value) -> catalog::Result<String> {
    Ok(serde_json::to_string_pretty(v)?)
}

pub mod sync;

#[cfg(any(target_os = "linux", test))]
pub mod wine;

pub mod assets;
pub mod parity;
pub mod preset;
pub mod templates;

pub mod lab;

pub mod review;
pub mod rpc;

pub mod identity;
pub mod mutation;

pub mod adoption;
