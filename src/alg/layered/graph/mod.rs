// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `org.eclipse.elk.alg.layered.graph`: the layered graph, as an arena of elements addressed by
//! typed indices (see the crate README, "Graph representation").

mod l_edge;
mod l_graph;
pub mod l_graph_adapters;
pub mod l_graph_util;
mod l_label;
mod l_node;
mod l_port;
mod layer;
pub mod transform;

pub use l_edge::LEdge;
pub use l_graph::{EdgeId, GraphId, LGraph, LGraphArena, LabelId, LayerId, NodeId, Origin, PortId};
pub use l_label::LLabel;
pub use l_node::{LNode, NodeType};
pub use l_port::LPort;
pub use layer::Layer;
