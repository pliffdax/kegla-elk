// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! A layout observer for the corpus tests: it lets the port import, configure and split the
//! graph and assemble its processors, runs processors for real and compares each event with the
//! recording (ids included), and in place of the processors it does not run loads recorded graph
//! states into the port's graph, so that the export path (combining components, the layout
//! transferrer, the JSON export) runs on the recorded layout. Loading is a harness feature: it
//! checks the loader, the trace dump and the export on their own (slice S1's acceptance in
//! `tests/corpus.rs`); no acceptance of a ported processor depends on it.
//!
//! Which processors run for real: by default (slice S1) the graph transformer at slot 0;
//! [`Stub::real_through`] every slot up to `n`; [`Stub::real_everything`] every processor of
//! every component, the last graph transformer included, with nothing loaded, so the result is
//! the port's own (the traced acceptance). A processor elkjs threw in that lies among them runs
//! for real too, so that the layout fails with the port's own error; elsewhere the stub raises
//! elkjs's recorded error where elkjs threw. The last processor, when it is the graph transformer,
//! runs for real on the loaded state. Every other processor is skipped; the state recorded after
//! the last one before that final transformer is loaded, or, with [`Stub::load_every_state`], the
//! state recorded after each skipped processor.
//!
//! The components of a layout share one random generator, which crossing minimization and the
//! edge router draw from; a skipped processor that draws leaves the next component's generator
//! in another state than elkjs's, so only [`Stub::real_everything`] reproduces every component
//! of every layout.
//!
//! Loading pairs elements by their trace ids (trace format 2, `docs/evidence/flow/elk-port/
//! trace/README.md`): every recorded node, port, edge and label is the element of the port's
//! graph with the same id, or, for an id of an element a processor made (`@<slot>.<k>`), a new
//! element given that id. Nothing is taken from the recorded output.

use std::collections::{BTreeMap, BTreeSet};

use kegla_elk::alg::layered::elk_layered::LayoutObserver;
use kegla_elk::alg::layered::graph::{
    EdgeId, GraphId, LGraphArena, LabelId, NodeId, NodeType, PortId,
};
use kegla_elk::alg::layered::intermediate::intermediate_processor_strategy::{
    IntermediateProcessorStrategy, ProcessorKind,
};
use kegla_elk::alg::layered::options::internal_properties as InternalProperties;
use kegla_elk::alg::layered::options::layered_options as LayeredOptions;
use kegla_elk::core::math::kvector::KVector;
use kegla_elk::core::math::spacing::Spacing;
use kegla_elk::core::options::port_side::PortSide;
use kegla_elk::error::ElkError;
use kegla_elk::graph::elk_graph::ElkGraph;
use kegla_elk::java::util::{JavaEnum, Random};
use kegla_elk::trace::dump::{trace_event, TraceId};
use kegla_elk::trace::{first_difference, Json};

/// What happened to one component.
#[derive(Debug, Default, Clone)]
pub struct ComponentReport {
    /// The slot -1 event, compared with the recorded one: `None` if equal.
    pub slot_minus_one: Option<String>,
    /// The assembled processor classes against the recorded ones (a prefix for a component
    /// where elkjs threw): `None` if equal.
    pub sequence: Option<String>,
    /// The events after the processors that ran for real before any state was loaded, by slot:
    /// `None` if equal.
    pub real: Vec<(usize, Option<String>)>,
    /// The graph transformer's event at the last slot, if it ran on a loaded state.
    pub last_transformer: Option<Option<String>>,
    /// The slots of the processors that ran for real and drew from the layout's random
    /// generator (its state changed).
    pub random_draws: Vec<usize>,
    /// The processor elkjs threw in ran for real (it lies in the real prefix), so the layout's
    /// error is the port's own.
    pub failed_for_real: bool,
    /// Each loaded state, by slot: `None` if the loaded graph dumps as the recorded event; the
    /// reason if it could not be loaded.
    pub loads: Vec<(usize, Option<String>)>,
    /// Recorded elements of the loaded states found in the port's graph by id.
    pub paired: usize,
    /// Recorded elements of the loaded states that a processor had made (`@<slot>.<k>`) and the
    /// port's graph did not have: made by the loader with the recorded id.
    pub made: usize,
}

