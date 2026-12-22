// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! Behavioral tests for ELK layered layout: DAGs, cycles, self-loops, partitions, edge labels,
//! directions, and both Brandes-Köpf and Network Simplex node placement strategies.

use kegla_elk::js::elk_js::layout;
use kegla_elk::trace::Json;

fn run(graph: &str) -> Json {
    let input = Json::parse(graph).expect("valid ELK input JSON");
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || layout(&input))
        .unwrap()
        .join()
        .unwrap()
        .expect("ELK layout succeeded")
}

fn rect(node: &Json) -> (f64, f64, f64, f64) {
    let num = |k| node.get(k).and_then(Json::as_f64).expect(k);
    (num("x"), num("y"), num("width"), num("height"))
}

fn overlaps(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

fn assert_valid_layout(result: &Json) {
    let w = result.get("width").and_then(Json::as_f64).unwrap_or(0.0);
    let h = result.get("height").and_then(Json::as_f64).unwrap_or(0.0);
    assert!(w > 0.0 && h > 0.0, "non-positive graph size: {w}x{h}");
    let nodes = result.get("children").and_then(Json::as_array).expect("children");
    let boxes: Vec<_> = nodes.iter().map(rect).collect();
    for i in 0..boxes.len() {
        for j in (i + 1)..boxes.len() {
            assert!(!overlaps(boxes[i], boxes[j]), "nodes {i} and {j} overlap: {:?} vs {:?}", boxes[i], boxes[j]);
        }
    }
    let edges = result.get("edges").and_then(Json::as_array).expect("edges");
    for edge in edges {
        let sections = edge.get("sections").and_then(Json::as_array).expect("edge sections");
        assert!(!sections.is_empty(), "edge missing routed section: {edge:?}");
    }
}

#[test]
fn lays_out_dag_in_down_and_right_directions() {
    for dir in ["DOWN", "RIGHT"] {
        for strategy in ["BRANDES_KOEPF", "NETWORK_SIMPLEX"] {
            let graph = format!(
                r#"{{
                    "id": "root",
                    "layoutOptions": {{
                        "elk.algorithm": "layered",
                        "elk.direction": "{dir}",
                        "elk.layered.nodePlacement.strategy": "{strategy}",
                        "elk.edgeRouting": "ORTHOGONAL"
                    }},
                    "children": [
                        {{"id": "n1", "width": 120, "height": 50}},
                        {{"id": "n2", "width": 120, "height": 50}},
                        {{"id": "n3", "width": 120, "height": 50}},
                        {{"id": "n4", "width": 120, "height": 50}}
                    ],
                    "edges": [
                        {{"id": "e1", "sources": ["n1"], "targets": ["n2"]}},
                        {{"id": "e2", "sources": ["n1"], "targets": ["n3"]}},
                        {{"id": "e3", "sources": ["n2"], "targets": ["n4"]}},
                        {{"id": "e4", "sources": ["n3"], "targets": ["n4"]}}
                    ]
                }}"#
            );
            assert_valid_layout(&run(&graph));
        }
    }
}

#[test]
fn handles_cycles_self_loops_partitions_and_edge_labels() {
    let graph = r#"{
        "id": "root",
        "layoutOptions": {
            "elk.algorithm": "layered",
            "elk.direction": "DOWN",
            "elk.partitioning.activate": "true",
            "elk.edgeRouting": "ORTHOGONAL"
        },
        "children": [
            {"id": "a", "width": 100, "height": 44, "layoutOptions": {"elk.partitioning.partition": "0"}},
            {"id": "b", "width": 100, "height": 44, "layoutOptions": {"elk.partitioning.partition": "1"}},
            {"id": "c", "width": 100, "height": 44, "layoutOptions": {"elk.partitioning.partition": "1"}}
        ],
        "edges": [
            {
                "id": "e1", "sources": ["a"], "targets": ["b"],
                "labels": [
                    {"text": "mid", "width": 30, "height": 14, "layoutOptions": {"elk.edgeLabels.placement": "CENTER"}},
                    {"text": "1", "width": 12, "height": 14, "layoutOptions": {"elk.edgeLabels.placement": "TAIL"}},
                    {"text": "0..*", "width": 24, "height": 14, "layoutOptions": {"elk.edgeLabels.placement": "HEAD"}}
                ]
            },
            {"id": "e2", "sources": ["b"], "targets": ["c"]},
            {"id": "e3", "sources": ["c"], "targets": ["a"]},
            {"id": "e4", "sources": ["b"], "targets": ["b"]}
        ]
    }"#;
    let out = run(graph);
    assert_valid_layout(&out);
    let nodes = out.get("children").and_then(Json::as_array).unwrap();
    let ay = rect(&nodes[0]).1;
    let by = rect(&nodes[1]).1;
    assert!(ay < by, "partition 0 should sit above partition 1: a.y={ay}, b.y={by}");
}
