// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `networksimplex` against the Java oracle (ELK 0.11.0 with GWT's float, hash-container and sort
//! behaviour), from the fixtures `tests/oracle/networksimplex/capture.sh` writes:
//!
//! - `fixtures/networksimplex/corpus.jsonl.zst`: every `NetworkSimplex.execute` and
//!   `NGraph.makeConnected` call of the oracle on the 2,908 corpus cases, with its graph, options
//!   and result (format in `tests/oracle/networksimplex/NsCapture.java`). Each call is replayed on
//!   a graph built from the record (or on the graph of the case's previous call, where the record
//!   says `"same"`) and must give the same layers, the same order of `graph.nodes`, the same root,
//!   and the same digest of the whole state a caller can see afterwards: every node's outgoing
//!   and incoming list in order, and every edge.
//! - `fixtures/networksimplex/random.json`: digests of 5,000 random acyclic graphs
//!   (`RandomGraphs.java`, whose generator is repeated here) after `isAcyclic`, `makeConnected` and
//!   one or two runs with random options.

mod support;

use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use kegla_elk::networksimplex::{NEdge, NEdgeId, NGraph, NNode, NNodeId, NetworkSimplex};
use kegla_elk::trace::Json;
use support::{arr_of, fixture, num_of, Fnv64};

/// The placer's auxiliary graphs reach about 5,800 nodes, and the algorithm recurses once per
/// node, as ELK does.
const STACK: usize = 256 << 20;

fn word(h: &mut Fnv64, v: i32) {
    h.word(u64::from(v as u32));
}

fn int(value: &Json) -> i32 {
    let v = value
        .as_f64()
        .unwrap_or_else(|| panic!("not a number: {value}"));
    assert!(
        v.fract() == 0.0 && v.abs() <= f64::from(i32::MAX),
        "not an int: {v}"
    );
    v as i32
}

fn ints(value: &Json) -> Vec<i32> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not an array: {value}"))
        .iter()
        .map(int)
        .collect()
}

fn workers() -> usize {
    thread::available_parallelism().map_or(4, |n| n.get())
}

// ------------------------------------------------------------------------------------------------
// The corpus calls

/// The canonical numbering of a graph as `NsCapture` defines it: nodes by position in
/// `graph.nodes`, edges by first appearance in their outgoing lists.
fn numbering(graph: &NGraph) -> (Vec<NNodeId>, Vec<NEdgeId>) {
    let nodes = graph.nodes.clone();
    let mut seen = vec![false; graph.edge_count()];
    let mut edges = Vec::new();
    for &n in &nodes {
        for &e in graph.node(n).outgoing_edges() {
            if !seen[e.0] {
                seen[e.0] = true;
                edges.push(e);
            }
        }
    }
    (nodes, edges)
}

/// Builds the graph of a record (`NsCapture.form`): nodes in order, edges by number, then the
/// incoming lists the record gives explicitly.
fn build(g: &Json) -> NGraph {
    let mut graph = NGraph::new();
    let n = int(g.get("n").expect("n")) as usize;
    let nodes: Vec<NNodeId> = (0..n).map(|_| NNode::of().create(&mut graph)).collect();
    let deg = ints(g.get("deg").expect("deg"));
    let t = ints(g.get("t").expect("t"));
    let w = g.get("w").and_then(Json::as_array).expect("w");
    let d = ints(g.get("d").expect("d"));
    assert_eq!(deg.len(), n, "deg");
    assert_eq!(deg.iter().sum::<i32>() as usize, t.len(), "deg sum");
    let mut edges = Vec::with_capacity(t.len());
    let mut source = 0usize;
    let mut left = deg.first().copied().unwrap_or(0);
    for i in 0..t.len() {
        while left == 0 {
            source += 1;
            left = deg[source];
        }
        left -= 1;
        let target = (source as i32 + t[i]) as usize;
        edges.push(
            NEdge::of()
                .weight(w[i].as_f64().expect("weight"))
                .delta(d[i])
                .source(nodes[source])
                .target(nodes[target])
                .create(&mut graph),
        );
    }
    if let Some(Json::Obj(lists)) = g.get("in") {
        for (node, list) in lists {
            let node = nodes[node.parse::<usize>().expect("node number")];
            let incoming = graph.node_mut(node).incoming_edges_mut();
            incoming.clear();
            for e in ints(list) {
                incoming.add(edges[e as usize]);
            }
        }
    }
    graph
}