/// The elements of one component by trace id: everything the component has had, including what
/// a processor or a load unlinked, so that a later state can link it again.
#[derive(Debug, Default)]
pub struct Registry {
    nodes: BTreeMap<String, NodeId>,
    ports: BTreeMap<String, PortId>,
    edges: BTreeMap<String, EdgeId>,
    labels: BTreeMap<String, LabelId>,
    /// Two elements of one kind with one id: the port's ids are wrong.
    pub conflicts: Vec<String>,
}

fn register<T: Copy + PartialEq + std::fmt::Debug>(
    map: &mut BTreeMap<String, T>,
    conflicts: &mut Vec<String>,
    id: Option<String>,
    element: T,
    kind: &str,
) {
    let Some(id) = id else {
        conflicts.push(format!("a {kind} without an id ({element:?})"));
        return;
    };
    match map.get(&id) {
        Some(&other) if other != element => {
            conflicts.push(format!("{kind} id {id} on {other:?} and {element:?}"));
        }
        Some(_) => {}
        None => {
            map.insert(id, element);
        }
    }
}

impl Registry {
    /// Adds every element of the graph.
    pub fn add_graph(&mut self, g: &LGraphArena, elk: &ElkGraph, graph: GraphId) {
        let mut nodes = g[graph].layerless_nodes.clone();
        nodes.extend(g.layered_nodes(graph));
        for n in nodes {
            register(
                &mut self.nodes,
                &mut self.conflicts,
                g.node_trace_id(elk, n),
                n,
                "node",
            );
            for &l in &g[n].labels {
                self.add_label(g, elk, l);
            }
            for &p in &g[n].ports {
                register(
                    &mut self.ports,
                    &mut self.conflicts,
                    g.port_trace_id(elk, p),
                    p,
                    "port",
                );
                for &l in &g[p].labels {
                    self.add_label(g, elk, l);
                }
                for &e in g[p].outgoing_edges.iter().chain(&g[p].incoming_edges) {
                    register(
                        &mut self.edges,
                        &mut self.conflicts,
                        g.edge_trace_id(elk, e),
                        e,
                        "edge",
                    );
                    for &l in &g[e].labels {
                        self.add_label(g, elk, l);
                    }
                }
            }
        }
    }

    fn add_label(&mut self, g: &LGraphArena, elk: &ElkGraph, l: LabelId) {
        register(
            &mut self.labels,
            &mut self.conflicts,
            g.label_trace_id(elk, l),
            l,
            "label",
        );
    }
}

/// The observer.
pub struct Stub {
    /// The recorded events, split by component.
    pub recorded: Vec<Vec<Json>>,
    /// The recorded error message, for a layout elkjs failed.
    pub error: Option<String>,
    pub reports: Vec<ComponentReport>,
    /// The processors that run for real: `None` for slice S1's (the graph transformer at slot
    /// 0), `Some(n)` for every slot up to `n` (`usize::MAX` for every processor,
    /// [`Stub::real_everything`]).
    pub real_through: Option<usize>,
    /// Load the recorded state after every processor that does not run, not only the last.
    pub load_every_state: bool,
    registries: Vec<Registry>,
    current: Option<usize>,
    /// Whether the processor at the current slot runs for real.
    real: bool,
    /// The random generator's state before the processor that runs for real.
    random_before: Option<Random>,
    /// The slot whose result is a loaded state.
    loaded: Option<usize>,
    /// Whether the current component has had a state loaded.
    any_loaded: bool,
}

/// Splits a trace into its components (each starts at slot -1).
pub fn split_components(trace: &[Json]) -> Vec<Vec<Json>> {
    let mut out: Vec<Vec<Json>> = Vec::new();
    for e in trace {
        if e.get("slot").and_then(Json::as_f64) == Some(-1.0) {
            out.push(Vec::new());
        }
        out.last_mut()
            .expect("a trace starts at slot -1")
            .push(e.clone());
    }
    out
}

impl Stub {
    /// Slice S1's stub: the graph transformer for real, the last state before the final
    /// transformer loaded.
    pub fn new(trace: &[Json], error: Option<String>) -> Self {
        Stub {
            recorded: split_components(trace),
            error,
            reports: Vec::new(),
            real_through: None,
            load_every_state: false,
            registries: Vec::new(),
            current: None,
            real: false,
            random_before: None,
            loaded: None,
            any_loaded: false,
        }
    }

