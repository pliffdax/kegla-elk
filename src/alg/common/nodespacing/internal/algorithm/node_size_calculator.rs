// Copyright (c) 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// internal/algorithm/NodeSizeCalculator.java. Changes: functions taking the layered graph and
// the node context; the node's graph is the graph adapter's (a node adapted on its own has
// none, where Java would throw a NullPointerException).

use super::node_label_and_size_utilities;
use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::layered::graph::LGraphArena;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::java::lang::math;

/// `nodeContext.node.getGraph().getProperty(NODE_SIZE_FIXED_GRAPH_SIZE)`.
fn fixed_graph_size(g: &LGraphArena, node_context: &NodeContext) -> bool {
    let graph = node_context
        .node
        .get_graph()
        .expect("a node of a graph adapter");
    g[graph].props.get(CoreOptions::NODE_SIZE_FIXED_GRAPH_SIZE)
}

/// `setNodeWidth(nodeContext)`: the node's width from its size constraints, then lays out the
/// node container's children horizontally.
pub fn set_node_width(g: &mut LGraphArena, node_context: &mut NodeContext) {
    let width;

    if node_label_and_size_utilities::are_size_constraints_fixed(node_context) {
        // Simply use the node's current width
        width = node_context.node_size.x;
    } else {
        // Ask the cell system how wide it would like to be
        let mut w = if node_context.topdown_layout {
            math::max(
                node_context.node_size.x,
                node_context
                    .cells
                    .get_minimum_width(node_context.node_container),
            )
        } else {
            node_context
                .cells
                .get_minimum_width(node_context.node_container)
        };

        // If we include node labels and outside node labels are not to overhang, we need to
        // include those as well
        if node_context
            .size_constraints
            .contains(SizeConstraint::NodeLabels)
            && !node_context
                .size_options
                .contains(SizeOptions::OutsideNodeLabelsOverhang)
        {
            w = math::max(
                w,
                node_context
                    .cells
                    .get_minimum_width(node_context.outside_node_label_container(PortSide::North)),
            );
            w = math::max(
                w,
                node_context
                    .cells
                    .get_minimum_width(node_context.outside_node_label_container(PortSide::South)),
            );
        }

        // If the node has a minimum size, respect it
        if let Some(min_node_size) =
            node_label_and_size_utilities::get_minimum_node_size(g, node_context)
        {
            w = math::max(w, min_node_size.x);
        }
        width = w;
    }

    // Set the node's width
    if fixed_graph_size(g, node_context) {
        node_context.node_size.x = math::max(node_context.node_size.x, width);
    } else {
        node_context.node_size.x = width;
    }

    // Set the cell system's width and tell it to compute horizontal coordinates and widths
    let node_cell_rectangle = node_context
        .cells
        .cell_rectangle_mut(node_context.node_container);
    node_cell_rectangle.x = 0.0;
    node_cell_rectangle.width = width;
    node_context
        .cells
        .layout_children_horizontally(node_context.node_container);
}

/// `setNodeHeight(nodeContext)`: the node's height from its size constraints, then lays out the
/// node container's children vertically.
pub fn set_node_height(g: &mut LGraphArena, node_context: &mut NodeContext) {
    let height;

    if node_label_and_size_utilities::are_size_constraints_fixed(node_context) {
        // Simply use the node's current height
        height = node_context.node_size.y;
    } else {
        // Ask the cell system how high it would like to be
        let mut h = if node_context.topdown_layout {
            math::max(
                node_context.node_size.y,
                node_context
                    .cells
                    .get_minimum_height(node_context.node_container),
            )
        } else {
            node_context
                .cells
                .get_minimum_height(node_context.node_container)
        };

        // If we include node labels and outside node labels are not to overhang, we need to
        // include those as well
        if node_context
            .size_constraints
            .contains(SizeConstraint::NodeLabels)
            && !node_context
                .size_options
                .contains(SizeOptions::OutsideNodeLabelsOverhang)
        {
            h = math::max(
                h,
                node_context
                    .cells
                    .get_minimum_height(node_context.outside_node_label_container(PortSide::East)),
            );
            h = math::max(
                h,
                node_context
                    .cells
                    .get_minimum_height(node_context.outside_node_label_container(PortSide::West)),
            );
        }

        // If the node has a minimum size, respect it
        if let Some(min_node_size) =
            node_label_and_size_utilities::get_minimum_node_size(g, node_context)
        {
            h = math::max(h, min_node_size.y);
        }

        // With fixed port positions, the eastern and western ports did not contribute to the
        // cell system's height
        if node_context
            .size_constraints
            .contains(SizeConstraint::Ports)
            && (node_context.port_constraints == PortConstraints::FixedRatio
                || node_context.port_constraints == PortConstraints::FixedPos)
        {
            h = math::max(
                h,
                node_context
                    .cells
                    .get_minimum_height(node_context.inside_port_label_cell(PortSide::East)),
            );
            h = math::max(
                h,
                node_context
                    .cells
                    .get_minimum_height(node_context.inside_port_label_cell(PortSide::West)),
            );
        }
        height = h;
    }

    // Set the node's height
    if fixed_graph_size(g, node_context) {
        node_context.node_size.y = math::max(node_context.node_size.y, height);
    } else {
        node_context.node_size.y = height;
    }

    // Set the cell system's height and tell it to compute vertical coordinates and heights
    let node_cell_rectangle = node_context
        .cells
        .cell_rectangle_mut(node_context.node_container);
    node_cell_rectangle.y = 0.0;
    node_cell_rectangle.height = height;
    node_context
        .cells
        .layout_children_vertically(node_context.node_container);
}
