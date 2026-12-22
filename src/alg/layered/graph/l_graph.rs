// Copyright (c) 2010, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/LGraph.java
// and LGraphElement.java. Changes: the layered graph is an arena (`LGraphArena`) holding every
// graph, layer, node, port, edge and label of one layout, and elements refer to each other by
// typed index instead of by reference (see the crate README, "Graph representation"); an
// element is never freed, a removed one is only unlinked. The fields of LGraphElement (`id`,
// the property map, the identity hash) are fields of each element, and so is the element's id in
// the corpus's trace (`trace_id`, crate::trace::dump), which the arena assigns to elements made
// while a processor runs.

use std::ops::{Index, IndexMut};

use super::l_edge::LEdge;
use super::l_label::LLabel;
use super::l_node::LNode;
use super::l_port::LPort;
use super::layer::Layer;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::graph::elk_graph::{ElkEdgeId, ElkLabelId, ElkNodeId, ElkPortId};
use crate::graph::properties::Properties;
use crate::java::lang::object::{IdentityHash, IdentityHashCounter};

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u32);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    };
}

id_type!(
    /// An `LGraph` of an [`LGraphArena`].
    GraphId
);
id_type!(
    /// A `Layer`.
    LayerId
);
id_type!(
    /// An `LNode`.
    NodeId
);
id_type!(
    /// An `LPort`.
    PortId
);
id_type!(
    /// An `LEdge`.
    EdgeId
);
id_type!(
    /// An `LLabel`.
    LabelId
);

/// The value of `InternalProperties.ORIGIN`: an element of the input graph, or of the layered
/// graph (dummies point at what they stand for).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    ElkNode(ElkNodeId),
    ElkPort(ElkPortId),
    ElkEdge(ElkEdgeId),
    ElkLabel(ElkLabelId),
    LGraph(GraphId),
    LNode(NodeId),
    LPort(PortId),
    LEdge(EdgeId),
    LLabel(LabelId),
}

/// `LGraph`: a layered graph, or one connected component of it.
#[derive(Debug, Default)]
pub struct LGraph {
    /// `LGraphElement.id`, free for algorithms to use.
    pub id: i32,
    pub props: Properties,
    pub hash: IdentityHash,
    /// `getSize()`: the size of the content area, without padding.
    pub size: KVector,
    /// `getPadding()`.
    pub padding: Spacing,
    /// `getOffset()`: where the content area starts.
    pub offset: KVector,
    /// `getLayerlessNodes()`.
    pub layerless_nodes: Vec<NodeId>,
    /// `getLayers()`.
    pub layers: Vec<LayerId>,
    /// `getParentNode()`.
    pub parent_node: Option<NodeId>,
}

/// Every layered graph element of one layout.
#[derive(Debug, Default)]
pub struct LGraphArena {
    pub graphs: Vec<LGraph>,
    pub layers: Vec<Layer>,
    pub nodes: Vec<LNode>,
    pub ports: Vec<LPort>,
    pub edges: Vec<LEdge>,
    pub labels: Vec<LLabel>,
    /// The layout's `Object.hashCode()` counter (shared with the ELK graph).
    pub hashes: IdentityHashCounter,
    /// The slot of the processor running, for the trace ids of the elements it makes
    /// (`crate::trace::dump::TraceId`); `None` outside the processors.
    pub trace_slot: Option<u32>,
    /// Nodes, ports, edges and labels made so far by the processor running.
    pub trace_made: [u32; 4],
}

macro_rules! arena_index {
    ($id:ty, $elem:ty, $field:ident) => {
        impl Index<$id> for LGraphArena {
            type Output = $elem;
            fn index(&self, id: $id) -> &$elem {
                &self.$field[id.index()]
            }
        }

        impl IndexMut<$id> for LGraphArena {
            fn index_mut(&mut self, id: $id) -> &mut $elem {
                &mut self.$field[id.index()]
            }
        }
    };
}

arena_index!(GraphId, LGraph, graphs);
arena_index!(LayerId, Layer, layers);
arena_index!(NodeId, LNode, nodes);
arena_index!(PortId, LPort, ports);
arena_index!(EdgeId, LEdge, edges);
arena_index!(LabelId, LLabel, labels);

impl LGraphArena {
    pub fn new(hashes: IdentityHashCounter) -> Self {
        LGraphArena {
            hashes,
            ..LGraphArena::default()
        }
    }

    /// `new LGraph()`.
    pub fn new_graph(&mut self) -> GraphId {
        let id = GraphId(self.graphs.len() as u32);
        self.graphs.push(LGraph::default());
        id
    }

    /// `getActualSize()`: the size including padding.
    pub fn actual_size(&self, graph: GraphId) -> KVector {
        let g = &self[graph];
        KVector::new(
            g.size.x + g.padding.left + g.padding.right,
            g.size.y + g.padding.top + g.padding.bottom,
        )
    }

    /// The nodes of the graph's layers, layer by layer (`toNodeArray()` flattened).
    pub fn layered_nodes(&self, graph: GraphId) -> Vec<NodeId> {
        self[graph]
            .layers
            .iter()
            .flat_map(|&l| self[l].nodes.iter().copied())
            .collect()
    }
}