    /// Runs every processor up to slot `n` for real.
    pub fn real_through(mut self, n: usize) -> Self {
        self.real_through = Some(n);
        self
    }

    /// Runs every processor of every component for real, the last graph transformer included:
    /// nothing is loaded and the result is the port's own.
    pub fn real_everything(mut self) -> Self {
        self.real_through = Some(usize::MAX);
        self
    }

    /// Loads the recorded state after every processor that does not run.
    pub fn load_every_state(mut self) -> Self {
        self.load_every_state = true;
        self
    }

    /// Id conflicts found in the port's graph, over all components.
    pub fn conflicts(&self) -> Vec<String> {
        self.registries
            .iter()
            .flat_map(|r| r.conflicts.iter().cloned())
            .collect()
    }

    fn component(&self) -> usize {
        self.current.expect("a component started")
    }

    /// Whether the recorded component ends early because elkjs threw in it.
    fn is_failing_component(&self, c: usize) -> bool {
        self.error.is_some() && c + 1 == self.recorded.len()
    }

    fn runs_for_real(&self, slot: usize, processor: ProcessorKind) -> bool {
        match self.real_through {
            None => {
                slot == 0
                    && processor
                        == ProcessorKind::Intermediate(
                            IntermediateProcessorStrategy::DirectionPreprocessor,
                        )
            }
            Some(n) => slot <= n,
        }
    }

    /// Loads the recorded state after `slot` into the component's graph.
    fn load(
        &mut self,
        c: usize,
        slot: usize,
        g: &mut LGraphArena,
        graph: GraphId,
    ) -> Option<Result<(), ElkError>> {
        let event = graph_of(&self.recorded[c][slot + 1]).clone();
        match load_event(g, graph, &event, &mut self.registries[c]) {
            Ok((paired, made)) => {
                self.reports[c].paired += paired;
                self.reports[c].made += made;
                self.loaded = Some(slot);
                self.any_loaded = true;
                None
            }
            Err(e) => {
                self.reports[c]
                    .loads
                    .push((slot, Some(format!("cannot load: {e}"))));
                Some(Err(ElkError::unsupported(format!("stub: {e}"))))
            }
        }
    }
}

/// The state of the layout's random generator (`InternalProperties.RANDOM`, shared by the
/// components).
fn random_state(g: &LGraphArena, graph: GraphId) -> Option<Random> {
    g[graph]
        .props
        .get_opt(InternalProperties::RANDOM)
        .map(|r| r.borrow().clone())
}

fn graph_of(event: &Json) -> &Json {
    event.get("graph").expect("an event has a graph")
}

fn processors(g: &LGraphArena, graph: GraphId) -> Vec<ProcessorKind> {
    g[graph]
        .props
        .get_opt(InternalProperties::PROCESSORS)
        .expect("processors")
        .to_vec()
}

fn is_transformer(kind: ProcessorKind) -> bool {
    matches!(
        kind,
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::DirectionPreprocessor)
            | ProcessorKind::Intermediate(IntermediateProcessorStrategy::DirectionPostprocessor)
    )
}

fn diff(expected: &Json, actual: &Json) -> Option<String> {
    first_difference(expected, actual).map(|d| d.to_string())
}

impl LayoutObserver for Stub {
    fn processor_ready(
        &mut self,
        slot: usize,
        processor: ProcessorKind,
        g: &mut LGraphArena,
        _elk: &ElkGraph,
        graph: GraphId,
    ) -> Option<Result<(), ElkError>> {
        let c = self.component();
        self.real = false;
        self.loaded = None;
        let Some(recorded) = self.recorded.get(c) else {
            return Some(Err(ElkError::unsupported(
                "a component elkjs does not have",
            )));
        };
        let finished = recorded.len() - 1;
        let failing = self.is_failing_component(c);
        if !self.any_loaded && self.runs_for_real(slot, processor) {
            // The processor elkjs threw in runs for real too: the layout must fail there, with
            // elkjs's message.
            if failing && slot == finished {
                self.reports[c].failed_for_real = true;
            }
            self.real = true;
            self.random_before = random_state(g, graph);
            return None;
        }
        if failing && slot == finished {
            return Some(Err(ElkError::Js(self.error.clone().expect("an error"))));
        }
        if failing {
            if self.load_every_state {
                if let Some(e) = self.load(c, slot, g, graph) {
                    return Some(e);
                }
            }
            return Some(Ok(()));
        }
        let list = processors(g, graph);
        let total = list.len();
        let last_is_transformer = is_transformer(list[total - 1]) && total >= 3;
        let load_slot = if last_is_transformer {
            total - 2
        } else {
            total - 1
        };
        if last_is_transformer && slot == total - 1 {
            self.real = true;
            return None;
        }
        if slot == load_slot || (self.load_every_state && slot < load_slot) {
            if let Some(e) = self.load(c, slot, g, graph) {
                return Some(e);
            }
        }
        Some(Ok(()))
    }