/// `NsCapture.state`: the digest of the state after a call, nodes and edges numbered by the
/// input numbering, new ones numbered on in order of discovery.
fn state(graph: &NGraph, pre_nodes: &[NNodeId], pre_edges: &[NEdgeId], layers: bool) -> String {
    let mut node_no: Vec<Option<i32>> = vec![None; graph.node_count()];
    let mut edge_no: Vec<Option<i32>> = vec![None; graph.edge_count()];
    let mut next_node = 0;
    for &n in pre_nodes {
        node_no[n.0] = Some(next_node);
        next_node += 1;
    }
    let mut edges: Vec<NEdgeId> = pre_edges.to_vec();
    for (i, &e) in pre_edges.iter().enumerate() {
        edge_no[e.0] = Some(i as i32);
    }
    for &n in &graph.nodes {
        if node_no[n.0].is_none() {
            node_no[n.0] = Some(next_node);
            next_node += 1;
        }
    }
    for outgoing in [true, false] {
        for &n in &graph.nodes {
            let node = graph.node(n);
            let list = if outgoing {
                node.outgoing_edges()
            } else {
                node.incoming_edges()
            };
            for &e in list {
                if edge_no[e.0].is_none() {
                    edge_no[e.0] = Some(edges.len() as i32);
                    edges.push(e);
                }
            }
        }
    }
    let mut h = Fnv64::default();
    word(&mut h, graph.nodes.len() as i32);
    for &n in &graph.nodes {
        let node = graph.node(n);
        word(&mut h, node_no[n.0].expect("numbered"));
        if layers {
            word(&mut h, node.layer);
        }
        for list in [node.outgoing_edges(), node.incoming_edges()] {
            word(&mut h, list.len() as i32);
            for &e in list {
                word(&mut h, edge_no[e.0].expect("numbered"));
            }
        }
    }
    word(&mut h, edges.len() as i32);
    for &e in &edges {
        let edge = graph.edge(e);
        word(&mut h, node_no[edge.source.0].unwrap_or(-1));
        word(&mut h, node_no[edge.target.0].unwrap_or(-1));
        word(&mut h, edge.delta);
        h.word(edge.weight.to_bits());
    }
    h.hex()
}

/// Replays one recorded call on `graph`; `Err` names the first difference.
fn replay(call: &Json, graph: &mut NGraph) -> Result<(), String> {
    let (pre_nodes, pre_edges) = numbering(graph);
    let op = call.get("op").and_then(Json::as_str).expect("op");
    let mut root = None;
    match op {
        "ns" => {
            let iter = int(call.get("iter").expect("iter"));
            let balance = matches!(call.get("balance"), Some(Json::Bool(true)));
            let prev = match call.get("prev") {
                Some(Json::Null) | None => None,
                Some(p) => Some(ints(p)),
            };
            NetworkSimplex::for_graph(graph)
                .with_iteration_limit(iter)
                .with_previous_layering(prev)
                .with_balancing(balance)
                .execute();
        }
        "mc" => root = Some(graph.make_connected().is_some()),
        _ => panic!("op {op}"),
    }
    if let Some(expected) = call.get("layer") {
        let layers: Vec<i32> = graph.nodes.iter().map(|&n| graph.node(n).layer).collect();
        let expected = ints(expected);
        if layers != expected {
            let i = layers
                .iter()
                .zip(&expected)
                .position(|(a, b)| a != b)
                .unwrap_or(layers.len().min(expected.len()));
            return Err(format!(
                "{op}: layers differ first at node {i} of {}: {:?} instead of {:?}",
                expected.len(),
                layers.get(i),
                expected.get(i)
            ));
        }
    }
    if let Some(Json::Bool(expected)) = call.get("root") {
        if root != Some(*expected) {
            return Err(format!("{op}: root {root:?} instead of {expected}"));
        }
    }
    let mut position = vec![-1i32; graph.node_count()];
    for (i, n) in pre_nodes.iter().enumerate() {
        position[n.0] = i as i32;
    }
    let order: Vec<i32> = graph.nodes.iter().map(|n| position[n.0]).collect();
    let identity =
        order.len() == pre_nodes.len() && order.iter().enumerate().all(|(i, &p)| p == i as i32);
    let expected_order = call.get("order").map(ints);
    let order_ok = match &expected_order {
        Some(e) => *e == order,
        None => identity,
    };
    if !order_ok {
        return Err(format!(
            "{op}: graph.nodes in order {order:?} instead of {expected_order:?}"
        ));
    }
    let h = state(graph, &pre_nodes, &pre_edges, op == "ns");
    let expected_h = call.get("h").and_then(Json::as_str).expect("h");
    if h != expected_h {
        return Err(format!(
            "{op}: digest of the edge lists {h} instead of {expected_h}"
        ));
    }
    Ok(())
}

