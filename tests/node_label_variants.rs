// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! Opt-in: the port end to end on graphs with node labels, which no corpus graph has (node
//! labels give node margins above 0, which every processor from `InnermostNodeMarginCalculator`
//! on reads: the self-loop and end label processors, both node placers, the layer sizes and the
//! edge router). With `KEGLA_ELK_NODE_LABEL_CASES` (the `NNNNN.in.json` inputs
//! `tests/oracle/node-label-variants.py` writes) and `KEGLA_ELK_NODE_LABEL_RECORDED` (what
//! `docs/evidence/flow/elk-corpus/record.mjs` records for them with elkjs 0.11.1:
//! `NNNNN.trace.jsonl` and `NNNNN.out.json` or `NNNNN.out.err`) set, every case is laid out
//! twice: traced, with every processor of every component for real and nothing loaded, each
//! event compared with elkjs's, ids included; and through `elk_js::layout` with no observer,
//! its result compared with `NNNNN.out.json` byte for byte (or its error with `NNNNN.out.err`).
//! Without the variables the test does nothing: the recordings are not part of the repository.

mod support;

use std::thread;

use kegla_elk::error::ElkError;
use kegla_elk::js::elk_js;
use kegla_elk::trace::Json;
use support::stub::{split_components, ComponentReport, Stub};

const INNERMOST_NODE_MARGIN_CALCULATOR: &str =
    "org.eclipse.elk.alg.layered.intermediate.InnermostNodeMarginCalculator";
const BK_NODE_PLACER: &str = "org.eclipse.elk.alg.layered.p4nodes.bk.BKNodePlacer";
const NETWORK_SIMPLEX_PLACER: &str = "org.eclipse.elk.alg.layered.p4nodes.NetworkSimplexPlacer";
const ORTHOGONAL_EDGE_ROUTER: &str = "org.eclipse.elk.alg.layered.p5edges.OrthogonalEdgeRouter";

/// The node margins above 0 that `InnermostNodeMarginCalculator` recorded in a trace.
fn nonzero_margins(trace: &[Json]) -> usize {
    let mut count = 0;
    for event in trace {
        if event.get("processor").and_then(Json::as_str) != Some(INNERMOST_NODE_MARGIN_CALCULATOR) {
            continue;
        }
        let graph = event.get("graph").expect("a graph");
        for layer in graph
            .get("layers")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
        {
            for node in layer
                .get("nodes")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
            {
                let margin = node
                    .get("margin")
                    .and_then(Json::as_array)
                    .expect("a margin");
                if margin.iter().any(|m| m.as_f64() != Some(0.0)) {
                    count += 1;
                }
            }
        }
    }
    count
}

/// Why the result is not the recorded one, or `None`.
fn result_problem(
    result: &Result<Json, ElkError>,
    output: Option<&str>,
    error: Option<&str>,
) -> Option<String> {
    match (result, output, error) {
        (Ok(a), Some(o), None) => {
            let text = a.to_js_string();
            (text != o).then(|| {
                let at = text
                    .bytes()
                    .zip(o.bytes())
                    .position(|(x, y)| x != y)
                    .unwrap_or(text.len().min(o.len()));
                format!("out.json differs at byte {at}")
            })
        }
        (Err(e), None, Some(m)) if e.is_elkjs_error() && e.message() == m => None,
        (r, o, _) => Some(format!(
            "recorded a layout: {}, port: {:?}",
            o.is_some(),
            r.as_ref().err()
        )),
    }
}

#[test]
fn node_label_variants_end_to_end() {
    let (Ok(cases), Ok(recorded)) = (
        std::env::var("KEGLA_ELK_NODE_LABEL_CASES"),
        std::env::var("KEGLA_ELK_NODE_LABEL_RECORDED"),
    ) else {
        return;
    };
    let mut stems: Vec<String> = std::fs::read_dir(&recorded)
        .expect("the recorded directory")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter_map(|n| n.strip_suffix(".trace.jsonl").map(str::to_owned))
        .collect();
    stems.sort();
    assert!(!stems.is_empty(), "no recorded traces in {recorded}");

    let mut differing = Vec::new();
    let mut events = 0;
    let mut margins = 0;
    let mut layouts = 0;
    let mut errors = 0;
    let mut by_class = [
        (BK_NODE_PLACER, 0),
        (NETWORK_SIMPLEX_PLACER, 0),
        (ORTHOGONAL_EDGE_ROUTER, 0),
    ];
    for stem in &stems {
        let read = |path: String| std::fs::read_to_string(path);
        let input =
            Json::parse(&read(format!("{cases}/{stem}.in.json")).expect("an input")).expect("JSON");
        let trace =
            Json::parse_lines(&read(format!("{recorded}/{stem}.trace.jsonl")).expect("a trace"))
                .expect("JSON lines");
        let error = read(format!("{recorded}/{stem}.out.err")).ok();
        let output = read(format!("{recorded}/{stem}.out.json")).ok();
        margins += nonzero_margins(&trace);
        let components = split_components(&trace);

        let (traced, reports, plain) = {
            let trace = trace.clone();
            let error = error.clone();
            thread::Builder::new()
                .stack_size(256 << 20)
                .spawn(move || {
                    let mut stub = Stub::new(&trace, error).real_everything();
                    let traced = elk_js::layout_with_observer(&input, &mut stub);
                    let plain = elk_js::layout(&input);
                    (traced, stub.reports, plain)
                })
                .expect("a layout thread")
                .join()
                .expect("the layout thread")
        };

        let mut problem = (reports.len() != components.len()).then(|| {
            format!(
                "{} components laid out, {} recorded",
                reports.len(),
                components.len()
            )
        });
        for (c, r) in reports.iter().enumerate() {
            let ComponentReport { real, loads, .. } = r;
            let recorded_slots = components.get(c).map_or(0, |e| e.len() - 1);
            if (!loads.is_empty() || real.len() != recorded_slots) && problem.is_none() {
                problem = Some(format!(
                    "component {c}: {} of {recorded_slots} events computed for real",
                    real.len()
                ));
            }
            for (s, d) in real {
                events += 1;
                let class = components[c][s + 1].get("processor").and_then(Json::as_str);
                for (k, n) in &mut by_class {
                    if class == Some(*k) {
                        *n += 1;
                    }
                }
                if problem.is_none() {
                    problem = d
                        .as_ref()
                        .map(|d| format!("component {c} slot {s} ({}): {d}", class.unwrap_or("?")));
                }
            }
        }
        let problem = problem
            .or_else(|| {
                result_problem(&traced, output.as_deref(), error.as_deref())
                    .map(|p| format!("traced: {p}"))
            })
            .or_else(|| {
                result_problem(&plain, output.as_deref(), error.as_deref())
                    .map(|p| format!("elk_js::layout: {p}"))
            });
        match problem {
            Some(p) => differing.push(format!("{stem}: {p}")),
            None if output.is_some() => layouts += 1,
            None => errors += 1,
        }
    }
    eprintln!(
        "node label variants: {} of {} cases equal end to end (every event computed for real, \
         ids included, and elk_js::layout's result byte for byte: {layouts} layouts, {errors} \
         errors with elkjs's message); {events} real events, {} of BKNodePlacer, {} of \
         NetworkSimplexPlacer, {} of OrthogonalEdgeRouter; {margins} recorded node margins above 0",
        stems.len() - differing.len(),
        stems.len(),
        by_class[0].1,
        by_class[1].1,
        by_class[2].1,
    );
    assert!(margins > 0, "the variants have margins above 0");
    assert!(differing.is_empty(), "{differing:#?}");
}