    fn trace(
        &mut self,
        slot: i32,
        processor: Option<ProcessorKind>,
        g: &LGraphArena,
        elk: &ElkGraph,
        graph: GraphId,
    ) {
        if slot == -1 {
            let c = self.current.map_or(0, |c| c + 1);
            self.current = Some(c);
            self.any_loaded = false;
            self.reports.push(ComponentReport::default());
            let mut registry = Registry::default();
            registry.add_graph(g, elk, graph);
            self.registries.push(registry);
            let Some(recorded) = self.recorded.get(c) else {
                self.reports[c].slot_minus_one = Some("no recorded component".into());
                return;
            };
            let event = trace_event(-1, None, g, elk, graph);
            self.reports[c].slot_minus_one = diff(&recorded[0], &event);

            let mine: Vec<&str> = processors(g, graph)
                .iter()
                .map(|p| p.class_name())
                .collect();
            let theirs: Vec<&str> = recorded[1..]
                .iter()
                .map(|e| e.get("processor").and_then(Json::as_str).unwrap_or("?"))
                .collect();
            let failing = self.is_failing_component(c);
            let equal = if failing {
                mine.len() > theirs.len() && mine[..theirs.len()] == theirs[..]
            } else {
                mine == theirs
            };
            if !equal {
                self.reports[c].sequence = Some(format!("assembled {mine:?}, recorded {theirs:?}"));
            }
            return;
        }
        let c = self.component();
        let Some(recorded) = self.recorded.get(c) else {
            return;
        };
        let s = slot as usize;
        let Some(expected) = recorded.get(s + 1) else {
            return;
        };
        let event = trace_event(slot, processor, g, elk, graph);
        if self.real {
            if random_state(g, graph) != self.random_before {
                self.reports[c].random_draws.push(s);
            }
            let d = diff(expected, &event);
            if self.any_loaded {
                self.reports[c].last_transformer = Some(d);
            } else {
                self.reports[c].real.push((s, d));
            }
            self.registries[c].add_graph(g, elk, graph);
        } else if self.loaded == Some(s) {
            self.reports[c].loads.push((s, diff(expected, &event)));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Loading a recorded state

fn num(v: &Json) -> Result<f64, String> {
    match v {
        Json::Num(n) => Ok(*n),
        Json::Null => Ok(f64::NAN),
        other => Err(format!("not a number: {other}")),
    }
}

fn arr<'a>(v: &'a Json, key: &str) -> Result<&'a [Json], String> {
    v.get(key)
        .and_then(Json::as_array)
        .ok_or_else(|| format!("no array {key}"))
}

fn text<'a>(v: &'a Json, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| format!("no string {key}"))
}

fn kvector(v: &Json, key: &str) -> Result<KVector, String> {
    let a = arr(v, key)?;
    Ok(KVector::new(num(&a[0])?, num(&a[1])?))
}

fn spacing(v: &Json, key: &str) -> Result<Spacing, String> {
    let a = arr(v, key)?;
    Ok(Spacing::new(
        num(&a[0])?,
        num(&a[1])?,
        num(&a[2])?,
        num(&a[3])?,
    ))
}

/// The element with a recorded id: the registered one, or a new one for the id of an element a
/// processor made. `paired`/`made` count which.
fn find_or_make<T: Copy>(
    map: &mut BTreeMap<String, T>,
    id: &str,
    kind: &str,
    counts: &mut (usize, usize),
    make: impl FnOnce(TraceId) -> T,
) -> Result<T, String> {
    if let Some(&x) = map.get(id) {
        counts.0 += 1;
        return Ok(x);
    }
    let made = TraceId::parse_made(id).ok_or_else(|| format!("no {kind} {id}"))?;
    let x = make(made);
    map.insert(id.to_owned(), x);
    counts.1 += 1;
    Ok(x)
}

