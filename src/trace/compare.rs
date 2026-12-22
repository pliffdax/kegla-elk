// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! Comparison with the reference corpus, by the rules of
//! `crates/kegla-flow/tests/golden/elk/README.md`: values parsed as JSON, numbers equal as IEEE
//! doubles, arrays element by element, object keys in order, elkjs's `$H` keys ignored on both
//! sides; the trace first, event by event, then the result.

use std::fmt;

use super::json::Json;

/// The key elkjs adds to objects it hashed (GWT's identity hash counter). The corpus has it
/// removed already; it is skipped wherever it appears.
pub const IGNORED_KEY: &str = "$H";

/// How two values differ at the first place they differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DifferenceKind {
    /// Same type, different number, string or boolean.
    Value,
    /// Different JSON types.
    Type,
    /// The expected object has a key the actual one lacks.
    MissingKey,
    /// The actual object has a key the expected one lacks.
    ExtraKey,
    /// Both objects have the key, at different positions.
    KeyOrder,
    /// The arrays agree up to the shorter length.
    ArrayLength,
}

/// The first differing field of two JSON values, in document order.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldDifference {
    /// Path from the compared value, as `$.graph.layers[2].nodes[0].pos[1]`.
    pub path: String,
    pub kind: DifferenceKind,
    /// Short renderings of the two sides at `path` (for keys, the key names; for arrays, the
    /// lengths).
    pub expected: String,
    pub actual: String,
}

impl fmt::Display for FieldDifference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            DifferenceKind::Value => "value",
            DifferenceKind::Type => "type",
            DifferenceKind::MissingKey => "missing key",
            DifferenceKind::ExtraKey => "extra key",
            DifferenceKind::KeyOrder => "key order",
            DifferenceKind::ArrayLength => "array length",
        };
        write!(
            f,
            "{}: {what}: expected {}, got {}",
            self.path, self.expected, self.actual
        )
    }
}

/// The first field where `actual` differs from `expected`, or `None` when they are equal under
/// the corpus rules.
pub fn first_difference(expected: &Json, actual: &Json) -> Option<FieldDifference> {
    let mut path = String::from("$");
    diff(expected, actual, &mut path)
}

fn diff(expected: &Json, actual: &Json, path: &mut String) -> Option<FieldDifference> {
    let at = |path: &String, kind, e: String, a: String| {
        Some(FieldDifference {
            path: path.clone(),
            kind,
            expected: e,
            actual: a,
        })
    };
    match (expected, actual) {
        (Json::Null, Json::Null) => None,
        (Json::Bool(e), Json::Bool(a)) if e == a => None,
        // IEEE equality: -0 equals 0 (JSON.stringify writes both as 0), NaN equals nothing.
        #[allow(clippy::float_cmp)]
        (Json::Num(e), Json::Num(a)) if e == a => None,
        (Json::Str(e), Json::Str(a)) if e == a => None,
        (Json::Bool(_), Json::Bool(_))
        | (Json::Num(_), Json::Num(_))
        | (Json::Str(_), Json::Str(_)) => at(
            path,
            DifferenceKind::Value,
            expected.to_string(),
            actual.to_string(),
        ),
        (Json::Arr(e), Json::Arr(a)) => {
            for (i, (ei, ai)) in e.iter().zip(a).enumerate() {
                let len = path.len();
                path.push_str(&format!("[{i}]"));
                if let Some(d) = diff(ei, ai, path) {
                    return Some(d);
                }
                path.truncate(len);
            }
            if e.len() != a.len() {
                return at(
                    path,
                    DifferenceKind::ArrayLength,
                    format!("{} items", e.len()),
                    format!("{} items", a.len()),
                );
            }
            None
        }
        (Json::Obj(e), Json::Obj(a)) => {
            let e: Vec<&(String, Json)> = e.iter().filter(|(k, _)| k != IGNORED_KEY).collect();
            let a: Vec<&(String, Json)> = a.iter().filter(|(k, _)| k != IGNORED_KEY).collect();
            for i in 0..e.len().max(a.len()) {
                match (e.get(i), a.get(i)) {
                    (Some((ek, ev)), Some((ak, av))) if ek == ak => {
                        let len = path.len();
                        push_key(path, ek);
                        if let Some(d) = diff(ev, av, path) {
                            return Some(d);
                        }
                        path.truncate(len);
                    }
                    (Some((ek, _)), Some((ak, _))) => {
                        let kind = if !a.iter().any(|(k, _)| k == ek) {
                            DifferenceKind::MissingKey
                        } else if !e.iter().any(|(k, _)| k == ak) {
                            DifferenceKind::ExtraKey
                        } else {
                            DifferenceKind::KeyOrder
                        };
                        return at(
                            path,
                            kind,
                            format!("{ek:?} at position {i}"),
                            format!("{ak:?}"),
                        );
                    }
                    (Some((ek, _)), None) => {
                        return at(
                            path,
                            DifferenceKind::MissingKey,
                            format!("{ek:?} at position {i}"),
                            "end of object".into(),
                        );
                    }
                    (None, Some((ak, _))) => {
                        return at(
                            path,
                            DifferenceKind::ExtraKey,
                            "end of object".into(),
                            format!("{ak:?} at position {i}"),
                        );
                    }
                    (None, None) => unreachable!(),
                }
            }
            None
        }
        _ => at(
            path,
            DifferenceKind::Type,
            expected.type_name().into(),
            actual.type_name().into(),
        ),
    }
}

