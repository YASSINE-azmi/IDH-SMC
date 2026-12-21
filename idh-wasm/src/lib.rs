//! WebAssembly bindings for the idh-smc browser demo.
//!
//! The logic lives in [`core`], which is plain Rust and tested natively. The
//! functions here only move JSON strings and byte arrays across the
//! JavaScript boundary. This crate can't use `#![forbid(unsafe_code)]`:
//! `#[wasm_bindgen]` expands to FFI glue that contains `unsafe` blocks.
#![deny(missing_docs)]

pub mod core;

use wasm_bindgen::prelude::*;

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, JsError> {
    serde_json::to_string(v).map_err(|e| JsError::new(&e.to_string()))
}

/// Runs one lab trial. Takes a `LabParams` JSON string and returns a
/// `LabReport` JSON string.
///
/// # Errors
///
/// Malformed JSON or invalid parameters.
#[wasm_bindgen]
pub fn lab_run(params_json: &str) -> Result<String, JsError> {
    let p: core::LabParams =
        serde_json::from_str(params_json).map_err(|e| JsError::new(&e.to_string()))?;
    to_json(&core::lab_run(&p).map_err(|e| JsError::new(&e))?)
}

/// Encodes and renders a code. `input_json` is a `LabParams` input object;
/// `version` 0 picks the smallest version that fits. Returns an
/// `EncodeReport` JSON string.
///
/// # Errors
///
/// Malformed JSON, invalid input, or input too large for the version.
#[wasm_bindgen]
pub fn encode(input_json: &str, version: u32, ecc: &str) -> Result<String, JsError> {
    let input: core::LabInput =
        serde_json::from_str(input_json).map_err(|e| JsError::new(&e.to_string()))?;
    // u32, not u8: wasm-bindgen would wrap a typed 300 into a valid version.
    let version = match version {
        0 => None,
        v => Some(u8::try_from(v).map_err(|_| JsError::new("version must be between 1 and 80"))?),
    };
    to_json(&core::encode(&input, version, ecc).map_err(|e| JsError::new(&e))?)
}

/// Decodes every code in an 8-bit grayscale photo and returns a JSON array of
/// `DecodeReport`.
///
/// # Errors
///
/// Only if the report can't be serialized.
#[wasm_bindgen]
pub fn decode_gray(width: u32, height: u32, gray: &[u8]) -> Result<String, JsError> {
    to_json(&core::decode_gray(width, height, gray))
}

/// Trials per sweep point for a version: see [`core::sweep_cap`].
#[wasm_bindgen]
#[must_use]
pub fn sweep_cap(trials: u32, version: u8) -> u32 {
    core::sweep_cap(trials, version)
}

/// Times one encode and decode of a full code and returns a `BenchReport`
/// JSON string. `ecc` is `"L"`, `"M"`, `"Q"` or `"H"`.
///
/// # Errors
///
/// An unknown level, a version out of range, or a decode failure.
#[wasm_bindgen]
pub fn bench(version: u8, ecc: &str, damage: bool) -> Result<String, JsError> {
    let ecc = core::parse_ecc(ecc).map_err(|e| JsError::new(&e))?;
    to_json(&core::bench(version, ecc, damage).map_err(|e| JsError::new(&e))?)
}
