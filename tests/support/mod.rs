// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! Shared by the integration tests: recorded oracle fixtures and the reference corpus.

#![allow(dead_code)]

pub mod corpus;
pub mod stub;

use std::path::PathBuf;

use kegla_elk::trace::Json;

/// `tests/fixtures/<name>`, parsed.
pub fn fixture(name: &str) -> Json {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// FNV-1a over 64-bit words, as `tests/oracle/elk-worker.mjs` and `RandomOracle.java` compute it.
#[derive(Clone, Copy, Debug)]
pub struct Fnv64(pub u64);

impl Default for Fnv64 {
    fn default() -> Self {
        Fnv64(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv64 {
    pub fn word(&mut self, w: u64) {
        self.0 = (self.0 ^ w).wrapping_mul(0x0000_0100_0000_01b3);
    }

    pub fn hex(&self) -> String {
        format!("{:016x}", self.0)
    }
}

/// A string member of a JSON object.
pub fn str_of<'a>(value: &'a Json, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or_else(|| panic!("missing string {key:?} in {value}"))
}

/// A number member of a JSON object.
pub fn num_of(value: &Json, key: &str) -> f64 {
    value
        .get(key)
        .and_then(Json::as_f64)
        .unwrap_or_else(|| panic!("missing number {key:?} in {value}"))
}

/// An array member of a JSON object.
pub fn arr_of<'a>(value: &'a Json, key: &str) -> &'a [Json] {
    value
        .get(key)
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("missing array {key:?} in {value}"))
}
