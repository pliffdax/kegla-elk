// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The port's acceptance, end to end: `elk_js::layout`, the public entry point, with no observer,
//! no stub and no recorded state, on every case of the reference corpus
//! (`crates/kegla-flow/tests/golden/elk`: the five option sets and the FlowCraft-built graphs).
//! Its result, written as `JSON.stringify` writes it (`Json::to_js_string`), must equal the
//! recorded `elk.out.json` byte for byte, and for a layout elkjs throws in, the port must fail
//! with an elkjs error whose message equals the recorded `elk.err`. No case is exempt.
//!
//! Layouts run on threads with 256 MiB stacks: the network simplex and
//! `NetworkSimplexLayerer.connectedComponentsDFS` recurse once per node, as in ELK.

mod support;

use std::thread;
use std::time::Instant;

use kegla_elk::error::ElkError;
use kegla_elk::js::elk_js;
use kegla_elk::trace::{first_difference, Json, Outcome};
use support::corpus::{Case, Corpus, ARCHIVES};

/// The stack of a thread that lays out.
const STACK: usize = 256 << 20;

/// The corpus: 2,966 cases, 41 of them layouts elkjs throws in.
const CASES: usize = 2_966;
const ERRORS: usize = 41;

#[derive(Default)]
struct SetResult {
    cases: usize,
    layouts_equal: usize,
    errors_equal: usize,
    bytes: usize,
    failures: Vec<String>,
}

/// Why the port's result is not the recorded one, or `None`.
fn problem(case: &Case) -> Option<String> {
    let result = elk_js::layout(&case.input);
    match (&case.outcome, result) {
        (Outcome::Layout(expected), Ok(actual)) => {
            let text = actual.to_js_string();
            let recorded = case.output_text.as_deref().expect("elk.out.json");
            if text == recorded {
                return None;
            }
            let at = text
                .bytes()
                .zip(recorded.bytes())
                .position(|(a, b)| a != b)
                .unwrap_or(text.len().min(recorded.len()));
            let detail = first_difference(expected, &actual)
                .map_or_else(|| "the values are equal".to_owned(), |d| d.to_string());
            Some(format!(
                "elk.out.json differs at byte {at} ({} bytes, recorded {}): {detail}",
                text.len(),
                recorded.len()
            ))
        }
        (Outcome::Error(expected), Err(actual)) => {
            if actual.is_elkjs_error() && actual.message() == *expected {
                None
            } else {
                Some(format!("error {actual:?}, recorded {expected:?}"))
            }
        }
        (Outcome::Layout(_), Err(actual)) => Some(format!("error {actual:?}, recorded a layout")),
        (Outcome::Error(expected), Ok(_)) => {
            Some(format!("a layout, recorded the error {expected:?}"))
        }
    }
}

fn run_set(corpus: &Corpus, set: &str) -> SetResult {
    corpus.verify_archive(&format!("{set}.tar.zst"));
    let cases = corpus.read_set(set);
    let mut out = SetResult {
        cases: cases.len(),
        ..SetResult::default()
    };
    for case in &cases {
        match problem(case) {
            None => match &case.outcome {
                Outcome::Layout(_) => {
                    out.layouts_equal += 1;
                    out.bytes += case.output_text.as_ref().map_or(0, String::len);
                }
                Outcome::Error(_) => out.errors_equal += 1,
            },
            Some(p) => out.failures.push(format!("{set} {}: {p}", case.id)),
        }
    }
    out
}

#[test]
fn elk_js_layout_equals_elkjs_on_the_whole_corpus() {
    let start = Instant::now();
    let corpus = Corpus::open();
    let results: Vec<(&str, SetResult)> = thread::scope(|s| {
        let handles: Vec<_> = ARCHIVES
            .iter()
            .map(|&set| {
                let worker = thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(s, || run_set(&corpus, set))
                    .expect("a set worker");
                (set, worker)
            })
            .collect();
        handles
            .into_iter()
            .map(|(set, h)| (set, h.join().expect("a set worker")))
            .collect()
    });

    let mut cases = 0;
    let mut equal = 0;
    let mut errors_equal = 0;
    let mut bytes = 0;
    let mut failures = Vec::new();
    for (set, r) in &results {
        assert_eq!(r.cases, corpus.set_count(set, "cases"), "{set}: cases");
        eprintln!(
            "{set}: {} of {} equal ({} elk.out.json byte for byte, {} errors with elkjs's message)",
            r.layouts_equal + r.errors_equal,
            r.cases,
            r.layouts_equal,
            r.errors_equal
        );
        cases += r.cases;
        equal += r.layouts_equal + r.errors_equal;
        errors_equal += r.errors_equal;
        bytes += r.bytes;
        failures.extend(r.failures.iter().cloned());
    }
    eprintln!(
        "end to end (elk_js::layout, nothing loaded): {equal} of {cases} cases equal, {} layouts \
         ({bytes} bytes of elk.out.json) and {errors_equal} errors; {:.1} s",
        equal - errors_equal,
        start.elapsed().as_secs_f64()
    );
    for f in &failures {
        eprintln!("  {f}");
    }
    assert!(failures.is_empty(), "{} cases differ", failures.len());
    assert_eq!((cases, equal, errors_equal), (CASES, CASES, ERRORS));
}

/// The FlowCraft strategies the port does not have fail as unsupported, never with a layout:
/// polyline and spline edge routing (and with them their self-loop routers), checked here on a
/// small graph.
#[test]
fn what_is_not_ported_is_an_unsupported_error() {
    for routing in ["POLYLINE", "SPLINES"] {
        let graph = Json::parse(&format!(
            r#"{{"id":"root","layoutOptions":{{"elk.algorithm":"layered","elk.edgeRouting":"{routing}"}},
               "children":[{{"id":"a","width":10,"height":10}},{{"id":"b","width":10,"height":10}}],
               "edges":[{{"id":"e","sources":["a"],"targets":["b"]}}]}}"#
        ))
        .expect("JSON");
        let error = thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || elk_js::layout(&graph))
            .expect("a layout thread")
            .join()
            .expect("the layout thread")
            .expect_err("not ported");
        assert!(
            matches!(error, ElkError::Unsupported(_)),
            "{routing}: {error:?}"
        );
    }
}
