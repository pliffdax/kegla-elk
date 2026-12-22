// Copyright (c) 2014, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// greedyswitch/SwitchDecider.java. Changes: the free layer, an array Java keeps a reference to
// and the heuristic changes in place, is read from the node order passed to each method; the
// crossing counts of the in-layer counters are `f64` and the sums are JavaScript numbers
// (docs/evidence/flow/elk-oob, section 5, S2 and S3); the counters' errors (elkjs's TypeError for a
// port without a position) are returned; the crossings caused by switching the ports of a parent
// node (hierarchical layout, which FlowCraft's flat graphs never have) are not ported.

use super::crossing_matrix_filler::CrossingMatrixFiller;
use super::north_south_edge_neighbouring_node_crossings_counter::NorthSouthEdgeNeighbouringNodeCrossingsCounter;
use crate::alg::layered::graph::{LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::p3order::counting::crossings_counter::{CrossingsCounter, IntArray};
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java_enum;

java_enum! {
    /// `SwitchDecider.CrossingCountSide`.
    pub enum CrossingCountSide {
        West = "WEST",
        East = "EAST",
    }
}

/// `SwitchDecider`: decides whether switching two neighbouring nodes of the free layer reduces
/// crossings.
#[derive(Debug)]
pub struct SwitchDecider {
    free_layer_index: usize,
    left_in_layer_counter: CrossingsCounter,
    right_in_layer_counter: CrossingsCounter,
    north_south_counter: NorthSouthEdgeNeighbouringNodeCrossingsCounter,
    crossing_matrix_filler: CrossingMatrixFiller,
}

impl SwitchDecider {
    /// `new SwitchDecider(freeLayerIndex, graph, crossingMatrixFiller, portPositions, graphData,
    /// oneSided)`. `has_parent` and `dont_sweep_into` are the graph data's.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        g: &LGraphArena,
        free_layer_index: usize,
        graph: &[Vec<NodeId>],
        crossing_matrix_filler: CrossingMatrixFiller,
        port_positions: &IntArray,
        has_parent: bool,
        dont_sweep_into: bool,
        one_sided: bool,
    ) -> Result<Self, ElkError> {
        if free_layer_index >= graph.len() {
            return Err(ElkError::java(
                "java.lang.IndexOutOfBoundsException",
                "Greedy SwitchDecider: Free layer not in graph.",
            ));
        }
        let free_layer = &graph[free_layer_index];
        let mut left_in_layer_counter = CrossingsCounter::new(port_positions.clone());
        left_in_layer_counter.init_port_positions_for_in_layer_crossings(
            g,
            free_layer,
            PortSide::West,
        );
        let mut right_in_layer_counter = CrossingsCounter::new(port_positions.clone());
        right_in_layer_counter.init_port_positions_for_in_layer_crossings(
            g,
            free_layer,
            PortSide::East,
        );
        let north_south_counter =
            NorthSouthEdgeNeighbouringNodeCrossingsCounter::new(g, free_layer);

        let count_crossings_caused_by_port_switch = !one_sided
            && has_parent
            && !dont_sweep_into
            && g[free_layer[0]].node_type == NodeType::ExternalPort;
        if count_crossings_caused_by_port_switch {
            return Err(ElkError::unsupported(
                "greedy switch across hierarchy levels",
            ));
        }

        Ok(SwitchDecider {
            free_layer_index,
            left_in_layer_counter,
            right_in_layer_counter,
            north_south_counter,
            crossing_matrix_filler,
        })
    }

    /// `notifyOfSwitch(upperNode, lowerNode)`.
    pub fn notify_of_switch(&mut self, g: &LGraphArena, upper_node: NodeId, lower_node: NodeId) {
        self.left_in_layer_counter
            .switch_nodes(g, upper_node, lower_node, PortSide::West);
        self.right_in_layer_counter
            .switch_nodes(g, upper_node, lower_node, PortSide::East);
    }

    /// `doesSwitchReduceCrossings(upperNodeIndex, lowerNodeIndex)`.
    pub fn does_switch_reduce_crossings(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        upper_node_index: usize,
        lower_node_index: usize,
    ) -> Result<bool, ElkError> {
        let free_layer = &order[self.free_layer_index];
        if constraints_prevent_switch(g, free_layer, upper_node_index, lower_node_index) {
            return Ok(false);
        }

        let upper_node = free_layer[upper_node_index];
        let lower_node = free_layer[lower_node_index];

        let left_inlayer = self
            .left_in_layer_counter
            .count_in_layer_crossings_between_nodes_in_both_orders(
                g,
                upper_node,
                lower_node,
                PortSide::West,
            );
        let right_inlayer = self
            .right_in_layer_counter
            .count_in_layer_crossings_between_nodes_in_both_orders(
                g,
                upper_node,
                lower_node,
                PortSide::East,
            );
        self.north_south_counter
            .count_crossings(g, upper_node, lower_node)?;

        let upper_lower_crossings =
            self.crossing_matrix_filler
                .get_crossing_matrix_entry(g, order, upper_node, lower_node)? as f64
                + left_inlayer.0
                + right_inlayer.0
                + self.north_south_counter.upper_lower_crossings() as f64;

        let lower_upper_crossings =
            self.crossing_matrix_filler
                .get_crossing_matrix_entry(g, order, lower_node, upper_node)? as f64
                + left_inlayer.1
                + right_inlayer.1
                + self.north_south_counter.lower_upper_crossings() as f64;

        Ok(upper_lower_crossings > lower_upper_crossings)
    }
}

