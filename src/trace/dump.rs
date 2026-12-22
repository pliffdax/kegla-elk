// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The per-processor trace of the reference corpus, written from the port's layered graph: the
//! same JSON `$keglaDump` and `$keglaTrace` of `docs/evidence/flow/elk-port/trace/
//! elkjs-trace.patch` write from elkjs's, key for key, so a trace event of the port can be
//! compared with the recorded one.
//!
//! Format 2 gives every node, port, edge and label an id ([`TraceId`]), which the port assigns
//! itself by the rules of the trace's README ("Element ids"): the importer names what it makes
//! after the input, and an element made while a processor runs is named after the processor's
//! slot and a count the arena keeps ([`LGraphArena::begin_trace_slot`]). Nothing is taken from
//! elkjs.

use std::collections::BTreeMap;

use crate::alg::layered::elk_layered::LayoutObserver;
use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, LabelId, NodeId, PortId};
use crate::alg::layered::intermediate::intermediate_processor_strategy::ProcessorKind;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::graph::elk_graph::{ElkEdgeId, ElkElement, ElkGraph, ElkLabelParent};
use crate::java::util::JavaEnum;

use super::Json;

/// The id an element of the layered graph has in the trace (format 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TraceId {
    /// None: an element made outside the import and the processors. A trace never shows one.
    #[default]
    Unassigned,
    /// An element of the input (node, port, edge or label): its JSON `id`; a label's is its
    /// owner's id, `#` and its index among the owner's labels in the input (`E3#0`).
    Input(ElkElement),
    /// The port the importer makes for one end of an input edge: the edge's id and `>s` for the
    /// source end or `>t` for the target end (`E3>s`).
    EdgeEnd { edge: ElkEdgeId, source: bool },
    /// The `index`-th element of its kind (nodes, ports, edges and labels counted apart) that the
    /// processor at `slot` of the component's list made in its run: `@<slot>.<index>` (`@7.0`).
    Made { slot: u32, index: u32 },
}

/// The four kinds of element, each with its own count of [`TraceId::Made`] ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Node = 0,
    Port = 1,
    Edge = 2,
    Label = 3,
}

impl TraceId {
    /// The id as the trace writes it; `None` for [`TraceId::Unassigned`] and for an input element
    /// without an id.
    pub fn render(self, elk: &ElkGraph) -> Option<String> {
        match self {
            TraceId::Unassigned => None,
            TraceId::Input(ElkElement::Node(x)) => elk[x].identifier.clone(),
            TraceId::Input(ElkElement::Port(x)) => elk[x].identifier.clone(),
            TraceId::Input(ElkElement::Edge(x)) => elk[x].identifier.clone(),
            TraceId::Input(ElkElement::Section(x)) => elk[x].identifier.clone(),
            TraceId::Input(ElkElement::Label(x)) => {
                let (owner, labels) = match elk[x].parent {
                    ElkLabelParent::Node(n) => (elk[n].identifier.as_ref(), &elk[n].labels),
                    ElkLabelParent::Port(p) => (elk[p].identifier.as_ref(), &elk[p].labels),
                    ElkLabelParent::Edge(e) => (elk[e].identifier.as_ref(), &elk[e].labels),
                };
                let index = labels.iter().position(|&l| l == x)?;
                Some(format!("{}#{index}", owner?))
            }
            TraceId::EdgeEnd { edge, source } => elk[edge]
                .identifier
                .as_ref()
                .map(|id| format!("{id}>{}", if source { 's' } else { 't' })),
            TraceId::Made { slot, index } => Some(format!("@{slot}.{index}")),
        }
    }

    /// The [`TraceId::Made`] id a written id names, if it names one (`@7.0`).
    pub fn parse_made(text: &str) -> Option<TraceId> {
        let (slot, index) = text.strip_prefix('@')?.split_once('.')?;
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !digits(slot) || !digits(index) {
            return None;
        }
        Some(TraceId::Made {
            slot: slot.parse().ok()?,
            index: index.parse().ok()?,
        })
    }
}

impl LGraphArena {
    /// Before the processor at `slot` runs (where the trace patch calls `$keglaBegin`): the
    /// elements made until [`end_trace_slot`](Self::end_trace_slot) are named after it, each kind
    /// counted from 0.
    pub fn begin_trace_slot(&mut self, slot: usize) {
        self.trace_slot = Some(slot as u32);
        self.trace_made = [0; 4];
    }

    /// After the processor ran, or failed (`$keglaEnd`).
    pub fn end_trace_slot(&mut self) {
        self.trace_slot = None;
    }

    /// The id of a new element of `kind`: [`TraceId::Made`] while a processor runs, else
    /// [`TraceId::Unassigned`] (the importer names what it makes).
    pub fn new_trace_id(&mut self, kind: ElementKind) -> TraceId {
        match self.trace_slot {
            Some(slot) => {
                let count = &mut self.trace_made[kind as usize];
                let index = *count;
                *count += 1;
                TraceId::Made { slot, index }
            }
            None => TraceId::Unassigned,
        }
    }

