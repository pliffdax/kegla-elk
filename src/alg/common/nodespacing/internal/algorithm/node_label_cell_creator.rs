// Copyright (c) 2017, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// internal/algorithm/NodeLabelCellCreator.java. Changes: functions taking the layered graph and
// the node context.

use crate::alg::common::nodespacing::cellsystem::cell::CellId;
use crate::alg::common::nodespacing::cellsystem::container_area::ContainerArea;
use crate::alg::common::nodespacing::cellsystem::strip_container_cell::Strip;
use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::common::nodespacing::internal::node_label_location::NodeLabelLocation;
use crate::alg::layered::graph::l_graph_adapters::LLabelAdapter;
use crate::alg::layered::graph::LGraphArena;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_options::SizeOptions;
use crate::java::util::JavaEnum;

/// `createNodeLabelCells(nodeContext, onlyInside, horizontalLayoutMode)`: the containers for
/// node labels, and a label cell for each location a label of the node goes to.
pub fn create_node_label_cells(
    g: &mut LGraphArena,
    node_context: &mut NodeContext,
    only_inside: bool,
    horizontal_layout_mode: bool,
) {
    // Create all the label containers
    create_node_label_cell_containers(node_context, only_inside);

    // Handle each of the node's labels
    for label in node_context.node.get_labels(g) {
        handle_node_label(g, node_context, label, only_inside, horizontal_layout_mode);
    }
}

/// `handleNodeLabel(nodeContext, label, onlyInside, horizontalLayoutMode)`.
fn handle_node_label(
    g: &mut LGraphArena,
    node_context: &mut NodeContext,
    label: LLabelAdapter,
    only_inside: bool,
    horizontal_layout_mode: bool,
) {
    // Find the effective label placement
    let label_placement = if label.props(g).has(CoreOptions::NODE_LABELS_PLACEMENT) {
        label.props(g).get(CoreOptions::NODE_LABELS_PLACEMENT)
    } else {
        node_context.node_label_placement
    };

    // Retrieve the appropriate label cell, creating one if necessary
    let label_location = NodeLabelLocation::from_node_label_placement(&label_placement);

    // If the label has its location fixed, we will ignore it
    if label_location == NodeLabelLocation::Undefined {
        return;
    }

    // If only inside labels should be processed, we need to check that as well
    if only_inside && !label_location.is_inside_location() {
        return;
    }

    let cell = retrieve_node_label_cell(node_context, label_location, horizontal_layout_mode);
    node_context.cells.label_cell_add_label(g, cell, label);
}

/// `createNodeLabelCellContainers(nodeContext, onlyInside)`.
fn create_node_label_cell_containers(node_context: &mut NodeContext, only_inside: bool) {
    let symmetry = !node_context
        .size_options
        .contains(SizeOptions::Asymmetrical);
    let tabular_node_labels = node_context
        .size_options
        .contains(SizeOptions::ForceTabularNodeLabels);

    // Inside container
    let inside = node_context.cells.new_grid_container_cell(
        tabular_node_labels,
        symmetry,
        node_context.label_cell_spacing,
    );
    node_context.inside_node_label_container = Some(inside);
    // (the padding is never null in the reached code: getIndividualOrInherited falls back to
    // the default)
    let padding = node_context.node_labels_padding;
    node_context.cells.padding_mut(inside).copy(&padding);
    node_context.cells.strip_set_cell(
        node_context.node_container_middle_row,
        ContainerArea::Center,
        inside,
    );

    // Outside containers, if requested
    if !only_inside {
        let north_container = node_context.cells.new_strip_container_cell(
            Strip::Horizontal,
            symmetry,
            node_context.label_cell_spacing,
        );
        node_context.cells.padding_mut(north_container).bottom = node_context.node_label_spacing;
        node_context.outside_node_label_containers[PortSide::North.ordinal()] =
            Some(north_container);

        let south_container = node_context.cells.new_strip_container_cell(
            Strip::Horizontal,
            symmetry,
            node_context.label_cell_spacing,
        );
        node_context.cells.padding_mut(south_container).top = node_context.node_label_spacing;
        node_context.outside_node_label_containers[PortSide::South.ordinal()] =
            Some(south_container);

        let west_container = node_context.cells.new_strip_container_cell(
            Strip::Vertical,
            symmetry,
            node_context.label_cell_spacing,
        );
        node_context.cells.padding_mut(west_container).right = node_context.node_label_spacing;
        node_context.outside_node_label_containers[PortSide::West.ordinal()] = Some(west_container);

        let east_container = node_context.cells.new_strip_container_cell(
            Strip::Vertical,
            symmetry,
            node_context.label_cell_spacing,
        );
        node_context.cells.padding_mut(east_container).left = node_context.node_label_spacing;
        node_context.outside_node_label_containers[PortSide::East.ordinal()] = Some(east_container);
    }
}

/// `retrieveNodeLabelCell(nodeContext, nodeLabelLocation, horizontalLayoutMode)`: the label cell
/// of the location, made and put into its container the first time.
fn retrieve_node_label_cell(
    node_context: &mut NodeContext,
    node_label_location: NodeLabelLocation,
    horizontal_layout_mode: bool,
) -> CellId {
    if let Some(cell) = node_context.node_label_cells[node_label_location.ordinal()] {
        return cell;
    }

    let node_label_cell = node_context.cells.new_label_cell_at(
        node_context.label_label_spacing,
        node_label_location,
        horizontal_layout_mode,
    );
    node_context.node_label_cells[node_label_location.ordinal()] = Some(node_label_cell);

    // Find the appropriate container to add the cell to
    if node_label_location.is_inside_location() {
        let inside = node_context.inside_node_label_container();
        node_context.cells.grid_set_cell(
            inside,
            node_label_location.container_row().expect("a row"),
            node_label_location.container_column().expect("a column"),
            node_label_cell,
        );
    } else {
        let outside_side = node_label_location.outside_side();
        let container_cell = node_context.outside_node_label_container(outside_side);

        match outside_side {
            PortSide::North | PortSide::South => {
                node_context
                    .cells
                    .set_contributes_to_minimum_height(node_label_cell, true);
                node_context.cells.strip_set_cell(
                    container_cell,
                    node_label_location.container_column().expect("a column"),
                    node_label_cell,
                );
            }
            PortSide::West | PortSide::East => {
                node_context
                    .cells
                    .set_contributes_to_minimum_width(node_label_cell, true);
                node_context.cells.strip_set_cell(
                    container_cell,
                    node_label_location.container_row().expect("a row"),
                    node_label_cell,
                );
            }
            PortSide::Undefined => {}
        }
    }

    node_label_cell
}
