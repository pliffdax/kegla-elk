// Copyright (c) 2010, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/LEdge.java.
// Changes: an arena element (see l_graph.rs); methods that change ports are methods of the
// arena; the edge carries its id in the corpus's trace.

use super::l_graph::{EdgeId, GraphId, LGraphArena, LabelId, NodeId, PortId};
use super::l_graph_util;
use super::l_node::remove_first;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::port_type::PortType;
use crate::core::math::kvector_chain::KVectorChain;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::graph::properties::Properties;
use crate::java::lang::object::IdentityHash;
use crate::trace::dump::{ElementKind, TraceId};

/// `LEdge`.
#[derive(Debug, Default)]
pub struct LEdge {
    pub id: i32,
    pub props: Properties,
    pub hash: IdentityHash,
    /// `getBendPoints()`.
    pub bend_points: KVectorChain,
    /// `getSource()`.
    pub source: Option<PortId>,
    /// `getTarget()`.
    pub target: Option<PortId>,
    /// `getLabels()`.
    pub labels: Vec<LabelId>,
    /// The element's id in the corpus's trace (`crate::trace::dump::TraceId`).
    pub trace_id: TraceId,
}

impl LGraphArena {
    /// `new LEdge()`.
    pub fn new_edge(&mut self) -> EdgeId {
        let id = EdgeId(self.edges.len() as u32);
        let trace_id = self.new_trace_id(ElementKind::Edge);
        self.edges.push(LEdge {
            trace_id,
            ..LEdge::default()
        });
        id
    }

    /// `LEdge.setSource(port)`: the edge leaves its old source's outgoing edges and is appended
    /// to the new one's.
    pub fn edge_set_source(&mut self, edge: EdgeId, port: Option<PortId>) {
        if let Some(old) = self[edge].source {
            remove_first(&mut self[old].outgoing_edges, edge);
        }
        self[edge].source = port;
        if let Some(new) = port {
            self[new].outgoing_edges.push(edge);
        }
    }

    /// `LEdge.setTarget(port)`.
    pub fn edge_set_target(&mut self, edge: EdgeId, port: Option<PortId>) {
        if let Some(old) = self[edge].target {
            remove_first(&mut self[old].incoming_edges, edge);
        }
        self[edge].target = port;
        if let Some(new) = port {
            self[new].incoming_edges.push(edge);
        }
    }

    /// `LEdge.setTargetAndInsertAtIndex(port, index)`.
    pub fn edge_set_target_at(&mut self, edge: EdgeId, port: Option<PortId>, index: usize) {
        if let Some(old) = self[edge].target {
            remove_first(&mut self[old].incoming_edges, edge);
        }
        self[edge].target = port;
        if let Some(new) = port {
            self[new].incoming_edges.insert(index, edge);
        }
    }

    /// `LEdge.reverse(layeredGraph, adaptPorts)`: swaps source and target (through collector
    /// ports where `adaptPorts` and the old ports collect), swaps head and tail labels, flips
    /// `REVERSED` and reverses the bend points.
    pub fn edge_reverse(&mut self, edge: EdgeId, layered_graph: GraphId, adapt_ports: bool) {
        let old_source = self[edge].source.expect("an edge with a source");
        let old_target = self[edge].target.expect("an edge with a target");

        self.edge_set_source(edge, None);
        self.edge_set_target(edge, None);
        if adapt_ports
            && self[old_target]
                .props
                .get(InternalProperties::INPUT_COLLECT)
        {
            let node = self[old_target].owner.expect("a port of a node");
            let port = l_graph_util::provide_collector_port(
                self,
                layered_graph,
                node,
                PortType::Output,
                PortSide::East,
            );
            self.edge_set_source(edge, port);
        } else {
            self.edge_set_source(edge, Some(old_target));
        }
        if adapt_ports
            && self[old_source]
                .props
                .get(InternalProperties::OUTPUT_COLLECT)
        {
            let node = self[old_source].owner.expect("a port of a node");
            let port = l_graph_util::provide_collector_port(
                self,
                layered_graph,
                node,
                PortType::Input,
                PortSide::West,
            );
            self.edge_set_target(edge, port);
        } else {
            self.edge_set_target(edge, Some(old_source));
        }

        for label in self[edge].labels.clone() {
            let placement = self[label].props.get(LayeredOptions::EDGE_LABELS_PLACEMENT);
            if placement == EdgeLabelPlacement::Tail {
                self[label].props.set(
                    LayeredOptions::EDGE_LABELS_PLACEMENT,
                    EdgeLabelPlacement::Head,
                );
            } else if placement == EdgeLabelPlacement::Head {
                self[label].props.set(
                    LayeredOptions::EDGE_LABELS_PLACEMENT,
                    EdgeLabelPlacement::Tail,
                );
            }
        }

        let reversed = self[edge].props.get(InternalProperties::REVERSED);
        self[edge]
            .props
            .set(InternalProperties::REVERSED, !reversed);

        let reversed_points = KVectorChain::reverse(&self[edge].bend_points);
        self[edge].bend_points = reversed_points;
    }

    /// `LEdge.isSelfLoop()`.
    pub fn edge_is_self_loop(&self, edge: EdgeId) -> bool {
        let (Some(s), Some(t)) = (self[edge].source, self[edge].target) else {
            return false;
        };
        self[s].owner.is_some() && self[s].owner == self[t].owner
    }

    /// `LEdge.isInLayerEdge()`.
    pub fn edge_is_in_layer_edge(&self, edge: EdgeId) -> bool {
        let s = self[edge].source.and_then(|p| self[p].owner);
        let t = self[edge].target.and_then(|p| self[p].owner);
        !self.edge_is_self_loop(edge) && s.map(|n| self[n].layer) == t.map(|n| self[n].layer)
    }

    /// `LEdge.getOther(port)`.
    pub fn edge_other_port(&self, edge: EdgeId, port: PortId) -> PortId {
        let e = &self[edge];
        if Some(port) == e.source {
            e.target.expect("a target")
        } else if Some(port) == e.target {
            e.source.expect("a source")
        } else {
            panic!("'port' must be either the source port or target port of the edge.")
        }
    }

    /// `LEdge.getOther(node)`.
    pub fn edge_other_node(&self, edge: EdgeId, node: NodeId) -> NodeId {
        let s = self[self[edge].source.expect("a source")]
            .owner
            .expect("a node");
        let t = self[self[edge].target.expect("a target")]
            .owner
            .expect("a node");
        if node == s {
            t
        } else if node == t {
            s
        } else {
            panic!("'node' must either be the source node or target node of the edge.")
        }
    }
}
