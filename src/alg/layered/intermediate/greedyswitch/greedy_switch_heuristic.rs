// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// greedyswitch/GreedySwitchHeuristic.java. Changes: the node order Java keeps a reference to is
// passed to each method; the graph data the switch decider reads (whether the graph has a parent
// and is swept into) is passed as two flags; the switch decider's error (elkjs's TypeError for a
// port without a position) is returned.

use super::crossing_matrix_filler::CrossingMatrixFiller;
use super::switch_decider::{CrossingCountSide, SwitchDecider};
use crate::alg::layered::graph::{LGraphArena, NodeId};
use crate::alg::layered::p3order::counting::crossings_counter::{new_int_array, IntArray};
use crate::alg::layered::p3order::layer_sweep_crossing_minimizer::CrossMinType;
use crate::error::ElkError;

/// `GreedySwitchHeuristic`: switches neighbouring nodes while that reduces crossings.
#[derive(Debug)]
pub struct GreedySwitchHeuristic {
    greedy_switch_type: CrossMinType,
    switch_decider: Option<SwitchDecider>,
    port_positions: IntArray,
    n_ports: usize,
    has_parent: bool,
    dont_sweep_into: bool,
}

impl GreedySwitchHeuristic {
    /// `new GreedySwitchHeuristic(greedyType, graphData)`.
    pub fn new(greedy_type: CrossMinType, has_parent: bool) -> Self {
        GreedySwitchHeuristic {
            greedy_switch_type: greedy_type,
            switch_decider: None,
            port_positions: new_int_array(0),
            n_ports: 0,
            has_parent,
            dont_sweep_into: false,
        }
    }

    /// The graph data's `dontSweepInto()`, known once the graph data is initialized.
    pub fn set_dont_sweep_into(&mut self, dont_sweep_into: bool) {
        self.dont_sweep_into = dont_sweep_into;
    }

    /// `minimizeCrossings(order, freeLayerIndex, forwardSweep, isFirstSweep)`.
    pub fn minimize_crossings(
        &mut self,
        g: &LGraphArena,
        order: &mut [Vec<NodeId>],
        free_layer_index: usize,
        forward_sweep: bool,
        _is_first_sweep: bool,
    ) -> Result<bool, ElkError> {
        self.set_up(g, order, free_layer_index, forward_sweep)?;
        self.continue_switching_until_no_improvement_in_layer(g, order, free_layer_index)
    }

    /// `setFirstLayerOrder(currentOrder, isForwardSweep)`.
    pub fn set_first_layer_order(
        &mut self,
        g: &LGraphArena,
        current_order: &mut [Vec<NodeId>],
        is_forward_sweep: bool,
    ) -> Result<bool, ElkError> {
        let start_index = start_index(is_forward_sweep, current_order.len());
        self.set_up(g, current_order, start_index, is_forward_sweep)?;
        self.sweep_downward_in_layer(g, current_order, start_index)
    }

    fn set_up(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        free_layer_index: usize,
        forward_sweep: bool,
    ) -> Result<(), ElkError> {
        let side = if forward_sweep {
            CrossingCountSide::West
        } else {
            CrossingCountSide::East
        };
        let crossing_matrix_filler =
            CrossingMatrixFiller::new(g, self.greedy_switch_type, order, free_layer_index, side);
        self.switch_decider = Some(SwitchDecider::new(
            g,
            free_layer_index,
            order,
            crossing_matrix_filler,
            &self.port_positions,
            self.has_parent,
            self.dont_sweep_into,
            self.greedy_switch_type == CrossMinType::OneSidedGreedySwitch,
        )?);
        Ok(())
    }

    fn continue_switching_until_no_improvement_in_layer(
        &mut self,
        g: &LGraphArena,
        order: &mut [Vec<NodeId>],
        free_layer_index: usize,
    ) -> Result<bool, ElkError> {
        let mut improved = false;
        loop {
            let continue_switching = self.sweep_downward_in_layer(g, order, free_layer_index)?;
            improved |= continue_switching;
            if !continue_switching {
                break;
            }
        }
        Ok(improved)
    }

    fn sweep_downward_in_layer(
        &mut self,
        g: &LGraphArena,
        order: &mut [Vec<NodeId>],
        layer_index: usize,
    ) -> Result<bool, ElkError> {
        let mut continue_switching = false;
        let length_of_free_layer = order[layer_index].len();
        let mut upper_node_index = 0;
        while upper_node_index + 1 < length_of_free_layer {
            let lower_node_index = upper_node_index + 1;
            continue_switching |=
                self.switch_if_improves(g, order, layer_index, upper_node_index, lower_node_index)?;
            upper_node_index += 1;
        }
        Ok(continue_switching)
    }

    fn switch_if_improves(
        &mut self,
        g: &LGraphArena,
        order: &mut [Vec<NodeId>],
        layer_index: usize,
        upper_node_index: usize,
        lower_node_index: usize,
    ) -> Result<bool, ElkError> {
        let decider = self.switch_decider.as_mut().expect("a switch decider");
        let mut continue_switching = false;
        if decider.does_switch_reduce_crossings(g, order, upper_node_index, lower_node_index)? {
            self.exchange_nodes(g, order, upper_node_index, lower_node_index, layer_index);
            continue_switching = true;
        }
        Ok(continue_switching)
    }

    fn exchange_nodes(
        &mut self,
        g: &LGraphArena,
        order: &mut [Vec<NodeId>],
        index_one: usize,
        index_two: usize,
        layer_index: usize,
    ) {
        let decider = self.switch_decider.as_mut().expect("a switch decider");
        decider.notify_of_switch(
            g,
            order[layer_index][index_one],
            order[layer_index][index_two],
        );
        order[layer_index].swap(index_one, index_two);
    }

    /// `alwaysImproves()`.
    pub fn always_improves(&self) -> bool {
        self.greedy_switch_type != CrossMinType::OneSidedGreedySwitch
    }

    /// `initAtPortLevel(l, n, p, nodeOrder)`.
    pub fn init_at_port_level(&mut self) {
        self.n_ports += 1;
    }

    /// `initAfterTraversal()`.
    pub fn init_after_traversal(&mut self) {
        self.port_positions = new_int_array(self.n_ports);
    }
}

fn start_index(is_forward_sweep: bool, length: usize) -> usize {
    if is_forward_sweep {
        0
    } else {
        length - 1
    }
}