fn push_key(path: &mut String, key: &str) {
    let plain = key
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if plain {
        path.push('.');
        path.push_str(key);
    } else {
        path.push_str(&format!("[{key:?}]"));
    }
}

/// What differs at the first differing trace event.
#[derive(Clone, Debug, PartialEq)]
pub enum TraceDifferenceKind {
    /// Both traces have the event, and it differs in this field.
    Field(FieldDifference),
    /// The expected trace has the event; the actual one ends before it.
    MissingEvent,
    /// The actual trace has an event the expected one does not.
    ExtraEvent,
}

/// The first event where two traces differ, with the processor slot it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceDifference {
    /// 0-based index of the event (line) in the trace.
    pub event: usize,
    /// 0-based connected component: the number of `slot: -1` events before and at `event`, minus 1,
    /// counted in the expected trace (in the actual one for an extra event).
    pub component: usize,
    /// The event's processor slot (`-1` is the imported graph), from the expected event when it
    /// exists.
    pub slot: Option<i64>,
    /// The Java class of the processor that ran just before the event.
    pub processor: Option<String>,
    pub kind: TraceDifferenceKind,
}

impl fmt::Display for TraceDifference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "event {} (component {}, slot ",
            self.event, self.component
        )?;
        match self.slot {
            Some(slot) => write!(f, "{slot}")?,
            None => f.write_str("?")?,
        }
        if let Some(p) = &self.processor {
            write!(f, ", after {}", p.rsplit('.').next().unwrap_or(p))?;
        }
        f.write_str("): ")?;
        match &self.kind {
            TraceDifferenceKind::Field(d) => write!(f, "{d}"),
            TraceDifferenceKind::MissingEvent => f.write_str("missing in the actual trace"),
            TraceDifferenceKind::ExtraEvent => f.write_str("not in the expected trace"),
        }
    }
}

fn event_slot(event: &Json) -> Option<i64> {
    let slot = event.get("slot")?.as_f64()?;
    (slot.fract() == 0.0).then_some(slot as i64)
}

fn event_processor(event: &Json) -> Option<String> {
    event.get("processor")?.as_str().map(str::to_owned)
}

fn component_of(events: &[Json], index: usize) -> usize {
    events[..=index]
        .iter()
        .filter(|e| event_slot(e) == Some(-1))
        .count()
        .saturating_sub(1)
}

/// The first event where `actual` differs from `expected`, or `None` when the traces are equal.
pub fn first_trace_difference(expected: &[Json], actual: &[Json]) -> Option<TraceDifference> {
    for (i, (e, a)) in expected.iter().zip(actual).enumerate() {
        if let Some(d) = first_difference(e, a) {
            return Some(TraceDifference {
                event: i,
                component: component_of(expected, i),
                slot: event_slot(e),
                processor: event_processor(e),
                kind: TraceDifferenceKind::Field(d),
            });
        }
    }
    let n = expected.len().min(actual.len());
    if expected.len() > n {
        let e = &expected[n];
        return Some(TraceDifference {
            event: n,
            component: component_of(expected, n),
            slot: event_slot(e),
            processor: event_processor(e),
            kind: TraceDifferenceKind::MissingEvent,
        });
    }
    if actual.len() > n {
        let a = &actual[n];
        return Some(TraceDifference {
            event: n,
            component: component_of(actual, n),
            slot: event_slot(a),
            processor: event_processor(a),
            kind: TraceDifferenceKind::ExtraEvent,
        });
    }
    None
}

