// Copyright (c) 2016 Kiel University.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/
// GreedyPortDistributor.java. Changes: the port side view (a sublist, reversed for south and
// west) is an index mapping into the node's port list, through which ports are switched;
// crossing counts are `f64` (docs/evidence/flow/elk-oob, section 5, S2); the hierarchical
// crossings counter (for a node with a nested graph) is not ported, since FlowCraft's graphs
// are flat and nested graphs are rejected on import.

use super::counting::crossings_counter::{new_int_array, CrossingsCounter};
use crate::alg::layered::graph::{LGraphArena, NodeId};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::options::port_side::PortSide;

/// `GreedyPortDistributor`: switches neighbouring ports while that reduces crossings.
#[derive(Debug, Default)]
pub struct GreedyPortDistributor {
    crossings_counter: Option<CrossingsCounter>,
    n_ports: usize,
}

impl GreedyPortDistributor {
    pub fn new() -> Self {
        Self::default()
    }

    fn counter(&mut self) -> &mut CrossingsCounter {
        self.crossings_counter
            .as_mut()
            .expect("GreedyPortDistributor: initialized")
    }

    /// `distributePortsWhileSweeping(nodeOrder, currentIndex, isForwardSweep)`.
    pub fn distribute_ports_while_sweeping(
        &mut self,
        g: &mut LGraphArena,
        node_order: &[Vec<NodeId>],
        current_index: usize,
        is_forward_sweep: bool,
    ) -> bool {
        self.initialize(g, node_order, current_index, is_forward_sweep);
        self.distribute_ports_in_layer(g, node_order, current_index, is_forward_sweep)
    }

    fn distribute_ports_in_layer(
        &mut self,
        g: &mut LGraphArena,
        node_order: &[Vec<NodeId>],
        current_index: usize,
        is_forward_sweep: bool,
    ) -> bool {
        let side = if is_forward_sweep {
            PortSide::West
        } else {
            PortSide::East
        };
        let mut improved = false;
        for &node in &node_order[current_index] {
            if g[node]
                .props
                .get(LayeredOptions::PORT_CONSTRAINTS)
                .is_order_fixed()
            {
                continue;
            }

            let use_hierarchical_cross_counter =
                !g.node_port_side_range(node, side).is_empty() && g[node].nested_graph.is_some();
            assert!(
                !use_hierarchical_cross_counter,
                "nested graphs are rejected on import"
            );
            improved |= self.distribute_ports_on_node(g, node, side);
        }
        improved
    }

    fn distribute_ports_on_node(
        &mut self,
        g: &mut LGraphArena,
        node: NodeId,
        side: PortSide,
    ) -> bool {
        let range = g.node_port_side_range(node, side);
        let reversed = side == PortSide::South || side == PortSide::West;
        let len = range.len();
        // The index in the node's port list of element `i` of the (possibly reversed) view.
        let at = |i: usize| {
            if reversed {
                range.end - 1 - i
            } else {
                range.start + i
            }
        };

        let mut improved = false;
        let mut continue_switching;
        loop {
            continue_switching = false;
            let mut i = 0;
            while i + 1 < len {
                let upper_port = g[node].ports[at(i)];
                let lower_port = g[node].ports[at(i + 1)];

                if self.switching_decreases_crossings(g, upper_port, lower_port) {
                    improved = true;
                    // switchPorts(ports, node, i, i + 1)
                    self.counter().switch_ports(g, upper_port, lower_port);
                    let (top, bottom) = (at(i), at(i + 1));
                    g[node].ports.swap(top, bottom);
                    continue_switching = true;
                }
                i += 1;
            }
            if !continue_switching {
                break;
            }
        }
        improved
    }

    fn switching_decreases_crossings(
        &mut self,
        g: &LGraphArena,
        upper_port: crate::alg::layered::graph::PortId,
        lower_port: crate::alg::layered::graph::PortId,
    ) -> bool {
        let (upper_lower_crossings, lower_upper_crossings) = self
            .counter()
            .count_crossings_between_ports_in_both_orders(g, upper_port, lower_port);
        upper_lower_crossings > lower_upper_crossings
    }

    fn initialize(
        &mut self,
        g: &LGraphArena,
        node_order: &[Vec<NodeId>],
        current_index: usize,
        is_forward_sweep: bool,
    ) {
        if is_forward_sweep && current_index > 0 {
            self.counter().init_for_counting_between(
                g,
                &node_order[current_index - 1],
                &node_order[current_index],
            );
        } else if !is_forward_sweep && current_index < node_order.len() - 1 {
            self.counter().init_for_counting_between(
                g,
                &node_order[current_index],
                &node_order[current_index + 1],
            );
        } else {
            let side = if is_forward_sweep {
                PortSide::West
            } else {
                PortSide::East
            };
            self.counter().init_port_positions_for_in_layer_crossings(
                g,
                &node_order[current_index],
                side,
            );
        }
    }

    /// `initAtNodeLevel(l, n, nodeOrder)`.
    pub fn init_at_node_level(&mut self, g: &LGraphArena, node: NodeId) {
        self.n_ports += g[node].ports.len();
    }

    /// `initAfterTraversal()`.
    pub fn init_after_traversal(&mut self) {
        let port_pos = new_int_array(self.n_ports);
        self.crossings_counter = Some(CrossingsCounter::new(port_pos));
    }
}