struct CaseResult {
    calls: usize,
    equal: usize,
    failure: Option<String>,
}

/// Replays the calls of one case in order; a call that differs or panics ends the case.
fn replay_case(case: &Json) -> CaseResult {
    let calls = case.get("calls").and_then(Json::as_array).expect("calls");
    assert!(case.get("throws").is_none(), "a captured call threw");
    let mut graph: Option<NGraph> = None;
    let mut equal = 0;
    for (i, call) in calls.iter().enumerate() {
        let g = call.get("g").expect("g");
        if g.as_str() != Some("same") {
            graph = Some(build(g));
        }
        let Some(current) = graph.as_mut() else {
            return CaseResult {
                calls: calls.len(),
                equal,
                failure: Some(format!("call {i}: \"same\" without a previous graph")),
            };
        };
        match catch_unwind(AssertUnwindSafe(|| replay(call, current))) {
            Ok(Ok(())) => equal += 1,
            Ok(Err(why)) => {
                return CaseResult {
                    calls: calls.len(),
                    equal,
                    failure: Some(format!("call {i}: {why}")),
                }
            }
            Err(panic) => {
                let why = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                    .unwrap_or_default();
                return CaseResult {
                    calls: calls.len(),
                    equal,
                    failure: Some(format!("call {i}: panicked: {why}")),
                };
            }
        }
    }
    CaseResult {
        calls: calls.len(),
        equal,
        failure: None,
    }
}

fn corpus_fixture() -> Vec<Json> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/networksimplex/corpus.jsonl.zst");
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    zstd::stream::read::Decoder::new(file)
        .expect("zstd stream")
        .read_to_string(&mut text)
        .expect("UTF-8 text");
    Json::parse_lines(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_corpus_call_equals_the_oracle() {
    let cases = corpus_fixture();
    assert_eq!(cases.len(), 2_908, "cases in the fixture");
    // the largest graphs first, so that no worker starts one last
    let size = |case: &Json| -> usize {
        case.get("calls")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|call| call.get("g")?.get("t")?.as_array().map(<[Json]>::len))
            .sum()
    };
    let mut schedule: Vec<usize> = (0..cases.len()).collect();
    schedule.sort_by_cached_key(|&i| std::cmp::Reverse(size(&cases[i])));
    let next = AtomicUsize::new(0);
    let results: Vec<(usize, CaseResult)> = thread::scope(|scope| {
        let handles: Vec<_> = (0..workers())
            .map(|_| {
                thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(scope, || {
                        let mut out = Vec::new();
                        loop {
                            let k = next.fetch_add(1, Ordering::Relaxed);
                            if k >= schedule.len() {
                                break out;
                            }
                            let i = schedule[k];
                            out.push((i, replay_case(&cases[i])));
                        }
                    })
                    .expect("worker thread")
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("worker"))
            .collect()
    });
    let calls: usize = results.iter().map(|(_, r)| r.calls).sum();
    let equal: usize = results.iter().map(|(_, r)| r.equal).sum();
    let mut failures: Vec<(usize, String)> = results
        .iter()
        .filter_map(|(i, r)| r.failure.clone().map(|f| (*i, f)))
        .collect();
    failures.sort_unstable_by_key(|(i, _)| *i);
    let ops = |op: &str| {
        cases
            .iter()
            .flat_map(|c| c.get("calls").and_then(Json::as_array).unwrap_or(&[]))
            .filter(|call| call.get("op").and_then(Json::as_str) == Some(op))
            .count()
    };
    eprintln!(
        "networksimplex corpus: {equal} of {calls} calls equal ({} execute, {} makeConnected) in {} cases",
        ops("ns"),
        ops("mc"),
        cases.len()
    );
    let report: Vec<String> = failures
        .iter()
        .take(20)
        .map(|(i, f)| {
            let id = cases[*i].get("id").and_then(Json::as_str).unwrap_or("?");
            format!("{id}: {f}")
        })
        .collect();
    assert!(
        failures.is_empty() && equal == calls,
        "{} cases differ:\n{}",
        failures.len(),
        report.join("\n")
    );
    assert_eq!(calls, 12_877, "calls in the fixture");
}

// ------------------------------------------------------------------------------------------------
// Random graphs: RandomGraphs.java, repeated

struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: i32) -> i32 {
        (self.next() % n as u64) as i32
    }

    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below(hi - lo + 1)
    }
}

