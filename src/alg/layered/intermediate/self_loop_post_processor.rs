// Copyright (c) 2018, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// SelfLoopPostProcessor.java. Changes: functions on the arena; the progress monitor is left out;
// the holder's edges and ports are indices into it (see loops/self_loop_holder.rs).

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;

/// `SelfLoopPostProcessor`: restores the self loops the pre-processor hid, with the bend points
/// and label positions `SelfLoopRouter` computed, moved by their node's position.
#[derive(Debug, Default)]
pub struct SelfLoopPostProcessor;

impl ILayoutProcessor for SelfLoopPostProcessor {
    fn process(&mut self, g: &mut LGraphArena, graph: GraphId) -> Result<(), ElkError> {
        for l_node in g.layered_nodes(graph) {
            if g[l_node].node_type == NodeType::Normal
                && g[l_node].props.has(InternalProperties::SELF_LOOP_HOLDER)
            {
                process_node(g, l_node);
            }
        }

        Ok(())
    }
}

/// `processNode(lNode)`.
fn process_node(g: &mut LGraphArena, l_node: NodeId) {
    let sl_holder = g[l_node]
        .props
        .get_opt(InternalProperties::SELF_LOOP_HOLDER)
        .expect("a self loop holder");
    let sl_holder = sl_holder.borrow();

    for sl_loop in sl_holder.sl_hyper_loops() {
        for sl_edge in sl_loop.sl_edges() {
            // restoreEdge(lNode, slEdge)
            let edge = &sl_holder.edges()[sl_edge];
            let l_edge = edge.l_edge();
            g.edge_set_source(l_edge, Some(sl_holder.ports()[edge.sl_source()].l_port()));
            g.edge_set_target(l_edge, Some(sl_holder.ports()[edge.sl_target()].l_port()));

            let offset = g[l_node].pos;
            g[l_edge].bend_points.offset(offset);
        }
    }

    for sl_loop in sl_holder.sl_hyper_loops() {
        if let Some(sl_labels) = sl_loop.sl_labels() {
            let offset = g[l_node].pos;
            sl_labels.apply_placement(g, offset);
        }
    }
}
