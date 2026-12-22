// Copyright (c) 2010, 2019 Kiel University and others.
// Copyright (c) 2011, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/LNode.java
// and LShape.java. Changes: an arena element (see l_graph.rs); methods that change other
// elements (setLayer, setGraph) are methods of the arena; getDesignation and toString take the
// ELK graph, which holds the identifiers of origins; the port-side index cache
// (`portSideIndices`, an EnumMap) is an array by the side's ordinal, and `getPortSideView`
// returns the index range of the side's sublist; the node carries its id in the corpus's trace.

use super::l_graph::{GraphId, LGraphArena, LabelId, LayerId, NodeId, PortId};
use crate::alg::layered::graph::transform::elk_graph_transformer;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::core::options::port_side::PortSide;
use crate::graph::elk_graph::ElkGraph;
use crate::graph::properties::Properties;
use crate::java::lang::object::{IdentityHash, IdentityKey};
use crate::java::util::JavaEnum;
use crate::java_enum;
use crate::trace::dump::{ElementKind, TraceId};

java_enum! {
    /// `LNode.NodeType`.
    pub enum NodeType {
        Normal = "NORMAL",
        LongEdge = "LONG_EDGE",
        ExternalPort = "EXTERNAL_PORT",
        NorthSouthPort = "NORTH_SOUTH_PORT",
        Label = "LABEL",
        BreakingPoint = "BREAKING_POINT",
        Placeholder = "PLACEHOLDER",
        NonshiftingPlaceholder = "NONSHIFTING_PLACEHOLDER",
    }
}

/// `LNode`.
#[derive(Debug)]
pub struct LNode {
    pub id: i32,
    pub props: Properties,
    pub hash: IdentityHash,
    /// `getPosition()` (LShape).
    pub pos: KVector,
    /// `getSize()` (LShape).
    pub size: KVector,
    /// The graph the node belongs to while it is in no layer (`graph`).
    pub graph: Option<GraphId>,
    /// `getLayer()`.
    pub layer: Option<LayerId>,
    /// `getType()`.
    pub node_type: NodeType,
    /// `getPorts()`.
    pub ports: Vec<PortId>,
    /// `getLabels()`.
    pub labels: Vec<LabelId>,
    /// `getNestedGraph()`.
    pub nested_graph: Option<GraphId>,
    /// `getMargin()`.
    pub margin: Spacing,
    /// `getPadding()`.
    pub padding: Spacing,
    /// The element's id in the corpus's trace (`crate::trace::dump::TraceId`).
    pub trace_id: TraceId,
    /// `portSideIndices`: per side (by ordinal), the range `[first, end)` of its ports in
    /// `ports`, if found (`findPortIndices`).
    pub port_side_indices: [Option<(usize, usize)>; 5],
    /// `portSidesCached`.
    pub port_sides_cached: bool,
}

impl LGraphArena {
    /// `new LNode(graph)`: a node of `graph`, not yet in its list of layerless nodes.
    pub fn new_node(&mut self, graph: GraphId) -> NodeId {
        let id = NodeId(self.nodes.len() as u32);
        let trace_id = self.new_trace_id(ElementKind::Node);
        self.nodes.push(LNode {
            id: 0,
            props: Properties::default(),
            hash: IdentityHash::default(),
            pos: KVector::default(),
            size: KVector::default(),
            graph: Some(graph),
            layer: None,
            node_type: NodeType::Normal,
            ports: Vec::new(),
            labels: Vec::new(),
            nested_graph: None,
            margin: Spacing::default(),
            padding: Spacing::default(),
            trace_id,
            port_side_indices: [None; 5],
            port_sides_cached: false,
        });
        id
    }

    /// `LNode.setLayer(layer)`: removes the node from its layer and appends it to `layer`.
    pub fn node_set_layer(&mut self, node: NodeId, layer: Option<LayerId>) {
        if let Some(old) = self[node].layer {
            remove_first(&mut self[old].nodes, node);
        }
        self[node].layer = layer;
        if let Some(new) = layer {
            self[new].nodes.push(node);
        }
    }