/// How a layout ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The graph `elk.layout` returned (`elk.out.json`).
    Layout(Json),
    /// `elk.layout` threw, with this message (`elk.err`).
    Error(String),
}

/// One layout: its outcome and its per-processor trace (`elk.trace.jsonl`, one value per line).
#[derive(Clone, Debug, PartialEq)]
pub struct CaseRun {
    pub outcome: Outcome,
    pub trace: Vec<Json>,
}

/// The first way a run differs from the recorded one.
#[derive(Clone, Debug, PartialEq)]
pub enum CaseDifference {
    /// The traces differ (compared first: the processor slot says which processor went wrong).
    Trace(TraceDifference),
    /// One side threw and the other returned a graph.
    Status {
        expected_error: bool,
        actual_error: bool,
    },
    /// Both returned a graph, and the graphs differ.
    Output(FieldDifference),
    /// Both threw, with different messages.
    ErrorMessage { expected: String, actual: String },
}

impl fmt::Display for CaseDifference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = |error: bool| if error { "an error" } else { "a layout" };
        match self {
            CaseDifference::Trace(d) => write!(f, "trace: {d}"),
            CaseDifference::Status {
                expected_error,
                actual_error,
            } => {
                write!(
                    f,
                    "outcome: expected {}, got {}",
                    side(*expected_error),
                    side(*actual_error)
                )
            }
            CaseDifference::Output(d) => write!(f, "elk.out.json: {d}"),
            CaseDifference::ErrorMessage { expected, actual } => {
                write!(f, "elk.err: expected {expected:?}, got {actual:?}")
            }
        }
    }
}

/// Compares a run with the recording: the trace event by event, then the outcome, then the
/// returned graph or the error message.
pub fn compare_case(expected: &CaseRun, actual: &CaseRun) -> Option<CaseDifference> {
    if let Some(d) = first_trace_difference(&expected.trace, &actual.trace) {
        return Some(CaseDifference::Trace(d));
    }
    compare_outcomes(expected, actual)
}

