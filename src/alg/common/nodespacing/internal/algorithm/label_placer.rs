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
// internal/algorithm/LabelPlacer.java. Changes: functions taking the layered graph and the node
// context.

use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::layered::graph::LGraphArena;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_options::SizeOptions;
use crate::java::lang::math;

/// `placeLabels(nodeContext)`: positions the outside node label containers, then applies the
/// layout of every node label cell and every port label cell.
pub fn place_labels(g: &mut LGraphArena, node_context: &mut NodeContext) {
    // Place all (outer) node label containers (inner ones have already been placed)
    place_outer_node_label_containers(node_context);

    // Apply the layout of all node label cells, in the order of their locations
    for cell in node_context.node_label_cells.iter().flatten() {
        node_context.cells.label_cell_apply_label_layout(g, *cell);
    }

    // Apply the layout of all port label cells
    for port_context in node_context.port_contexts.values() {
        if let Some(cell) = port_context.port_label_cell {
            node_context.cells.label_cell_apply_label_layout(g, cell);
        }
    }
}

/// `placeOuterNodeLabelContainers(nodeContext)`.
fn place_outer_node_label_containers(node_context: &mut NodeContext) {
    let outer_node_labels_overhang = node_context
        .size_options
        .contains(SizeOptions::OutsideNodeLabelsOverhang);

    place_horizontal_outer_node_label_container(
        node_context,
        outer_node_labels_overhang,
        PortSide::North,
    );
    place_horizontal_outer_node_label_container(
        node_context,
        outer_node_labels_overhang,
        PortSide::South,
    );
    place_vertical_outer_node_label_container(
        node_context,
        outer_node_labels_overhang,
        PortSide::East,
    );
    place_vertical_outer_node_label_container(
        node_context,
        outer_node_labels_overhang,
        PortSide::West,
    );
}

/// `placeHorizontalOuterNodeLabelContainer(nodeContext, outerNodeLabelsOverhang, portSide)`.
fn place_horizontal_outer_node_label_container(
    node_context: &mut NodeContext,
    outer_node_labels_overhang: bool,
    port_side: PortSide,
) {
    let node_size = node_context.node_size;
    let node_label_container = node_context.outside_node_label_container(port_side);
    let min_width = node_context.cells.get_minimum_width(node_label_container);
    let min_height = node_context.cells.get_minimum_height(node_label_container);
    let node_label_container_rect = node_context.cells.cell_rectangle_mut(node_label_container);

    // Set the container's size to its minimum size
    node_label_container_rect.width = min_width;
    node_label_container_rect.height = min_height;

    // The container is at least as wide as the node, and at most as wide unless it may overhang
    node_label_container_rect.width = math::max(node_label_container_rect.width, node_size.x);
    if node_label_container_rect.width > node_size.x && !outer_node_labels_overhang {
        node_label_container_rect.width = node_size.x;
    }

    // Centre it horizontally
    node_label_container_rect.x = -(node_label_container_rect.width - node_size.x) / 2.0;

    // Place it above or below the node
    match port_side {
        PortSide::North => {
            node_label_container_rect.y = -node_label_container_rect.height;
        }
        PortSide::South => {
            node_label_container_rect.y = node_size.y;
        }
        _ => {}
    }

    // Layout the container's children
    node_context
        .cells
        .layout_children_horizontally(node_label_container);
    node_context
        .cells
        .layout_children_vertically(node_label_container);
}

/// `placeVerticalOuterNodeLabelContainer(nodeContext, outerNodeLabelsOverhang, portSide)`.
fn place_vertical_outer_node_label_container(
    node_context: &mut NodeContext,
    outer_node_labels_overhang: bool,
    port_side: PortSide,
) {
    let node_size = node_context.node_size;
    let node_label_container = node_context.outside_node_label_container(port_side);
    let min_width = node_context.cells.get_minimum_width(node_label_container);
    let min_height = node_context.cells.get_minimum_height(node_label_container);
    let node_label_container_rect = node_context.cells.cell_rectangle_mut(node_label_container);

    // Set the container's size to its minimum size
    node_label_container_rect.width = min_width;
    node_label_container_rect.height = min_height;

    // The container is at least as high as the node, and at most as high unless it may overhang
    node_label_container_rect.height = math::max(node_label_container_rect.height, node_size.y);
    if node_label_container_rect.height > node_size.y && !outer_node_labels_overhang {
        node_label_container_rect.height = node_size.y;
    }

    // Centre it vertically
    node_label_container_rect.y = -(node_label_container_rect.height - node_size.y) / 2.0;

    // Place it left or right of the node
    match port_side {
        PortSide::West => {
            node_label_container_rect.x = -node_label_container_rect.width;
        }
        PortSide::East => {
            node_label_container_rect.x = node_size.x;
        }
        _ => {}
    }

    // Layout the container's children
    node_context
        .cells
        .layout_children_horizontally(node_label_container);
    node_context
        .cells
        .layout_children_vertically(node_label_container);
}