    /// `LNode.setLayer(index, layer)`: inserts the node into `layer` at `index`.
    pub fn node_set_layer_at(
        &mut self,
        node: NodeId,
        index: usize,
        layer: Option<LayerId>,
    ) -> Result<(), String> {
        if let Some(new) = layer {
            if index > self[new].nodes.len() {
                return Err("index must be >= 0 and <= layer node count".into());
            }
        }
        if let Some(old) = self[node].layer {
            remove_first(&mut self[old].nodes, node);
        }
        self[node].layer = layer;
        if let Some(new) = layer {
            self[new].nodes.insert(index, node);
        }
        Ok(())
    }

    /// `LNode.getGraph()`: the graph of the node's layer, or the graph it was made for.
    pub fn node_graph(&self, node: NodeId) -> Option<GraphId> {
        let n = &self[node];
        if n.graph.is_none() {
            if let Some(layer) = n.layer {
                return Some(self[layer].owner);
            }
        }
        n.graph
    }

    /// `LNode.setGraph(graph)`.
    pub fn node_set_graph(&mut self, node: NodeId, graph: Option<GraphId>) {
        debug_assert!(self[node].layer.is_none());
        self[node].graph = graph;
    }

    /// `LNode.getIndex()`: the node's position in its layer, or `-1`.
    pub fn node_index(&self, node: NodeId) -> i32 {
        match self[node].layer {
            None => -1,
            Some(layer) => self[layer]
                .nodes
                .iter()
                .position(|&n| n == node)
                .map_or(-1, |i| i as i32),
        }
    }

    /// `LNode.getDesignation()`: the first label's text, else the origin's identifier path, else
    /// the index in the layer.
    pub fn node_designation(&self, elk: &ElkGraph, node: NodeId) -> String {
        let n = &self[node];
        if let Some(&first) = n.labels.first() {
            if !self[first].text.is_empty() {
                return self[first].text.clone();
            }
        }
        if let Some(id) = elk_graph_transformer::origin_identifier(elk, &n.props) {
            if !id.is_empty() {
                return id;
            }
        }
        self.node_index(node).to_string()
    }

    /// `LNode.toString()`: `n_<designation>`, with the type for dummies (`n(long_edge)_3`).
    pub fn node_to_string(&self, elk: &ElkGraph, node: NodeId) -> String {
        let mut result = String::from("n");
        let node_type = self[node].node_type;
        if node_type != NodeType::Normal {
            use crate::java::util::JavaEnum;
            result.push('(');
            result.push_str(&node_type.name().to_lowercase());
            result.push(')');
        }
        result.push('_');
        result.push_str(&self.node_designation(elk, node));
        result
    }

    /// `LNode.isInlineEdgeLabel()`: a label dummy all of whose represented labels are inline.
    pub fn node_is_inline_edge_label(&self, node: NodeId) -> bool {
        self[node].node_type == NodeType::Label
            && self[node]
                .props
                .get_opt(crate::alg::layered::options::internal_properties::REPRESENTED_LABELS)
                .expect("java.lang.NullPointerException: a label dummy's represented labels")
                .iter()
                .all(|&label| {
                    self[label]
                        .props
                        .get(crate::alg::layered::options::layered_options::EDGE_LABELS_INLINE)
                })
    }

    /// `LNode.getIncomingEdges()`.
    pub fn node_incoming_edges(&self, node: NodeId) -> Vec<super::l_graph::EdgeId> {
        self[node]
            .ports
            .iter()
            .flat_map(|&p| self[p].incoming_edges.iter().copied())
            .collect()
    }

    /// `LNode.getOutgoingEdges()`.
    pub fn node_outgoing_edges(&self, node: NodeId) -> Vec<super::l_graph::EdgeId> {
        self[node]
            .ports
            .iter()
            .flat_map(|&p| self[p].outgoing_edges.iter().copied())
            .collect()
    }