    /// A node's id as the trace writes it.
    pub fn node_trace_id(&self, elk: &ElkGraph, n: NodeId) -> Option<String> {
        self[n].trace_id.render(elk)
    }

    /// A port's id as the trace writes it.
    pub fn port_trace_id(&self, elk: &ElkGraph, p: PortId) -> Option<String> {
        self[p].trace_id.render(elk)
    }

    /// An edge's id as the trace writes it.
    pub fn edge_trace_id(&self, elk: &ElkGraph, e: EdgeId) -> Option<String> {
        self[e].trace_id.render(elk)
    }

    /// A label's id as the trace writes it.
    pub fn label_trace_id(&self, elk: &ElkGraph, l: LabelId) -> Option<String> {
        self[l].trace_id.render(elk)
    }
}

/// An id in the dump: `null` where the element has none, which no recorded event has.
fn id_json(id: Option<String>) -> Json {
    id.map_or(Json::Null, Json::Str)
}

fn obj(members: Vec<(&str, Json)>) -> Json {
    Json::Obj(
        members
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}

fn vec(v: KVector) -> Json {
    Json::Arr(vec![Json::from_js_number(v.x), Json::from_js_number(v.y)])
}

fn spacing(s: Spacing) -> Json {
    Json::Arr(vec![
        Json::from_js_number(s.top),
        Json::from_js_number(s.right),
        Json::from_js_number(s.bottom),
        Json::from_js_number(s.left),
    ])
}

/// `$keglaDump(lgraph)`: the graph by position, every element with its id; a port reference is
/// `[group, node, port]`, group -1 being the layerless nodes and group k layer k, and a port lists
/// its incoming edges by id.
pub fn dump_graph(g: &LGraphArena, elk: &ElkGraph, graph: GraphId) -> Json {
    let mut groups: Vec<&[NodeId]> = vec![&g[graph].layerless_nodes];
    for &layer in &g[graph].layers {
        groups.push(&g[layer].nodes);
    }
    let mut index: BTreeMap<PortId, [f64; 3]> = BTreeMap::new();
    for (gi, nodes) in groups.iter().enumerate() {
        for (ni, &node) in nodes.iter().enumerate() {
            for (pi, &port) in g[node].ports.iter().enumerate() {
                index.insert(port, [gi as f64 - 1.0, ni as f64, pi as f64]);
            }
        }
    }
    let reference = |port: Option<PortId>| -> Json {
        match port.and_then(|p| index.get(&p)) {
            Some(r) => Json::Arr(r.iter().map(|&x| Json::Num(x)).collect()),
            None => Json::Null,
        }
    };
    let label = |l: LabelId| -> Json {
        obj(vec![
            ("id", id_json(g.label_trace_id(elk, l))),
            ("text", Json::Str(g[l].text.clone())),
            ("pos", vec(g[l].pos)),
            ("size", vec(g[l].size)),
        ])
    };
    let port = |p: PortId| -> Json {
        let lp = &g[p];
        let outgoing = lp
            .outgoing_edges
            .iter()
            .map(|&e| {
                obj(vec![
                    ("id", id_json(g.edge_trace_id(elk, e))),
                    ("to", reference(g[e].target)),
                    (
                        "bends",
                        Json::Arr(g[e].bend_points.iter().map(|&b| vec(b)).collect()),
                    ),
                    (
                        "labels",
                        Json::Arr(g[e].labels.iter().map(|&l| label(l)).collect()),
                    ),
                ])
            })
            .collect();
        obj(vec![
            ("id", id_json(g.port_trace_id(elk, p))),
            ("side", Json::Str(lp.side.name().to_owned())),
            ("pos", vec(lp.pos)),
            ("size", vec(lp.size)),
            ("anchor", vec(lp.anchor)),
            (
                "labels",
                Json::Arr(lp.labels.iter().map(|&l| label(l)).collect()),
            ),
            (
                "in",
                Json::Arr(
                    lp.incoming_edges
                        .iter()
                        .map(|&e| id_json(g.edge_trace_id(elk, e)))
                        .collect(),
                ),
            ),
            ("out", Json::Arr(outgoing)),
        ])
    };
    let node = |n: NodeId| -> Json {
        let ln = &g[n];
        obj(vec![
            ("id", id_json(g.node_trace_id(elk, n))),
            ("name", Json::Str(g.node_to_string(elk, n))),
            ("type", Json::Str(ln.node_type.name().to_owned())),
            ("pos", vec(ln.pos)),
            ("size", vec(ln.size)),
            ("margin", spacing(ln.margin)),
            (
                "labels",
                Json::Arr(ln.labels.iter().map(|&l| label(l)).collect()),
            ),
            (
                "ports",
                Json::Arr(ln.ports.iter().map(|&p| port(p)).collect()),
            ),
        ])
    };
    let lg = &g[graph];
    obj(vec![
        ("size", vec(lg.size)),
        ("offset", vec(lg.offset)),
        ("padding", spacing(lg.padding)),
        (
            "layerless",
            Json::Arr(lg.layerless_nodes.iter().map(|&n| node(n)).collect()),
        ),
        (
            "layers",
            Json::Arr(
                lg.layers
                    .iter()
                    .map(|&l| {
                        obj(vec![
                            ("size", vec(g[l].size)),
                            (
                                "nodes",
                                Json::Arr(g[l].nodes.iter().map(|&n| node(n)).collect()),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// `$keglaTrace(slot, processor, lgraph)`: one trace event.
pub fn trace_event(
    slot: i32,
    processor: Option<ProcessorKind>,
    g: &LGraphArena,
    elk: &ElkGraph,
    graph: GraphId,
) -> Json {
    obj(vec![
        ("slot", Json::Num(f64::from(slot))),
        (
            "processor",
            processor.map_or(Json::Null, |p| Json::Str(p.class_name().to_owned())),
        ),
        ("graph", dump_graph(g, elk, graph)),
    ])
}

/// A layout observer that records the trace, as the patched elkjs worker does.
#[derive(Debug, Default)]
pub struct TraceRecorder {
    pub events: Vec<Json>,
}

impl LayoutObserver for TraceRecorder {
    fn trace(
        &mut self,
        slot: i32,
        processor: Option<ProcessorKind>,
        g: &LGraphArena,
        elk: &ElkGraph,
        graph: GraphId,
    ) {
        self.events
            .push(trace_event(slot, processor, g, elk, graph));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::java::lang::object::IdentityHashCounter;

    #[test]
    fn ids_render_by_the_scheme() {
        let mut elk = ElkGraph::new(IdentityHashCounter::default());
        let root = elk.create_node(None);
        let node = elk.create_node(Some(root));
        elk[node].identifier = Some("P0".into());
        let edge = elk.create_edge(Some(root));
        elk[edge].identifier = Some("E3".into());
        let skipped = elk.create_label(None, ElkLabelParent::Edge(edge));
        let label = elk.create_label(Some("x".into()), ElkLabelParent::Edge(edge));
        let render = |id: TraceId| id.render(&elk);
        assert_eq!(render(TraceId::Unassigned), None);
        assert_eq!(
            render(TraceId::Input(ElkElement::Node(node))).as_deref(),
            Some("P0")
        );
        assert_eq!(
            render(TraceId::Input(ElkElement::Edge(edge))).as_deref(),
            Some("E3")
        );
        // The index counts every label of the owner in the input, imported or not.
        assert_eq!(
            render(TraceId::Input(ElkElement::Label(skipped))).as_deref(),
            Some("E3#0")
        );
        assert_eq!(
            render(TraceId::Input(ElkElement::Label(label))).as_deref(),
            Some("E3#1")
        );
        let source = TraceId::EdgeEnd { edge, source: true };
        let target = TraceId::EdgeEnd {
            edge,
            source: false,
        };
        assert_eq!(render(source).as_deref(), Some("E3>s"));
        assert_eq!(render(target).as_deref(), Some("E3>t"));
        let made = TraceId::Made { slot: 12, index: 3 };
        assert_eq!(render(made).as_deref(), Some("@12.3"));
        assert_eq!(TraceId::parse_made("@12.3"), Some(made));
        for not_made in ["E3", "@12", "@.3", "@12.", "@1x.3", "12.3", "@-1.0"] {
            assert_eq!(TraceId::parse_made(not_made), None, "{not_made}");
        }
    }

    #[test]
    fn the_arena_counts_each_kind_per_processor_run() {
        let mut g = LGraphArena::new(IdentityHashCounter::default());
        let graph = g.new_graph();
        let imported = g.new_node(graph);
        assert_eq!(g[imported].trace_id, TraceId::Unassigned);
        g.begin_trace_slot(7);
        let n0 = g.new_node(graph);
        let p0 = g.new_port();
        let n1 = g.new_node(graph);
        let e0 = g.new_edge();
        let l0 = g.new_label(String::new());
        g.end_trace_slot();
        let after = g.new_port();
        g.begin_trace_slot(9);
        let n2 = g.new_node(graph);
        g.end_trace_slot();
        let made = |slot, index| TraceId::Made { slot, index };
        assert_eq!(
            [g[n0].trace_id, g[n1].trace_id, g[n2].trace_id],
            [made(7, 0), made(7, 1), made(9, 0)]
        );
        assert_eq!(g[p0].trace_id, made(7, 0));
        assert_eq!(g[e0].trace_id, made(7, 0));
        assert_eq!(g[l0].trace_id, made(7, 0));
        assert_eq!(g[after].trace_id, TraceId::Unassigned);
    }
}
