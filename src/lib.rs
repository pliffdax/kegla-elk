// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0
//
// Kegla's own code, part of the port of Eclipse Layout Kernel (see NOTICE).

//! A Rust translation of the part of ELK Layered (Eclipse Layout Kernel, tag `v0.11.0`) that
//! FlowCraft exercises, meant to give the same results as elkjs 0.11.1 byte for byte.
//!
//! - [`js::elk_js::layout`]: `elk.layout(graph)` on a JSON graph, as FlowCraft calls it.
//! - [`graph`]: the ELK graph and its JSON import (`org.eclipse.elk.graph`, `.graph.json`).
//! - [`alg::layered`]: ELK Layered on its layered graph, an arena of elements addressed by
//!   typed indices.
//! - [`core`]: the layout kernel parts ELK Layered uses (options, vectors, the algorithm
//!   assembler, the recursive layout engine).
//! - [`java`]: the parts of the Java platform whose behaviour reaches the layout, as GWT 2.11
//!   compiles them for elkjs.
//! - [`trace`]: JSON values, the per-processor trace and the comparer for the reference corpus
//!   (`crates/kegla-flow/tests/golden/elk`).
//!
//! Every processor FlowCraft's option sets select is ported (slices S0 to S8), so a graph of
//! FlowCraft's input form is laid out from import to export; on the reference corpus the result
//! equals elkjs's byte for byte in every case. An input, option or strategy outside that scope
//! fails with [`error::ElkError::Unsupported`]. Layouts recurse deeply (once per node in the
//! network simplex): call [`js::elk_js::layout`] on a thread with a large stack (the tests use
//! 256 MiB). The porting rules and the measurements are in this crate's `README.md`.

pub mod alg;
pub mod core;
pub mod error;
pub mod graph;
pub mod java;
pub mod networksimplex;
pub mod trace;

// elkjs's entry point.
pub mod js;
