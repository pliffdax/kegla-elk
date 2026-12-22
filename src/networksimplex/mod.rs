// Copyright (c) 2016 Kiel University and others.
// Copyright (c) 2016, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, the package org.eclipse.elk.alg.common.networksimplex in
// plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/networksimplex/
// (NEdge.java, NGraph.java, NNode.java, NetworkSimplex.java). Changes: this file only gathers
// the package's translated files; it holds no code of its own.

//! `org.eclipse.elk.alg.common.networksimplex`: the network simplex algorithm of Gansner et al.
//! on its own graph type, independent of the layered graph. ELK Layered runs it for layering
//! (`NetworkSimplexLayerer`) and for node placement (`NetworkSimplexPlacer`).
//!
//! Nodes and edges live in their [`NGraph`]'s arena and are named by [`NNodeId`] and
//! [`NEdgeId`]; `NGraph::nodes` is ELK's `graph.nodes` list. A run:
//!
//! ```
//! use kegla_elk::networksimplex::{NEdge, NGraph, NNode, NetworkSimplex};
//!
//! let mut graph: NGraph = NGraph::new();
//! let a = NNode::of().create(&mut graph);
//! let b = NNode::of().create(&mut graph);
//! let c = NNode::of().create(&mut graph);
//! NEdge::of().weight(1.0).delta(1).source(a).target(b).create(&mut graph);
//! NEdge::of().weight(1.0).delta(1).source(a).target(c).create(&mut graph);
//! NEdge::of().weight(1.0).delta(1).source(b).target(c).create(&mut graph);
//! NetworkSimplex::for_graph(&mut graph)
//!     .with_iteration_limit(28)
//!     .with_balancing(true)
//!     .execute();
//! let layers: Vec<i32> = graph.nodes.iter().map(|&n| graph.node(n).layer).collect();
//! assert_eq!(layers, [0, 1, 2]);
//! ```

mod n_edge;
mod n_graph;
mod n_node;
mod network_simplex;

pub use n_edge::{NEdge, NEdgeBuilder, NEdgeId};
pub use n_graph::NGraph;
pub use n_node::{ChangeAwareArrayList, NNode, NNodeBuilder, NNodeId};
pub use network_simplex::NetworkSimplex;