fn compare_outcomes(expected: &CaseRun, actual: &CaseRun) -> Option<CaseDifference> {
    match (&expected.outcome, &actual.outcome) {
        (Outcome::Layout(e), Outcome::Layout(a)) => {
            first_difference(e, a).map(CaseDifference::Output)
        }
        (Outcome::Error(e), Outcome::Error(a)) if e == a => None,
        (Outcome::Error(e), Outcome::Error(a)) => Some(CaseDifference::ErrorMessage {
            expected: e.clone(),
            actual: a.clone(),
        }),
        (e, a) => Some(CaseDifference::Status {
            expected_error: matches!(e, Outcome::Error(_)),
            actual_error: matches!(a, Outcome::Error(_)),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(text: &str) -> Json {
        Json::parse(text).unwrap()
    }

    #[test]
    fn equal_values_ignore_h_keys_and_signed_zero() {
        assert_eq!(
            first_difference(&j(r#"{"$H":1,"a":[0,1]}"#), &j(r#"{"a":[-0,1.0],"$H":7}"#)),
            None
        );
    }

    #[test]
    fn reports_the_first_field_in_document_order() {
        let d = first_difference(
            &j(r#"{"a":{"b":[1,2,3]},"c":1}"#),
            &j(r#"{"a":{"b":[1,2.5,4]},"c":2}"#),
        )
        .unwrap();
        assert_eq!(d.path, "$.a.b[1]");
        assert_eq!(d.kind, DifferenceKind::Value);
        assert_eq!((d.expected.as_str(), d.actual.as_str()), ("2.0", "2.5"));
    }

    #[test]
    fn numbers_compare_exactly() {
        let d = first_difference(&j("[334.8]"), &j("[334.8000030517578]")).unwrap();
        assert_eq!(d.path, "$[0]");
    }

    #[test]
    fn key_kinds() {
        let kind = |e: &str, a: &str| first_difference(&j(e), &j(a)).unwrap().kind;
        assert_eq!(
            kind(r#"{"a":1,"b":2}"#, r#"{"b":2,"a":1}"#),
            DifferenceKind::KeyOrder
        );
        assert_eq!(
            kind(r#"{"a":1,"b":2}"#, r#"{"a":1}"#),
            DifferenceKind::MissingKey
        );
        assert_eq!(
            kind(r#"{"a":1}"#, r#"{"a":1,"x y":2}"#),
            DifferenceKind::ExtraKey
        );
        assert_eq!(
            kind(r#"{"a":1,"b":2}"#, r#"{"a":1,"c":2}"#),
            DifferenceKind::MissingKey
        );
        assert_eq!(kind("[1,2]", "[1]"), DifferenceKind::ArrayLength);
        assert_eq!(kind("[1]", r#"["1"]"#), DifferenceKind::Type);
        let d = first_difference(&j(r#"{"x y":{"k":1}}"#), &j(r#"{"x y":{"k":2}}"#)).unwrap();
        assert_eq!(d.path, r#"$["x y"].k"#);
    }

    #[test]
    fn trace_reports_slot_processor_and_component() {
        let expected = vec![
            j(r#"{"slot":-1,"processor":null,"graph":{"v":0}}"#),
            j(r#"{"slot":0,"processor":"a.b.First","graph":{"v":1}}"#),
            j(r#"{"slot":-1,"processor":null,"graph":{"v":0}}"#),
            j(r#"{"slot":0,"processor":"a.b.First","graph":{"v":1}}"#),
        ];
        let mut actual = expected.clone();
        actual[3] = j(r#"{"slot":0,"processor":"a.b.First","graph":{"v":2}}"#);
        let d = first_trace_difference(&expected, &actual).unwrap();
        assert_eq!((d.event, d.component, d.slot), (3, 1, Some(0)));
        assert_eq!(d.processor.as_deref(), Some("a.b.First"));
        assert_eq!(
            d.to_string(),
            "event 3 (component 1, slot 0, after First): $.graph.v: value: expected 1.0, got 2.0"
        );
        let d = first_trace_difference(&expected, &actual[..2]).unwrap();
        assert_eq!(
            (d.event, d.slot, d.kind),
            (2, Some(-1), TraceDifferenceKind::MissingEvent)
        );
        let d = first_trace_difference(&expected[..1], &expected).unwrap();
        assert_eq!(d.kind, TraceDifferenceKind::ExtraEvent);
    }

    #[test]
    fn case_order_is_trace_then_outcome() {
        let trace = vec![j(r#"{"slot":-1,"processor":null,"graph":{}}"#)];
        let ok = CaseRun {
            outcome: Outcome::Layout(j(r#"{"x":1}"#)),
            trace: trace.clone(),
        };
        let err = CaseRun {
            outcome: Outcome::Error("boom".into()),
            trace: trace.clone(),
        };
        assert_eq!(compare_case(&ok, &ok), None);
        assert!(matches!(
            compare_case(&ok, &err),
            Some(CaseDifference::Status {
                expected_error: false,
                actual_error: true
            })
        ));
        let other = CaseRun {
            outcome: Outcome::Error("bang".into()),
            trace: vec![],
        };
        assert!(matches!(
            compare_case(&err, &other),
            Some(CaseDifference::Trace(_))
        ));
        let other = CaseRun { trace, ..other };
        assert!(matches!(
            compare_case(&err, &other),
            Some(CaseDifference::ErrorMessage { .. })
        ));
    }

    #[test]
    fn a_missing_last_event_is_a_difference_for_a_failed_layout_too() {
        let event = |slot: i64, v: i64| {
            j(&format!(
                r#"{{"slot":{slot},"processor":{},"graph":{{"v":{v}}}}}"#,
                if slot < 0 {
                    "null".to_owned()
                } else {
                    "\"a.b.P\"".to_owned()
                }
            ))
        };
        let expected = CaseRun {
            outcome: Outcome::Error("boom".into()),
            trace: vec![event(-1, 0), event(0, 1), event(1, 2)],
        };
        let run = |trace: Vec<Json>| CaseRun {
            outcome: Outcome::Error("boom".into()),
            trace,
        };
        assert_eq!(compare_case(&expected, &run(expected.trace.clone())), None);
        assert!(matches!(
            compare_case(&expected, &run(vec![event(-1, 0), event(0, 1)])),
            Some(CaseDifference::Trace(_))
        ));
        assert!(matches!(
            compare_case(
                &expected,
                &run(vec![event(-1, 0), event(0, 1), event(1, 9)])
            ),
            Some(CaseDifference::Trace(_))
        ));
    }
}
