// Copyright (c) 2016 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/
// LayerSweepTypeDecider.java. Changes: only what a graph without a parent reaches: the
// initialization (layer and node ids) and `useBottomUp()`, which is true for a root graph
// before anything else is looked at. FlowCraft's graphs are flat (nested graphs are rejected on
// import), so the path counting for child graphs is not ported and the per-node information it
// needs is not kept.

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId};
use crate::alg::layered::options::layered_options as LayeredOptions;

/// `LayerSweepTypeDecider`: decides whether a child graph is laid out bottom-up or swept into.
#[derive(Debug)]
pub struct LayerSweepTypeDecider {
    l_graph: GraphId,
    has_parent: bool,
}

impl LayerSweepTypeDecider {
    /// `new LayerSweepTypeDecider(graphData)`.
    pub fn new(l_graph: GraphId, has_parent: bool) -> Self {
        LayerSweepTypeDecider {
            l_graph,
            has_parent,
        }
    }

    /// `useBottomUp()`.
    pub fn use_bottom_up(&self, g: &LGraphArena) -> bool {
        let boundary = g[self.l_graph]
            .props
            .get(LayeredOptions::CROSSING_MINIMIZATION_HIERARCHICAL_SWEEPINESS);
        // bottomUpForced(boundary) || rootNode() || ...
        assert!(!self.has_parent, "nested graphs are rejected on import");
        boundary < -1.0 || !self.has_parent
    }

    /// `initAtLayerLevel(l, nodeOrder)`.
    pub fn init_at_layer_level(g: &mut LGraphArena, l: usize, node_order: &[Vec<NodeId>]) {
        let layer = g[node_order[l][0]].layer.expect("a node in a layer");
        g[layer].id = l as i32;
    }

    /// `initAtNodeLevel(l, n, nodeOrder)`.
    pub fn init_at_node_level(g: &mut LGraphArena, n: usize, node: NodeId) {
        g[node].id = n as i32;
    }
}