const WEIGHTS: [f64; 12] = [
    0.0, 0.1, 1.0, 1.0, 1.0, 2.0, 4.0, 10000.0, 20000.0, 0.5, 1.5, 3.0,
];

fn weight(r: &mut SplitMix64) -> f64 {
    let k = r.below(14);
    if (k as usize) < WEIGHTS.len() {
        return WEIGHTS[k as usize];
    }
    if k == 12 {
        f64::from(r.below(1000)) / 7.0
    } else {
        f64::from(r.below(100)) / 10.0
    }
}

fn big_weight(r: &mut SplitMix64) -> f64 {
    match r.below(4) {
        0 => 1e9 + f64::from(r.below(1000)) / 7.0,
        1 => f64::from(r.below(1000)) / 3.0,
        2 => 0.1 * f64::from(r.below(30)),
        _ => 123456789.0 / f64::from(r.below(97) + 1),
    }
}

fn delta(r: &mut SplitMix64) -> i32 {
    match r.below(10) {
        0 => 0,
        6 => 2,
        7 => 3,
        8 => r.below(100),
        9 => r.below(500),
        _ => 1,
    }
}

/// `RandomGraphs.state`; nodes and edges by creation number, which is their arena index here.
fn random_state(h: &mut Fnv64, graph: &NGraph) {
    word(h, graph.nodes.len() as i32);
    for &n in &graph.nodes {
        let node = graph.node(n);
        word(h, n.0 as i32);
        word(h, node.layer);
        for list in [node.outgoing_edges(), node.incoming_edges()] {
            word(h, list.len() as i32);
            for &e in list {
                word(h, e.0 as i32);
            }
        }
    }
    word(h, graph.edge_count() as i32);
    for e in 0..graph.edge_count() {
        let edge = graph.edge(NEdgeId(e));
        word(h, edge.source.0 as i32);
        word(h, edge.target.0 as i32);
        word(h, edge.delta);
        h.word(edge.weight.to_bits());
    }
}

/// Draws the options and runs; false when the run panicked where Java throws.
fn random_run(r: &mut SplitMix64, graph: &mut NGraph) -> bool {
    let n = graph.nodes.len() as i32;
    let iter = match r.below(6) {
        1 => 28 * (f64::from(n).sqrt() as i32),
        2 => 7 * n,
        3 => r.below(3),
        4 => r.range(3, 30),
        _ => i32::MAX,
    };
    let balance = r.below(2) == 0;
    let mut prev = None;
    if r.below(4) == 0 {
        let len = r.below(2 * n + 2);
        prev = Some((0..len).map(|_| r.below(10)).collect());
    }
    catch_unwind(AssertUnwindSafe(|| {
        NetworkSimplex::for_graph(graph)
            .with_iteration_limit(iter)
            .with_previous_layering(prev)
            .with_balancing(balance)
            .execute();
    }))
    .is_ok()
}

