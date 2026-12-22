// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The port on the whole reference corpus (`crates/kegla-flow/tests/golden/elk`): the five
//! option sets and the FlowCraft-built graphs. Every case of every archive is read and checked
//! against `manifest.json` and `index.json`, and laid out by the port with the layout phases it
//! does not have stood in for by recorded graph states (`support::stub`), loaded by element id
//! (trace format 2); nothing is taken from the recorded output. Slice S1's acceptance, per case:
//!
//! 1. the trace event at slot -1 of every component (the imported, configured, split graph,
//!    element ids included) equals the recorded one;
//! 2. with the phases stubbed by the recorded final state, the result equals `elk.out.json` (or
//!    the error equals `elk.err`);
//! 3. the processors the assembler lists equal the recorded processor sequence of every
//!    component (a prefix of it where elkjs threw).
//!
//! The graph transformer runs for real at the first slot and, on the recorded state before it,
//! at the last; both events are compared too, and every loaded state must dump as recorded. A
//! second run per case loads the state recorded after every processor that does not run (the
//! mode later slices use: processors up to slot N for real, recorded states after), which must
//! give the same result. Mutations of real traces must be reported at the event, slot and field
//! that were changed, and a trace that ends one event early is a difference in every case.
//!
//! The traced acceptance (`run_traced`): every processor of every component runs for real, from
//! the input, with the components' shared random generator as the port leaves it (no recorded
//! state, no generator state from outside), the last graph transformer and the export included,
//! and each event must equal the recording, element ids included; the result is the port's own
//! and must equal `elk.out.json` (or `elk.err`). A layout elkjs throws in must throw in the same
//! processor with elkjs's message. Every recorded event of every processor must have been
//! computed for real: no case, component or processor is exempt. `tests/end_to_end.rs` checks the
//! public entry point without an observer.
//! Layouts run on threads with deep stacks, since the network simplex recurses once per node.

mod support;

use std::collections::BTreeMap;
use std::thread;

use kegla_elk::error::ElkError;
use kegla_elk::js::elk_js;
use kegla_elk::trace::{
    compare_case, first_difference, first_trace_difference, CaseDifference, CaseRun,
    DifferenceKind, Json, Outcome, TraceDifferenceKind,
};
use support::corpus::{Case, Corpus, ARCHIVES};
use support::stub::{split_components, Stub};

/// Changes the first number found in document order under `value`, returning its path in the
/// comparer's notation.
fn bump_first_number(value: &mut Json, path: &mut String) -> bool {
    match value {
        Json::Num(n) => {
            *n = f64::from_bits(n.to_bits() + 1); // one ulp
            true
        }
        Json::Arr(items) => {
            for (i, item) in items.iter_mut().enumerate() {
                let len = path.len();
                path.push_str(&format!("[{i}]"));
                if bump_first_number(item, path) {
                    return true;
                }
                path.truncate(len);
            }
            false
        }
        Json::Obj(members) => {
            for (k, v) in members.iter_mut() {
                let len = path.len();
                path.push('.');
                path.push_str(k);
                if bump_first_number(v, path) {
                    return true;
                }
                path.truncate(len);
            }
            false
        }
        _ => false,
    }
}

/// Changes the first element id found in document order under `value` (format 2: every node,
/// port, edge and label has a string `id`), returning its path.
fn change_first_id(value: &mut Json, path: &mut String) -> bool {
    match value {
        Json::Arr(items) => {
            for (i, item) in items.iter_mut().enumerate() {
                let len = path.len();
                path.push_str(&format!("[{i}]"));
                if change_first_id(item, path) {
                    return true;
                }
                path.truncate(len);
            }
            false
        }
        Json::Obj(members) => {
            for (k, v) in members.iter_mut() {
                let len = path.len();
                path.push('.');
                path.push_str(k);
                if k == "id" {
                    if let Json::Str(s) = v {
                        s.push('~');
                        return true;
                    }
                }
                if change_first_id(v, path) {
                    return true;
                }
                path.truncate(len);
            }
            false
        }
        _ => false,
    }
}

/// Checks the shape of a trace: runs of events per component, each starting at slot -1 with no
/// processor, slots counting up by one, a processor named after every other slot, and an id on
/// every node, port, edge and label, unique per kind within the event.
fn check_trace_shape(id: &str, trace: &[Json]) -> (usize, usize) {
    let mut components = 0;
    let mut ids = 0;
    let mut expected_slot = 0i64;
    for (i, event) in trace.iter().enumerate() {
        let slot = event
            .get("slot")
            .and_then(Json::as_f64)
            .unwrap_or_else(|| panic!("{id} event {i}: slot")) as i64;
        let processor = event
            .get("processor")
            .unwrap_or_else(|| panic!("{id} event {i}: processor"));
        let graph = event
            .get("graph")
            .unwrap_or_else(|| panic!("{id} event {i}: graph"));
        if slot == -1 {
            assert_eq!(processor, &Json::Null, "{id} event {i}");
            components += 1;
            expected_slot = 0;
        } else {
            assert!(components > 0, "{id}: trace does not start at slot -1");
            assert_eq!(slot, expected_slot, "{id} event {i}: slot");
            assert!(
                processor
                    .as_str()
                    .is_some_and(|p| p.starts_with("org.eclipse.elk.")),
                "{id} event {i}: {processor}"
            );
            expected_slot += 1;
        }
        ids += check_ids(id, i, graph);
    }
    (components, ids)
}