fn constraints_prevent_switch(
    g: &LGraphArena,
    free_layer: &[NodeId],
    node_index: usize,
    lower_node_index: usize,
) -> bool {
    let upper_node = free_layer[node_index];
    let lower_node = free_layer[lower_node_index];
    have_successor_constraints(g, upper_node, lower_node)
        || have_layout_unit_constraints(g, upper_node, lower_node)
        || are_normal_and_north_south_port_dummy(g, upper_node, lower_node)
}

fn have_successor_constraints(g: &LGraphArena, upper_node: NodeId, lower_node: NodeId) -> bool {
    let constraints = g[upper_node]
        .props
        .get(InternalProperties::IN_LAYER_SUCCESSOR_CONSTRAINTS);
    !constraints.is_empty() && constraints.contains(&lower_node)
}

fn have_layout_unit_constraints(g: &LGraphArena, upper_node: NodeId, lower_node: NodeId) -> bool {
    let neither_node_is_long_edge_dummy = g[upper_node].node_type != NodeType::LongEdge
        && g[lower_node].node_type != NodeType::LongEdge;

    let upper_layout_unit = g[upper_node]
        .props
        .get_opt(InternalProperties::IN_LAYER_LAYOUT_UNIT);
    let lower_layout_unit = g[lower_node]
        .props
        .get_opt(InternalProperties::IN_LAYER_LAYOUT_UNIT);

    let are_in_different_layout_units = upper_layout_unit != lower_layout_unit;

    let mut nodes_have_layout_units = part_of_multi_node_layout_unit(upper_node, upper_layout_unit)
        || part_of_multi_node_layout_unit(lower_node, lower_layout_unit);

    let upper_node_has_northern_edges = has_edges_on_side(g, upper_node, PortSide::North);
    let lower_node_has_southern_edges = has_edges_on_side(g, lower_node, PortSide::South);

    nodes_have_layout_units |= has_edges_on_side(g, upper_node, PortSide::South)
        || has_edges_on_side(g, lower_node, PortSide::North);

    let has_layout_unit_constraint = (nodes_have_layout_units && are_in_different_layout_units)
        || (upper_node_has_northern_edges || lower_node_has_southern_edges);

    neither_node_is_long_edge_dummy && has_layout_unit_constraint
}

fn has_edges_on_side(g: &LGraphArena, node: NodeId, side: PortSide) -> bool {
    for port in g.node_port_side_view_ports(node, side) {
        if g[port].props.has(InternalProperties::PORT_DUMMY)
            || !g.port_connected_edges(port).is_empty()
        {
            return true;
        }
    }
    false
}

fn part_of_multi_node_layout_unit(node: NodeId, layout_unit: Option<NodeId>) -> bool {
    layout_unit.is_some_and(|u| u != node)
}

fn are_normal_and_north_south_port_dummy(
    g: &LGraphArena,
    upper_node: NodeId,
    lower_node: NodeId,
) -> bool {
    is_north_south_port_node(g, upper_node) && is_normal_node(g, lower_node)
        || is_north_south_port_node(g, lower_node) && is_normal_node(g, upper_node)
}

fn is_normal_node(g: &LGraphArena, node: NodeId) -> bool {
    g[node].node_type == NodeType::Normal
}

fn is_north_south_port_node(g: &LGraphArena, node: NodeId) -> bool {
    g[node].node_type == NodeType::NorthSouthPort
}
