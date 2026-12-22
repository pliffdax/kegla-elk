// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The reference corpus's data model: JSON values with JavaScript's numbers and key order
//! ([`Json`]), and the comparison of a run with the recording ([`compare_case`]): the
//! per-processor trace first, reporting the first differing event with its processor slot and
//! field, then the result.
//!
//! Reading the archives themselves is test code (`tests/support`), so that the library does not
//! depend on Zstandard and tar.

mod compare;
pub mod dump;
mod json;
mod json_edit;

pub use compare::{
    compare_case, first_difference, first_trace_difference, CaseDifference, CaseRun,
    DifferenceKind, FieldDifference, Outcome, TraceDifference, TraceDifferenceKind, IGNORED_KEY,
};
pub use json::{Json, ParseError};
pub use json_edit::{is_array_index, js_number_to_string, JsonPath, JsonStep};