/// Every element of an event's graph has a string id, unique among the elements of its kind;
/// every incoming edge id names an edge of the event. Returns the number of ids.
fn check_ids(case: &str, event: usize, graph: &Json) -> usize {
    let mut seen: [std::collections::BTreeSet<&str>; 4] = Default::default();
    let mut incoming: Vec<&str> = Vec::new();
    let id_of = |e: &Json| -> String {
        e.get("id")
            .and_then(Json::as_str)
            .unwrap_or_else(|| panic!("{case} event {event}: an element without an id: {e}"))
            .to_owned()
    };
    let mut all: [Vec<String>; 4] = Default::default();
    let labels = |list: &Json, all: &mut [Vec<String>; 4]| {
        for l in list.as_array().expect("labels") {
            all[3].push(id_of(l));
        }
    };
    let groups = std::iter::once(graph.get("layerless").expect("layerless")).chain(
        graph
            .get("layers")
            .and_then(Json::as_array)
            .expect("layers")
            .iter()
            .map(|l| l.get("nodes").expect("nodes")),
    );
    for nodes in groups {
        for n in nodes.as_array().expect("nodes") {
            all[0].push(id_of(n));
            labels(n.get("labels").expect("labels"), &mut all);
            for p in n.get("ports").and_then(Json::as_array).expect("ports") {
                all[1].push(id_of(p));
                labels(p.get("labels").expect("labels"), &mut all);
                for i in p.get("in").and_then(Json::as_array).expect("in") {
                    incoming.push(i.as_str().expect("an incoming edge id"));
                }
                for o in p.get("out").and_then(Json::as_array).expect("out") {
                    all[2].push(id_of(o));
                    labels(o.get("labels").expect("labels"), &mut all);
                }
            }
        }
    }
    let mut count = 0;
    for (kind, ids) in all.iter().enumerate() {
        for id in ids {
            assert!(
                seen[kind].insert(id.as_str()),
                "{case} event {event}: id {id} twice"
            );
            count += 1;
        }
    }
    for i in incoming {
        assert!(
            seen[2].contains(i),
            "{case} event {event}: incoming edge {i} is no edge of the event"
        );
    }
    count
}