    /// `LNode.getConnectedEdges()`: each port's incoming, then outgoing edges.
    pub fn node_connected_edges(&self, node: NodeId) -> Vec<super::l_graph::EdgeId> {
        self[node]
            .ports
            .iter()
            .flat_map(|&p| self.port_connected_edges(p))
            .collect()
    }

    /// `cachePortSides()`: after port sides are fixed (after `PortListSorter`), the index range
    /// of the ports of each side stays constant; caches it.
    pub fn node_cache_port_sides(&mut self, node: NodeId) {
        self[node].port_sides_cached = true;
        self.node_find_port_indices(node);
    }

    /// `findPortIndices()`.
    fn node_find_port_indices(&mut self, node: NodeId) {
        self[node].port_side_indices = self.node_port_indices(node);
    }

    /// `getPortSideView(side)`: the range of `ports` that holds the ports of the side (empty if
    /// it has none). Only valid after port sides are fixed; recomputed on each call unless
    /// cached.
    pub fn node_port_side_view(&mut self, node: NodeId, side: PortSide) -> std::ops::Range<usize> {
        if !self[node].port_sides_cached {
            // If not explicitly cached, this will be repeated each time. However, this has the
            // same complexity as filtering by side.
            self.node_find_port_indices(node);
        }
        match self[node].port_side_indices[side.ordinal()] {
            None => 0..0,
            Some((first, end)) => first..end,
        }
    }

    /// `getPortSideView(side)` without changing the node: the cached range if the port sides are
    /// cached, else the range computed now (which `getPortSideView` would compute and store, but
    /// recompute on its next call anyway).
    pub fn node_port_side_range(&self, node: NodeId, side: PortSide) -> std::ops::Range<usize> {
        let indices = if self[node].port_sides_cached {
            self[node].port_side_indices[side.ordinal()]
        } else {
            self.node_port_indices(node)[side.ordinal()]
        };
        match indices {
            None => 0..0,
            Some((first, end)) => first..end,
        }
    }

    /// `getPortSideView(side)` as a list of the ports (a copy of the sublist).
    pub fn node_port_side_view_ports(&self, node: NodeId, side: PortSide) -> Vec<PortId> {
        self[node].ports[self.node_port_side_range(node, side)].to_vec()
    }

    /// The ranges `findPortIndices()` computes, without storing them.
    fn node_port_indices(&self, node: NodeId) -> [Option<(usize, usize)>; 5] {
        let mut port_side_indices: [Option<(usize, usize)>; 5] = [None; 5];
        let mut first_index_for_current_side = 0;
        let mut current_side = PortSide::North;
        let mut current_index = 0;
        while current_index < self[node].ports.len() {
            let port = self[node].ports[current_index];
            if self[port].side != current_side {
                if first_index_for_current_side != current_index {
                    port_side_indices[current_side.ordinal()] =
                        Some((first_index_for_current_side, current_index));
                }
                current_side = self[port].side;
                first_index_for_current_side = current_index;
            }
            current_index += 1;
        }
        port_side_indices[current_side.ordinal()] =
            Some((first_index_for_current_side, current_index));
        port_side_indices
    }

    /// `hashCode()`, inherited from `Object`: the node as a key of a GWT hash container, drawing
    /// its `$H` on the first call.
    pub fn node_key(&self, node: NodeId) -> IdentityKey<NodeId> {
        IdentityKey::new(self[node].hash.get(&self.hashes), node)
    }
}

/// `List.remove(Object)`: removes the first occurrence.
pub(crate) fn remove_first<T: PartialEq>(list: &mut Vec<T>, item: T) -> bool {
    match list.iter().position(|x| *x == item) {
        Some(i) => {
            list.remove(i);
            true
        }
        None => false,
    }
}
