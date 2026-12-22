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
// greedyswitch/CrossingMatrixFiller.java. Changes: the node order is passed to the method that
// reads it; the counter's error (elkjs's TypeError for a port without a position) is returned.

use super::between_layer_edge_two_node_crossings_counter::BetweenLayerEdgeTwoNodeCrossingsCounter;
use super::switch_decider::CrossingCountSide;
use crate::alg::layered::graph::{LGraphArena, NodeId};
use crate::alg::layered::p3order::layer_sweep_crossing_minimizer::CrossMinType;
use crate::error::ElkError;

/// `CrossingMatrixFiller`: the crossings between each pair of nodes of the free layer, in both
/// orders, computed on first use.
#[derive(Debug)]
pub struct CrossingMatrixFiller {
    is_crossing_matrix_filled: Vec<Vec<bool>>,
    crossing_matrix: Vec<Vec<i32>>,
    in_between_layer_crossing_counter: BetweenLayerEdgeTwoNodeCrossingsCounter,
    direction: CrossingCountSide,
    one_sided: bool,
}

impl CrossingMatrixFiller {
    /// `new CrossingMatrixFiller(greedySwitchType, graph, freeLayerIndex, direction)`.
    pub fn new(
        g: &LGraphArena,
        greedy_switch_type: CrossMinType,
        graph: &[Vec<NodeId>],
        free_layer_index: usize,
        direction: CrossingCountSide,
    ) -> Self {
        let one_sided = greedy_switch_type == CrossMinType::OneSidedGreedySwitch;
        let n = graph[free_layer_index].len();
        CrossingMatrixFiller {
            is_crossing_matrix_filled: vec![vec![false; n]; n],
            crossing_matrix: vec![vec![0; n]; n],
            in_between_layer_crossing_counter: BetweenLayerEdgeTwoNodeCrossingsCounter::new(
                g,
                graph,
                free_layer_index,
            ),
            direction,
            one_sided,
        }
    }

    /// `getCrossingMatrixEntry(upperNode, lowerNode)`.
    pub fn get_crossing_matrix_entry(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        upper_node: NodeId,
        lower_node: NodeId,
    ) -> Result<i32, ElkError> {
        let u = g[upper_node].id as usize;
        let l = g[lower_node].id as usize;
        if !self.is_crossing_matrix_filled[u][l] {
            self.fill_crossing_matrix(g, order, upper_node, lower_node)?;
            self.is_crossing_matrix_filled[u][l] = true;
            self.is_crossing_matrix_filled[l][u] = true;
        }
        Ok(self.crossing_matrix[u][l])
    }

    fn fill_crossing_matrix(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        upper_node: NodeId,
        lower_node: NodeId,
    ) -> Result<(), ElkError> {
        let counter = &mut self.in_between_layer_crossing_counter;
        if self.one_sided {
            match self.direction {
                CrossingCountSide::East => {
                    counter.count_eastern_edge_crossings(g, order, upper_node, lower_node)?
                }
                CrossingCountSide::West => {
                    counter.count_western_edge_crossings(g, order, upper_node, lower_node)?
                }
            }
        } else {
            counter.count_both_side_crossings(g, order, upper_node, lower_node)?;
        }
        let u = g[upper_node].id as usize;
        let l = g[lower_node].id as usize;
        self.crossing_matrix[u][l] = counter.upper_lower_crossings();
        self.crossing_matrix[l][u] = counter.lower_upper_crossings();
        Ok(())
    }
}