/// How many failures a tally keeps: 8, or `KEGLA_ELK_FAILURES`.
fn max_failures() -> usize {
    std::env::var("KEGLA_ELK_FAILURES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8)
}

/// Counts of one acceptance point: cases passing, cases checked, and the first failures.
#[derive(Default, Debug)]
struct Tally {
    pass: usize,
    total: usize,
    failures: Vec<String>,
}

impl Tally {
    fn record(&mut self, id: &str, problem: Option<String>) {
        self.total += 1;
        match problem {
            None => self.pass += 1,
            Some(p) => {
                if self.failures.len() < max_failures() {
                    self.failures.push(format!("{id}: {p}"));
                }
            }
        }
    }

    fn add(&mut self, other: &Tally) {
        self.pass += other.pass;
        self.total += other.total;
        for f in &other.failures {
            if self.failures.len() < max_failures() {
                self.failures.push(f.clone());
            }
        }
    }
}

#[derive(Default, Debug)]
struct SetReport {
    cases: usize,
    ok: usize,
    errors: usize,
    recorded: usize,
    events: usize,
    components: usize,
    ids: usize,
    mutations: usize,
    slot_minus_one: Tally,
    output: Tally,
    sequence: Tally,
    first_transformer: Tally,
    last_transformer: Tally,
    load: Tally,
    every_state_output: Tally,
    every_state_loads: Tally,
    paired: usize,
    made: usize,
    every_state_paired: usize,
    every_state_made: usize,
    every_state_load_events: usize,
    trace_end_checks: usize,
    traced: TracedReport,
}

/// The traced acceptance, from the run with every processor of every component for real.
#[derive(Default, Debug)]
struct TracedReport {
    /// 1. Every recorded event computed for real (no state loaded in any component) and equal to
    /// the recording, ids included, and the result equal: per case.
    traced: Tally,
    /// The same per component (events only).
    components: usize,
    components_equal: usize,
    /// The cases of `traced` that differ, with their first difference.
    differing: Vec<(String, String)>,
    /// Components that drew from the random generator: the first component, later ones.
    first_component_draws: usize,
    later_component_draws: usize,
    /// Real events compared, by processor class.
    events_by_class: BTreeMap<String, usize>,
    /// Recorded events, by processor class: every one must have been computed for real.
    recorded_by_class: BTreeMap<String, usize>,
    /// Real events after which the random generator's state had changed, by processor class.
    draws_by_class: BTreeMap<String, usize>,
    /// 2. The layouts elkjs throws in: the processor elkjs threw in ran for real and the port's
    /// error is elkjs's.
    failed_for_real: Tally,
    /// The layouts whose last recorded event the Java oracle without the out-of-range
    /// specification does not compute (it throws there): that event was computed for real.
    oob_last_event: Tally,
    /// The layouts elkjs completes although its crossing minimization reads out of range (the
    /// plain Java oracle throws `ArrayIndexOutOfBoundsException`): result and events.
    oob_completed: Tally,
    /// `flowcraft-oob` `hubs/class/9/16`, whose edge router reaches `HyperEdgeSegmentSplitter`
    /// line 124: the router ran for real and every event and the result are equal.
    line_124: Tally,
    /// `class` `gen/values/13`: its first component's router draws from the shared generator, and
    /// every event of its three components and its result are equal.
    router_draws: Tally,
    /// 3. The result, the port's own: per case.
    output: Tally,
}

impl TracedReport {
    fn add(&mut self, other: &TracedReport) {
        for (mine, theirs) in [
            (&mut self.traced, &other.traced),
            (&mut self.failed_for_real, &other.failed_for_real),
            (&mut self.oob_last_event, &other.oob_last_event),
            (&mut self.oob_completed, &other.oob_completed),
            (&mut self.line_124, &other.line_124),
            (&mut self.router_draws, &other.router_draws),
            (&mut self.output, &other.output),
        ] {
            mine.add(theirs);
        }
        self.components += other.components;
        self.components_equal += other.components_equal;
        self.differing.extend(other.differing.iter().cloned());
        self.first_component_draws += other.first_component_draws;
        self.later_component_draws += other.later_component_draws;
        for (mine, theirs) in [
            (&mut self.events_by_class, &other.events_by_class),
            (&mut self.recorded_by_class, &other.recorded_by_class),
            (&mut self.draws_by_class, &other.draws_by_class),
        ] {
            for (k, v) in theirs {
                *mine.entry(k.clone()).or_default() += v;
            }
        }
    }
}

/// The corpus's processor events (every trace event but the 7,543 at slot -1), each of which the
/// traced run computes for real.
const PROCESSOR_EVENTS: usize = 208_301;
const ORTHOGONAL_EDGE_ROUTER: &str = "org.eclipse.elk.alg.layered.p5edges.OrthogonalEdgeRouter";

/// `class` `gen/values/13` has three components, and the first one's `OrthogonalEdgeRouter`
/// draws from the generator the components share (`HyperEdgeCycleDetector`), so its third
/// component's crossing minimization starts from the state the router left. (S2 to S7a, with
/// the router loaded, had to pin it.)
const ROUTER_DRAWS_FOR_A_LATER_COMPONENT: &str = "class gen/values/13";

/// The `flowcraft-oob` case whose edge router reaches `HyperEdgeSegmentSplitter` line 124 (a
/// dependency skipped because its target alone was already chosen for splitting), three times
/// (`docs/evidence/flow/elk-oob/README.md`, section 8).
const LINE_124_CASE: &str = "flowcraft/hubs/class/9/16";

/// `index.json`'s verdict of the Java oracle without the out-of-range specification: the field
/// `java_oracle` of the archives of 2026-11-30, `java_oracle_plain` of `flowcraft-oob`.
fn plain_oracle_field<'a>(case: &'a Case, field: &str) -> Option<&'a str> {
    ["java_oracle", "java_oracle_plain"].iter().find_map(|k| {
        case.index
            .get(k)
            .and_then(|j| j.get(field))
            .and_then(Json::as_str)
    })
}