/// `RandomGraphs.graph`: the digest of graph `k` of `seed`.
fn random_graph(seed: i64, k: i32) -> String {
    let mut r = SplitMix64((seed as u64) ^ (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let shape = r.below(8);
    let n = match shape {
        0 => r.range(1, 12),
        1 => r.range(13, 39),
        2 => r.range(40, 160),
        3 => r.range(2, 120),
        4 => r.range(2, 6),
        5 => r.range(2, 60),
        7 => r.range(5, 60),
        _ => r.range(2, 20),
    };
    let mut graph = NGraph::new();
    let nodes: Vec<NNodeId> = (0..n)
        .map(|i| NNode::of().id(i).create(&mut graph))
        .collect();
    let mut rank: Vec<i32> = (0..n).collect();
    for i in (1..n).rev() {
        let j = r.below(i + 1);
        rank.swap(i as usize, j as usize);
    }
    let comps = if shape == 5 { r.range(2, 6) } else { 1 };
    let mut members: Vec<Vec<i32>> = vec![Vec::new(); comps as usize];
    let mut comp = vec![0i32; n as usize];
    for i in 0..n {
        comp[i as usize] = if comps == 1 { 0 } else { r.below(comps) };
        members[comp[i as usize] as usize].push(i);
    }
    let mut pairs: Vec<(i32, i32)> = Vec::new();
    if n >= 2 {
        let m = match shape {
            2 => r.range(n - 1, 3 * n),
            3 => {
                for i in 1..n {
                    let p = r.below(i);
                    pairs.push((i, p));
                }
                r.below(n / 4 + 1)
            }
            4 => r.range(1, 40),
            6 => r.range(n, n * (n - 1) / 2 + n),
            7 => r.range(n, 3 * n),
            _ => r.below(3 * n),
        };
        for _ in 0..m {
            let a = r.below(n);
            let same = &members[comp[a as usize] as usize];
            if same.len() < 2 {
                continue;
            }
            let mut b = same[r.below(same.len() as i32 - 1) as usize];
            if b == a {
                b = same[same.len() - 1];
            }
            pairs.push((a, b));
        }
    }
    for (edge_count, &(p0, p1)) in pairs.iter().enumerate() {
        let s = if rank[p0 as usize] < rank[p1 as usize] {
            p0
        } else {
            p1
        };
        let t = if s == p0 { p1 } else { p0 };
        let w = if shape == 7 {
            big_weight(&mut r)
        } else {
            weight(&mut r)
        };
        let d = delta(&mut r);
        NEdge::of()
            .id(edge_count as i32)
            .weight(w)
            .delta(d)
            .source(nodes[s as usize])
            .target(nodes[t as usize])
            .create(&mut graph);
    }
    let mut h = Fnv64::default();
    word(&mut h, i32::from(graph.is_acyclic()));
    let root = graph.make_connected();
    word(&mut h, i32::from(root.is_some()));
    let mut ok = random_run(&mut r, &mut graph);
    word(&mut h, i32::from(ok));
    random_state(&mut h, &graph);
    if ok && r.below(6) == 0 {
        for e in 0..graph.edge_count() {
            if r.below(3) == 0 {
                graph.edge_mut(NEdgeId(e)).weight = if shape == 7 {
                    big_weight(&mut r)
                } else {
                    weight(&mut r)
                };
            }
        }
        ok = random_run(&mut r, &mut graph);
        word(&mut h, i32::from(ok));
        random_state(&mut h, &graph);
    }
    h.hex()
}

#[test]
fn random_graphs_equal_the_oracle() {
    let f = fixture("networksimplex/random.json");
    let seed = num_of(&f, "seed") as i64;
    let digests: Vec<String> = arr_of(&f, "digests")
        .iter()
        .map(|d| d.as_str().expect("digest").to_owned())
        .collect();
    assert_eq!(digests.len(), num_of(&f, "count") as usize);
    let next = AtomicUsize::new(0);
    let mut differ: Vec<usize> = thread::scope(|scope| {
        let handles: Vec<_> = (0..workers())
            .map(|_| {
                thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(scope, || {
                        let mut out = Vec::new();
                        loop {
                            let k = next.fetch_add(1, Ordering::Relaxed);
                            if k >= digests.len() {
                                break out;
                            }
                            let got = catch_unwind(|| random_graph(seed, k as i32))
                                .unwrap_or_else(|_| "panicked".into());
                            if got != digests[k] {
                                out.push(k);
                            }
                        }
                    })
                    .expect("worker thread")
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("worker"))
            .collect()
    });
    differ.sort_unstable();
    eprintln!(
        "networksimplex random: {} of {} graphs equal (seed {seed})",
        digests.len() - differ.len(),
        digests.len()
    );
    assert!(
        differ.is_empty(),
        "{} graphs differ, first: {:?}",
        differ.len(),
        &differ[..differ.len().min(20)]
    );
    assert_eq!(digests.len(), 5_000);
}
