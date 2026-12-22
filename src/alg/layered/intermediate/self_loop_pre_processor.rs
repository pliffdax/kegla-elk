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
// SelfLoopPreProcessor.java. Changes: functions on the arena; the stream over the hyper loops'
// edges is a loop in encounter order; the assertion about port dummies is left out.

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena};
use crate::alg::layered::intermediate::loops::self_loop_holder::{
    SelfLoopHolder, SelfLoopHolderRef,
};
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;

/// `SelfLoopPreProcessor`: takes every node's self loops out of the graph into a
/// `SelfLoopHolder`, and the ports that had only self loops with them.
#[derive(Debug, Default)]
pub struct SelfLoopPreProcessor;

impl ILayoutProcessor for SelfLoopPreProcessor {
    fn process(&mut self, g: &mut LGraphArena, graph: GraphId) -> Result<(), ElkError> {
        for lnode in g[graph].layerless_nodes.clone() {
            if SelfLoopHolder::needs_self_loop_processing(g, lnode) {
                let sl_holder = SelfLoopHolder::install(g, lnode);
                hide_self_loops(g, &sl_holder);
                hide_ports(g, &sl_holder);
            }
        }
        Ok(())
    }
}

/// `hideSelfLoops(slHolder)`: detaches every self loop of the holder.
fn hide_self_loops(g: &mut LGraphArena, sl_holder: &SelfLoopHolderRef) {
    let l_edges: Vec<EdgeId> = {
        let holder = sl_holder.borrow();
        holder
            .sl_hyper_loops()
            .iter()
            .flat_map(|sl_loop| sl_loop.sl_edges())
            .map(|sl_edge| holder.edges()[sl_edge].l_edge())
            .collect()
    };
    for l_edge in l_edges {
        hide_self_loop(g, l_edge);
    }
}

/// `hideSelfLoop(lEdge)`.
fn hide_self_loop(g: &mut LGraphArena, l_edge: EdgeId) {
    g.edge_set_source(l_edge, None);
    g.edge_set_target(l_edge, None);
}

/// `hidePorts(slHolder)`: detaches the ports that had only self loops, unless the port order is
/// fixed or the node has a nested graph with external ports.
fn hide_ports(g: &mut LGraphArena, sl_holder: &SelfLoopHolderRef) {
    let mut holder = sl_holder.borrow_mut();
    let l_node = holder.l_node();
    let nested_graph = g[l_node].nested_graph;

    let order_fixed = g[l_node]
        .props
        .get(LayeredOptions::PORT_CONSTRAINTS)
        .is_order_fixed();
    let hierarchy_mode = nested_graph.is_some_and(|nested| {
        g[nested]
            .props
            .get(InternalProperties::GRAPH_PROPERTIES)
            .contains(GraphProperties::ExternalPorts)
    });

    if order_fixed || hierarchy_mode {
        // No need to hide any ports
        return;
    }

    for sl_port in holder.sl_port_map_values() {
        if holder.ports()[sl_port].had_only_self_loops() {
            // Hide the port
            let l_port = holder.ports()[sl_port].l_port();
            g.port_set_node(l_port, None);

            // Remember that we actually did so
            holder.ports_mut()[sl_port].set_hidden(true);
            holder.set_ports_hidden(true);
        }
    }
}