/// Whether the plain Java oracle's trace ends exactly one event before elkjs's in a layout that
/// throws: elkjs's last event is computed from reads past an array (the 21 generated cases of
/// the corpus README, and the FlowCraft-built ones of the same kind).
fn last_event_from_out_of_range_reads(case: &Case) -> bool {
    if case.status() != "error" {
        return false;
    }
    let Some(trace) = plain_oracle_field(case, "trace") else {
        return false;
    };
    let counts: Vec<i64> = trace
        .strip_prefix("event count ")
        .map(|s| s.split(" vs ").filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_default();
    counts.len() == 2 && counts[0] == counts[1] + 1
}

/// Whether elkjs completes the layout while the plain Java oracle throws
/// `ArrayIndexOutOfBoundsException` (crossing minimization reading out of range).
fn completed_despite_out_of_range_reads(case: &Case) -> bool {
    case.status() == "ok"
        && plain_oracle_field(case, "output").is_some_and(|o| {
            o.starts_with("only Java threw: java.lang.ArrayIndexOutOfBoundsException")
        })
}

/// The traced run: every processor of every component for real, nothing loaded, each event
/// compared with the recording, ids included, and the port's own result compared.
fn run_traced(set: &str, case: &Case, expected: &CaseRun, report: &mut TracedReport) {
    let id = case.id.as_str();
    let mut stub = Stub::new(&expected.trace, recorded_error(expected)).real_everything();
    let result = elk_js::layout_with_observer(&case.input, &mut stub);
    let conflicts = stub.conflicts();
    assert!(conflicts.is_empty(), "{id}: id conflicts {conflicts:?}");

    let components = split_components(&expected.trace);
    for recorded in &components {
        for e in &recorded[1..] {
            let class = e.get("processor").and_then(Json::as_str).unwrap_or("?");
            *report
                .recorded_by_class
                .entry(class.to_owned())
                .or_default() += 1;
        }
    }
    let mut problem = None;
    if stub.reports.len() != components.len() {
        problem = Some(format!(
            "{} components laid out, {} recorded",
            stub.reports.len(),
            components.len()
        ));
    }
    let mut failed_for_real = false;
    let mut last_event_real = false;
    for (c, r) in stub.reports.iter().enumerate() {
        report.components += 1;
        failed_for_real |= r.failed_for_real;
        let Some(recorded) = components.get(c) else {
            continue;
        };
        let mut first_difference = r
            .slot_minus_one
            .as_ref()
            .or(r.sequence.as_ref())
            .map(|d| format!("component {c}: {d}"));
        if (!r.loads.is_empty() || r.last_transformer.is_some()) && first_difference.is_none() {
            first_difference = Some(format!("component {c}: a state was loaded"));
        }
        let slots: Vec<usize> = r.real.iter().map(|(s, _)| *s).collect();
        if slots != (0..recorded.len() - 1).collect::<Vec<_>>() && first_difference.is_none() {
            first_difference = Some(format!(
                "component {c}: {} of {} recorded events computed for real",
                slots.len(),
                recorded.len() - 1
            ));
        }
        for (s, d) in &r.real {
            let class = recorded[s + 1]
                .get("processor")
                .and_then(Json::as_str)
                .unwrap_or("?");
            *report.events_by_class.entry(class.to_owned()).or_default() += 1;
            if first_difference.is_none() {
                first_difference = d
                    .as_ref()
                    .map(|d| format!("component {c} slot {s} ({class}): {d}"));
            }
            if c + 1 == components.len() && s + 1 == recorded.len() - 1 {
                last_event_real = true;
            }
        }
        for s in &r.random_draws {
            let class = recorded[s + 1]
                .get("processor")
                .and_then(Json::as_str)
                .unwrap_or("?");
            *report.draws_by_class.entry(class.to_owned()).or_default() += 1;
        }
        if !r.random_draws.is_empty() {
            if c == 0 {
                report.first_component_draws += 1;
            } else {
                report.later_component_draws += 1;
            }
        }
        match first_difference {
            None => report.components_equal += 1,
            Some(d) => {
                problem.get_or_insert(d);
            }
        }
    }
    let output = output_problem(expected, &result);
    let problem = problem.or_else(|| output.clone());
    if let Some(d) = &problem {
        report.differing.push((format!("{set} {id}"), d.clone()));
    }
    report.traced.record(id, problem.clone());
    report.output.record(id, output);
    if case.status() == "error" {
        let p = if failed_for_real {
            problem.clone()
        } else {
            Some("the processor elkjs threw in did not run for real".to_owned())
        };
        report.failed_for_real.record(id, p);
    }
    if last_event_from_out_of_range_reads(case) {
        let p = if last_event_real {
            problem.clone()
        } else {
            Some("the last recorded event was not computed for real".to_owned())
        };
        report.oob_last_event.record(id, p);
    }
    if completed_despite_out_of_range_reads(case) {
        report.oob_completed.record(id, problem.clone());
    }
    let ran_router = |c: usize, s: usize| {
        components[c][s + 1].get("processor").and_then(Json::as_str) == Some(ORTHOGONAL_EDGE_ROUTER)
    };
    if set == "flowcraft-oob" && id == LINE_124_CASE {
        let routed = stub
            .reports
            .iter()
            .enumerate()
            .any(|(c, r)| r.real.iter().any(|(s, _)| ran_router(c, *s)));
        let p = if routed {
            problem.clone()
        } else {
            Some("the edge router did not run for real".to_owned())
        };
        report.line_124.record(id, p);
    }
    if format!("{set} {id}") == ROUTER_DRAWS_FOR_A_LATER_COMPONENT {
        let drew = stub
            .reports
            .first()
            .is_some_and(|r| r.random_draws.iter().any(|&s| ran_router(0, s)));
        let p = if drew && stub.reports.len() == 3 {
            problem.clone()
        } else {
            Some(format!(
                "the first component's router drew: {drew}; {} components",
                stub.reports.len()
            ))
        };
        report.router_draws.record(id, p);
    }
}

fn run_set(corpus: &Corpus, set: &str) -> SetReport {
    corpus.verify_archive(&format!("{set}.tar.zst"));
    corpus.verify_archive(&format!("{set}.trace.tar.zst"));
    let cases = corpus.read_set(set);
    let mut report = SetReport {
        cases: cases.len(),
        ..SetReport::default()
    };
    let by_id: BTreeMap<&str, usize> = cases
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    let mut seen = vec![false; cases.len()];

    let traces = corpus.for_each_trace(set, |id, text| {
        let &i = by_id
            .get(id)
            .unwrap_or_else(|| panic!("{set}: trace for unknown case {id}"));
        assert!(!seen[i], "{id}: two traces");
        seen[i] = true;
        let case = &cases[i];
        let trace =
            Json::parse_lines(&text).unwrap_or_else(|e| panic!("{id} elk.trace.jsonl: {e}"));
        assert_eq!(trace.len(), case.events(), "{id}: events in index.json");
        report.events += trace.len();
        let (components, ids) = check_trace_shape(id, &trace);
        report.components += components;
        report.ids += ids;

        let count = |key: &str| {
            case.input
                .get(key)
                .and_then(Json::as_array)
                .map_or(0, <[Json]>::len)
        };
        assert_eq!(
            count("children") as f64,
            case.index.get("nodes").and_then(Json::as_f64).unwrap(),
            "{id}: nodes"
        );
        assert_eq!(
            count("edges") as f64,
            case.index.get("edges").and_then(Json::as_f64).unwrap(),
            "{id}: edges"
        );
        match case.status() {
            "ok" => report.ok += 1,
            "error" => report.errors += 1,
            s => panic!("{id}: status {s}"),
        }
        if case.index.get("source").and_then(Json::as_str) == Some("recorded") {
            report.recorded += 1;
        }
        if id.starts_with("pick/") {
            let seed = case
                .index
                .get("seed")
                .and_then(Json::as_f64)
                .unwrap_or_else(|| panic!("{id}: a pick without its seed"));
            assert!(
                id.starts_with(&format!("pick/{seed}/")),
                "{id}: seed {seed} not in the case path"
            );
        }

        let expected = case.expected(trace);
        run_port(case, &expected, &mut report);
        run_every_state(case, &expected, &mut report);
        run_traced(set, case, &expected, &mut report.traced);
        check_trace_end(case, &expected);
        report.trace_end_checks += 1;
        if i % 10 == 0 {
            check_mutations(case, &expected);
            report.mutations += 1;
        }
    });
    assert_eq!(traces, cases.len(), "{set}: one trace per case");
    assert!(seen.iter().all(|s| *s), "{set}: a case without a trace");
    report
}

/// On the recorded traces, in every case: a run that stops one event early, or whose last event
/// differs, is a difference (no case is exempt, since S4 computed the events elkjs computes from
/// out-of-range reads), and so is another error message.
fn check_trace_end(case: &Case, expected: &CaseRun) {
    let id = case.id.as_str();
    assert_eq!(compare_case(expected, expected), None, "{id}");
    let truncated = CaseRun {
        outcome: expected.outcome.clone(),
        trace: expected.trace[..expected.trace.len() - 1].to_vec(),
    };
    assert!(
        matches!(
            compare_case(expected, &truncated),
            Some(CaseDifference::Trace(_))
        ),
        "{id}: a missing last event is a difference"
    );
    let mut changed = expected.clone();
    let last = changed.trace.len() - 1;
    changed.trace[last] = Json::Null;
    assert!(
        matches!(
            compare_case(expected, &changed),
            Some(CaseDifference::Trace(_))
        ),
        "{id}: another last event is a difference"
    );
    if let Outcome::Error(_) = expected.outcome {
        let other_error = CaseRun {
            outcome: Outcome::Error("another message".into()),
            trace: expected.trace.clone(),
        };
        assert!(
            matches!(
                compare_case(expected, &other_error),
                Some(CaseDifference::ErrorMessage { .. })
            ),
            "{id}: the message is compared"
        );
    }
}

fn recorded_error(expected: &CaseRun) -> Option<String> {
    match &expected.outcome {
        Outcome::Error(m) => Some(m.clone()),
        Outcome::Layout(_) => None,
    }
}

/// The result against `elk.out.json` or `elk.err`.
fn output_problem(expected: &CaseRun, result: &Result<Json, ElkError>) -> Option<String> {
    match (&expected.outcome, result) {
        (Outcome::Layout(e), Ok(a)) => first_difference(e, a).map(|d| format!("elk.out.json: {d}")),
        (Outcome::Error(e), Err(a)) => {
            if a.is_elkjs_error() && &a.message() == e {
                None
            } else {
                Some(format!("error {:?}, recorded {e:?}", a.message()))
            }
        }
        (Outcome::Layout(_), Err(a)) => Some(format!("error {:?}, recorded a layout", a.message())),
        (Outcome::Error(e), Ok(_)) => Some(format!("a layout, recorded the error {e:?}")),
    }
}

/// The port with slice S1's stub, against acceptance points 1 to 3.
fn run_port(case: &Case, expected: &CaseRun, report: &mut SetReport) {
    let id = case.id.as_str();
    let mut stub = Stub::new(&expected.trace, recorded_error(expected));
    let result = elk_js::layout_with_observer(&case.input, &mut stub);
    let conflicts = stub.conflicts();
    assert!(conflicts.is_empty(), "{id}: id conflicts {conflicts:?}");

    let recorded_components = split_components(&expected.trace).len();
    let mut slot_problem = None;
    let mut sequence_problem = None;
    if stub.reports.len() != recorded_components {
        slot_problem = Some(format!(
            "{} components laid out, {recorded_components} recorded",
            stub.reports.len()
        ));
    }
    for (c, r) in stub.reports.iter().enumerate() {
        if slot_problem.is_none() {
            slot_problem = r
                .slot_minus_one
                .as_ref()
                .map(|d| format!("component {c}: {d}"));
        }
        if sequence_problem.is_none() {
            sequence_problem = r.sequence.as_ref().map(|d| format!("component {c}: {d}"));
        }
        for (s, d) in &r.real {
            report.first_transformer.record(
                id,
                d.as_ref().map(|d| format!("component {c} slot {s}: {d}")),
            );
        }
        if let Some(d) = &r.last_transformer {
            report
                .last_transformer
                .record(id, d.as_ref().map(|d| format!("component {c}: {d}")));
        }
        for (s, d) in &r.loads {
            report.load.record(
                id,
                d.as_ref().map(|d| format!("component {c} slot {s}: {d}")),
            );
        }
        report.paired += r.paired;
        report.made += r.made;
    }
    report.slot_minus_one.record(id, slot_problem);
    report.sequence.record(id, sequence_problem);
    report.output.record(id, output_problem(expected, &result));
}

/// The mode later slices use, on every case: the processors up to slot 0 for real where slot 0 is
/// the graph transformer, and the state recorded after every other processor loaded in its
/// place. Every loaded state must dump as recorded, and the result must not change.
fn run_every_state(case: &Case, expected: &CaseRun, report: &mut SetReport) {
    let id = case.id.as_str();
    let first = expected
        .trace
        .get(1)
        .and_then(|e| e.get("processor"))
        .and_then(Json::as_str);
    let mut stub = Stub::new(&expected.trace, recorded_error(expected)).load_every_state();
    if first == Some("org.eclipse.elk.alg.layered.intermediate.GraphTransformer") {
        stub = stub.real_through(0);
    }
    let result = elk_js::layout_with_observer(&case.input, &mut stub);
    let conflicts = stub.conflicts();
    assert!(conflicts.is_empty(), "{id}: id conflicts {conflicts:?}");
    let mut load_problem = None;
    for (c, r) in stub.reports.iter().enumerate() {
        report.every_state_load_events += r.loads.len();
        for (s, d) in &r.loads {
            if load_problem.is_none() {
                load_problem = d.as_ref().map(|d| format!("component {c} slot {s}: {d}"));
            }
        }
        report.every_state_paired += r.paired;
        report.every_state_made += r.made;
    }
    report.every_state_loads.record(id, load_problem);
    report
        .every_state_output
        .record(id, output_problem(expected, &result));
}

/// The comparer must find a one-ulp change and a changed element id at their event, slot and
/// field, a missing last event, and a key-order change in the output, and must ignore `$H`.
fn check_mutations(case: &Case, expected: &CaseRun) {
    let id = case.id.as_str();
    let trace = &expected.trace;
    let k = trace.len() / 2;
    let slot_k = trace[k]
        .get("slot")
        .and_then(Json::as_f64)
        .map(|s| s as i64);
    type Mutation = fn(&mut Json, &mut String) -> bool;
    let mutations: [(&str, Mutation); 2] = [
        ("one ulp", bump_first_number),
        ("element id", change_first_id),
    ];
    for (what, mutate) in mutations {
        let mut mutated = trace.clone();
        let mut path = String::from("$.graph");
        let Json::Obj(members) = &mut mutated[k] else {
            panic!("{id}: event is not an object")
        };
        let graph = &mut members
            .iter_mut()
            .find(|(key, _)| key == "graph")
            .expect("graph")
            .1;
        if !mutate(graph, &mut path) {
            assert_eq!(what, "element id", "{id}: no number in event {k}");
            continue; // a graph without elements
        }
        let d = first_trace_difference(trace, &mutated).expect("a mutation is a difference");
        assert_eq!((d.event, d.slot), (k, slot_k), "{id}: {what}");
        let TraceDifferenceKind::Field(field) = &d.kind else {
            panic!("{id}: {what}: {d}")
        };
        assert_eq!(
            (field.path.as_str(), field.kind),
            (path.as_str(), DifferenceKind::Value),
            "{id}: {what}: {d}"
        );
    }

    let d = first_trace_difference(trace, &trace[..trace.len() - 1]).expect("missing event");
    assert_eq!(
        (d.event, d.kind),
        (trace.len() - 1, TraceDifferenceKind::MissingEvent),
        "{id}"
    );

    if let Outcome::Layout(out) = &case.outcome {
        let Json::Obj(members) = out else {
            panic!("{id}: output is not an object")
        };
        let mut swapped = members.clone();
        swapped.swap(0, 1);
        let d = first_difference(out, &Json::Obj(swapped)).expect("key order");
        assert_eq!(
            (d.path.as_str(), d.kind),
            ("$", DifferenceKind::KeyOrder),
            "{id}"
        );
        let mut with_h = members.clone();
        with_h.insert(1, ("$H".into(), Json::Num(42.0)));
        assert_eq!(
            first_difference(out, &Json::Obj(with_h)),
            None,
            "{id}: $H must be ignored"
        );
    }
}

fn line(name: &str, t: &Tally) -> String {
    format!("{name}: {} of {}", t.pass, t.total)
}

/// The stack of a thread that lays out: the network simplex recurses once per node, as ELK does
/// (`tests/networksimplex.rs`).
const STACK: usize = 256 << 20;

#[test]
fn the_whole_corpus_traced() {
    let corpus = Corpus::open();
    let reports: Vec<(&str, SetReport)> = thread::scope(|s| {
        let handles: Vec<_> = ARCHIVES
            .iter()
            .map(|&set| {
                let worker = thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(s, || run_set(&corpus, set))
                    .expect("set worker");
                (set, worker)
            })
            .collect();
        handles
            .into_iter()
            .map(|(set, h)| (set, h.join().expect("set worker")))
            .collect()
    });

    let mut total = SetReport::default();
    for (set, r) in &reports {
        assert_eq!(r.cases, corpus.set_count(set, "cases"), "{set}: cases");
        assert_eq!(r.ok, corpus.set_count(set, "ok"), "{set}: ok");
        assert_eq!(r.errors, corpus.set_count(set, "error"), "{set}: error");
        if !set.starts_with("flowcraft") {
            assert_eq!(
                r.recorded,
                corpus.set_count(set, "recorded"),
                "{set}: recorded"
            );
        }
        assert_eq!(r.events, corpus.set_count(set, "events"), "{set}: events");
        eprintln!(
            "{set}: {} cases ({} ok, {} error), {} events, {} components, {} element ids; {}; {}; {}; {}; {}; {}; every state loaded: {}, {}",
            r.cases,
            r.ok,
            r.errors,
            r.events,
            r.components,
            r.ids,
            line("slot -1", &r.slot_minus_one),
            line("output", &r.output),
            line("sequence", &r.sequence),
            line("first transformer", &r.first_transformer),
            line("last transformer", &r.last_transformer),
            line("loads", &r.load),
            line("loads", &r.every_state_loads),
            line("output", &r.every_state_output),
        );
        eprintln!(
            "{set}: traced: {}; {}",
            line(
                "every event real and equal, and the result",
                &r.traced.traced
            ),
            line("result", &r.traced.output),
        );
        total.cases += r.cases;
        total.events += r.events;
        total.components += r.components;
        total.ids += r.ids;
        total.mutations += r.mutations;
        total.trace_end_checks += r.trace_end_checks;
        total.paired += r.paired;
        total.made += r.made;
        total.every_state_paired += r.every_state_paired;
        total.every_state_made += r.every_state_made;
        total.every_state_load_events += r.every_state_load_events;
        total.slot_minus_one.add(&r.slot_minus_one);
        total.output.add(&r.output);
        total.sequence.add(&r.sequence);
        total.first_transformer.add(&r.first_transformer);
        total.last_transformer.add(&r.last_transformer);
        total.load.add(&r.load);
        total.every_state_loads.add(&r.every_state_loads);
        total.every_state_output.add(&r.every_state_output);
        total.traced.add(&r.traced);
    }
    eprintln!(
        "all: {} cases, {} events, {} components, {} element ids; {}; {}; {}; {}; {}; {} ({} elements paired by id, {} made from recorded ids, 0 matched by the recorded output); every state loaded: {} cases, {} states ({} elements paired by id, {} made from recorded ids), {}; {} mutation checks; {} trace end checks (no case exempt)",
        total.cases,
        total.events,
        total.components,
        total.ids,
        line("1. slot -1", &total.slot_minus_one),
        line("2. output", &total.output),
        line("3. sequence", &total.sequence),
        line("first transformer", &total.first_transformer),
        line("last transformer", &total.last_transformer),
        line("loads", &total.load),
        total.paired,
        total.made,
        line("loads", &total.every_state_loads),
        total.every_state_load_events,
        total.every_state_paired,
        total.every_state_made,
        line("output", &total.every_state_output),
        total.mutations,
        total.trace_end_checks,
    );
    for (name, t) in [
        ("slot -1", &total.slot_minus_one),
        ("output", &total.output),
        ("sequence", &total.sequence),
        ("first transformer", &total.first_transformer),
        ("last transformer", &total.last_transformer),
        ("loads", &total.load),
        ("every state: loads", &total.every_state_loads),
        ("every state: output", &total.every_state_output),
    ] {
        for f in &t.failures {
            eprintln!("  {name}: {f}");
        }
    }

    let t = &total.traced;
    eprintln!(
        "traced: 1. {}, {} of {} components ({} components drew from the random generator: {} first components, {} later ones); \
         2. {}; {}; {}; 3. {}; {}; {}",
        line("every recorded event computed for real and equal, ids included, nothing loaded, and the result equal", &t.traced),
        t.components_equal,
        t.components,
        t.first_component_draws + t.later_component_draws,
        t.first_component_draws,
        t.later_component_draws,
        line("layouts elkjs throws in: the port throws in the same processor, for real, with elkjs's message", &t.failed_for_real),
        line("last event computed from out-of-range reads, computed for real and equal", &t.oob_last_event),
        line("completed despite out-of-range reads", &t.oob_completed),
        line("result", &t.output),
        line("HyperEdgeSegmentSplitter line 124 (flowcraft-oob flowcraft/hubs/class/9/16)", &t.line_124),
        line("class gen/values/13 (the router draws for a later component)", &t.router_draws),
    );
    let real_events: usize = t.events_by_class.values().sum();
    eprintln!(
        "traced: {real_events} real events compared, by processor: {:?}",
        t.events_by_class
    );
    eprintln!(
        "traced: events that drew from the random generator, by processor: {:?}",
        t.draws_by_class
    );
    for (case, d) in &t.differing {
        eprintln!("  traced differs: {case}: {d}");
    }
    for (name, tally) in [
        ("traced", &t.traced),
        ("failed for real", &t.failed_for_real),
        ("out-of-range last event", &t.oob_last_event),
        ("completed despite out-of-range reads", &t.oob_completed),
        ("line 124", &t.line_124),
        ("router draws", &t.router_draws),
        ("result", &t.output),
    ] {
        for f in &tally.failures {
            eprintln!("  {name}: {f}");
        }
    }

    for tally in [
        &total.slot_minus_one,
        &total.output,
        &total.sequence,
        &total.first_transformer,
        &total.last_transformer,
        &total.load,
        &total.every_state_loads,
        &total.every_state_output,
        &t.traced,
        &t.failed_for_real,
        &t.oob_last_event,
        &t.oob_completed,
        &t.line_124,
        &t.router_draws,
        &t.output,
    ] {
        assert_eq!(tally.pass, tally.total, "{tally:?}");
    }
    assert!(t.differing.is_empty(), "no case differs: {:?}", t.differing);
    for (set, r) in &reports {
        assert_eq!(
            (r.traced.traced.pass, r.traced.traced.total),
            (r.cases, r.cases),
            "{set}: every case traced end to end"
        );
    }
    assert_eq!(t.traced.total, total.cases);
    assert_eq!(t.components_equal, total.components);
    assert_eq!(t.components, total.components);
    assert_eq!(
        t.events_by_class, t.recorded_by_class,
        "every recorded event of every processor was computed for real"
    );
    assert_eq!(real_events, PROCESSOR_EVENTS);
    assert_eq!(real_events + total.components, total.events);
    let errors: usize = reports.iter().map(|(_, r)| r.errors).sum();
    assert_eq!(t.failed_for_real.total, errors);
    assert_eq!((t.line_124.total, t.router_draws.total), (1, 1));
    assert!(t.oob_last_event.total > 0 && t.oob_completed.total > 0);
    assert_eq!(total.slot_minus_one.total, total.cases);
    assert_eq!(total.output.total, total.cases);
    assert_eq!(total.sequence.total, total.cases);
    assert_eq!(total.every_state_output.total, total.cases);
}