/// Sets the component's graph to the recorded state `event_graph`, pairing every recorded
/// element with the port's element of the same id. Returns how many recorded elements were
/// found and how many were made.
pub fn load_event(
    g: &mut LGraphArena,
    graph: GraphId,
    event_graph: &Json,
    reg: &mut Registry,
) -> Result<(usize, usize), String> {
    let mut counts = (0, 0);
    let mut groups: Vec<&[Json]> = vec![arr(event_graph, "layerless")?];
    let layers_json = arr(event_graph, "layers")?;
    for l in layers_json {
        groups.push(arr(l, "nodes")?);
    }

    // Nodes.
    let mut node_at: Vec<Vec<NodeId>> = Vec::new();
    let mut seen_nodes = BTreeSet::new();
    for nodes in &groups {
        let mut row = Vec::new();
        for nj in nodes.iter() {
            let id = text(nj, "id")?;
            let n = find_or_make(&mut reg.nodes, id, "node", &mut counts, |t| {
                let n = g.new_node(graph);
                g[n].trace_id = t;
                n
            })?;
            if !seen_nodes.insert(n) {
                return Err(format!("node {id} twice"));
            }
            let ty = text(nj, "type")?;
            g[n].node_type = NodeType::value_of(ty).ok_or_else(|| format!("node type {ty}"))?;
            row.push(n);
        }
        node_at.push(row);
    }

    // Ports.
    let mut previous_ports: Vec<PortId> = Vec::new();
    let mut previous_nodes: Vec<NodeId> = g[graph].layerless_nodes.clone();
    previous_nodes.extend(g.layered_nodes(graph));
    for &n in previous_nodes.iter().chain(node_at.iter().flatten()) {
        previous_ports.extend(g[n].ports.iter().copied());
    }
    let mut port_at: Vec<Vec<Vec<PortId>>> = Vec::new();
    let mut seen_ports = BTreeSet::new();
    for nodes in &groups {
        let mut row = Vec::new();
        for nj in nodes.iter() {
            let mut ports = Vec::new();
            for pj in arr(nj, "ports")? {
                let id = text(pj, "id")?;
                let p = find_or_make(&mut reg.ports, id, "port", &mut counts, |t| {
                    let p = g.new_port();
                    g[p].trace_id = t;
                    p
                })?;
                if !seen_ports.insert(p) {
                    return Err(format!("port {id} twice"));
                }
                ports.push(p);
            }
            row.push(ports);
        }
        port_at.push(row);
    }
    for p in previous_ports {
        if !seen_ports.contains(&p) {
            g[p].owner = None;
        }
    }
    let port_of_ref = |r: &Json| -> Result<PortId, String> {
        let a = r
            .as_array()
            .ok_or("an edge whose target is not in the graph")?;
        let (gi, ni, pi) = (num(&a[0])? + 1.0, num(&a[1])?, num(&a[2])?);
        port_at
            .get(gi as usize)
            .and_then(|row| row.get(ni as usize))
            .and_then(|ports| ports.get(pi as usize))
            .copied()
            .ok_or_else(|| format!("bad reference {r}"))
    };

    // Edges: sources and targets first, then each port's lists.
    let mut seen_edges = BTreeSet::new();
    let mut outgoing: Vec<Vec<Vec<Vec<EdgeId>>>> = Vec::new();
    for (gi, nodes) in groups.iter().enumerate() {
        let mut row = Vec::new();
        for (ni, nj) in nodes.iter().enumerate() {
            let mut per_port = Vec::new();
            for (pi, pj) in arr(nj, "ports")?.iter().enumerate() {
                let mut out = Vec::new();
                for oj in arr(pj, "out")? {
                    let id = text(oj, "id")?;
                    let e = find_or_make(&mut reg.edges, id, "edge", &mut counts, |t| {
                        let e = g.new_edge();
                        g[e].trace_id = t;
                        e
                    })?;
                    if !seen_edges.insert(e) {
                        return Err(format!("edge {id} twice"));
                    }
                    g[e].source = Some(port_at[gi][ni][pi]);
                    g[e].target = Some(port_of_ref(oj.get("to").ok_or("an edge target")?)?);
                    out.push(e);
                }
                per_port.push(out);
            }
            row.push(per_port);
        }
        outgoing.push(row);
    }
    for (gi, nodes) in groups.iter().enumerate() {
        for (ni, nj) in nodes.iter().enumerate() {
            for (pi, pj) in arr(nj, "ports")?.iter().enumerate() {
                let p = port_at[gi][ni][pi];
                let mut incoming = Vec::new();
                for ij in arr(pj, "in")? {
                    let id = ij.as_str().ok_or("an incoming edge id")?;
                    let e = *reg
                        .edges
                        .get(id)
                        .ok_or_else(|| format!("no edge {id} into a port"))?;
                    if !seen_edges.contains(&e) || g[e].target != Some(p) {
                        return Err(format!("edge {id} is into a port it does not target"));
                    }
                    incoming.push(e);
                }
                g[p].incoming_edges = incoming;
                g[p].outgoing_edges = std::mem::take(&mut outgoing[gi][ni][pi]);
            }
        }
    }

    // Graph and layers.
    g[graph].size = kvector(event_graph, "size")?;
    g[graph].offset = kvector(event_graph, "offset")?;
    g[graph].padding = spacing(event_graph, "padding")?;
    for layer in g[graph].layers.clone() {
        g[layer].nodes.clear();
    }
    g[graph].layers.clear();
    for &n in previous_nodes.iter().chain(node_at.iter().flatten()) {
        g[n].layer = None;
    }
    g[graph].layerless_nodes = node_at[0].clone();
    for (li, l) in layers_json.iter().enumerate() {
        let layer = g.new_layer(graph);
        g[layer].size = kvector(l, "size")?;
        g[graph].layers.push(layer);
        for &n in &node_at[li + 1] {
            g.node_set_layer(n, Some(layer));
        }
    }

    // Shapes and labels.
    for (gi, nodes) in groups.iter().enumerate() {
        for (ni, nj) in nodes.iter().enumerate() {
            let n = node_at[gi][ni];
            g[n].pos = kvector(nj, "pos")?;
            g[n].size = kvector(nj, "size")?;
            g[n].margin = spacing(nj, "margin")?;
            g[n].labels = load_labels(g, reg, arr(nj, "labels")?, &mut counts)?;
            g[n].ports = port_at[gi][ni].clone();
            for (pi, pj) in arr(nj, "ports")?.iter().enumerate() {
                let p = port_at[gi][ni][pi];
                g[p].owner = Some(n);
                let side = text(pj, "side")?;
                g[p].side = PortSide::value_of(side).ok_or("a port side")?;
                g[p].pos = kvector(pj, "pos")?;
                g[p].size = kvector(pj, "size")?;
                g[p].anchor = kvector(pj, "anchor")?;
                g[p].labels = load_labels(g, reg, arr(pj, "labels")?, &mut counts)?;
                for (k, oj) in arr(pj, "out")?.iter().enumerate() {
                    let e = g[p].outgoing_edges[k];
                    g[e].bend_points.points = arr(oj, "bends")?
                        .iter()
                        .map(|b| {
                            let a = b.as_array().ok_or("a bend point")?;
                            Ok(KVector::new(num(&a[0])?, num(&a[1])?))
                        })
                        .collect::<Result<_, String>>()?;
                    g[e].labels = load_labels(g, reg, arr(oj, "labels")?, &mut counts)?;
                    g[e].props.set_opt(LayeredOptions::JUNCTION_POINTS, None);
                }
            }
        }
    }
    Ok(counts)
}

/// The labels of a recorded list, by id, with the recorded positions and sizes.
fn load_labels(
    g: &mut LGraphArena,
    reg: &mut Registry,
    recorded: &[Json],
    counts: &mut (usize, usize),
) -> Result<Vec<LabelId>, String> {
    let mut out = Vec::new();
    for lj in recorded {
        let id = text(lj, "id")?;
        let t = text(lj, "text")?;
        let l = find_or_make(&mut reg.labels, id, "label", counts, |made| {
            let l = g.new_label(t.to_owned());
            g[l].trace_id = made;
            l
        })?;
        if g[l].text != t {
            return Err(format!("label {id}: text {:?}, recorded {t:?}", g[l].text));
        }
        g[l].pos = kvector(lj, "pos")?;
        g[l].size = kvector(lj, "size")?;
        out.push(l);
    }
    Ok(out)
}
