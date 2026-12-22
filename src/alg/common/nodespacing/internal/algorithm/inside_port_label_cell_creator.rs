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
// internal/algorithm/InsidePortLabelCellCreator.java. Changes: functions taking the node
// context; the surrounding port margins are never null here (they fall back to the default).

use crate::alg::common::nodespacing::cellsystem::cell::CellId;
use crate::alg::common::nodespacing::cellsystem::container_area::ContainerArea;
use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::java::lang::math;
use crate::java::util::JavaEnum;

/// `createInsidePortLabelCells(nodeContext)`: an atomic cell for the inside port labels of each
/// side, in the node container (north, south) and its middle row (west, east).
pub fn create_inside_port_label_cells(node_context: &mut NodeContext) {
    let node_container = node_context.node_container;
    let middle_row = node_context.node_container_middle_row;
    create_inside_port_label_cell(
        node_context,
        node_container,
        ContainerArea::Begin,
        PortSide::North,
    );
    create_inside_port_label_cell(
        node_context,
        node_container,
        ContainerArea::End,
        PortSide::South,
    );
    create_inside_port_label_cell(
        node_context,
        middle_row,
        ContainerArea::Begin,
        PortSide::West,
    );
    create_inside_port_label_cell(node_context, middle_row, ContainerArea::End, PortSide::East);

    setup_north_or_south_port_label_cell(node_context, PortSide::North);
    setup_north_or_south_port_label_cell(node_context, PortSide::South);
    setup_east_or_west_port_label_cell(node_context, PortSide::East);
    setup_east_or_west_port_label_cell(node_context, PortSide::West);
}

/// `createInsidePortLabelCell(nodeContext, container, containerArea, portSide)`.
fn create_inside_port_label_cell(
    node_context: &mut NodeContext,
    container: CellId,
    container_area: ContainerArea,
    port_side: PortSide,
) {
    let port_label_cell = node_context.cells.new_atomic_cell();
    node_context
        .cells
        .strip_set_cell(container, container_area, port_label_cell);
    node_context.inside_port_label_cells[port_side.ordinal()] = Some(port_label_cell);
}

/// `setupNorthOrSouthPortLabelCell(nodeContext, portSide)`.
fn setup_north_or_south_port_label_cell(node_context: &mut NodeContext, port_side: PortSide) {
    let cell = node_context.inside_port_label_cell(port_side);
    let port_label_spacing_vertical = node_context.port_label_spacing_vertical;
    let surrounding = node_context.surrounding_port_margins;
    let padding = node_context.cells.padding_mut(cell);

    // We only care about the top or bottom padding, depending on the port side
    match port_side {
        PortSide::North => {
            if port_label_spacing_vertical >= 0.0 {
                padding.top = port_label_spacing_vertical;
            }
        }
        PortSide::South => {
            if port_label_spacing_vertical >= 0.0 {
                padding.bottom = port_label_spacing_vertical;
            }
        }
        _ => {}
    }

    // Left and right padding are the surrounding port margins
    padding.left = surrounding.left;
    padding.right = surrounding.right;
}

/// `setupEastOrWestPortLabelCell(nodeContext, portSide)`.
fn setup_east_or_west_port_label_cell(node_context: &mut NodeContext, port_side: PortSide) {
    if node_context
        .port_labels_placement
        .contains(PortLabelPlacement::Inside)
    {
        calculate_width_due_to_labels(node_context, port_side);
    }
    setup_top_and_bottom_padding(node_context, port_side);
}

/// `calculateWidthDueToLabels(nodeContext, portSide)`.
fn calculate_width_due_to_labels(node_context: &mut NodeContext, port_side: PortSide) {
    let the_appropriate_cell = node_context.inside_port_label_cell(port_side);
    let mut min_cell_width = node_context
        .cells
        .atomic(the_appropriate_cell)
        .minimum_content_area_size
        .x;

    for port_context in node_context.port_contexts.get(port_side) {
        if let Some(label_cell) = port_context.port_label_cell {
            min_cell_width = math::max(
                min_cell_width,
                node_context.cells.get_minimum_width(label_cell),
            );
        }
    }
    node_context
        .cells
        .minimum_content_area_size_mut(the_appropriate_cell)
        .x = min_cell_width;

    // If the cell is not empty, it gets padding towards the node's border
    if min_cell_width > 0.0 {
        match port_side {
            PortSide::East => {
                node_context.cells.padding_mut(the_appropriate_cell).right =
                    node_context.port_label_spacing_horizontal;
            }
            PortSide::West => {
                node_context.cells.padding_mut(the_appropriate_cell).left =
                    node_context.port_label_spacing_horizontal;
            }
            _ => {}
        }
    }
}

/// `setupTopAndBottomPadding(nodeContext, portSide)`.
fn setup_top_and_bottom_padding(node_context: &mut NodeContext, port_side: PortSide) {
    let surrounding = node_context.surrounding_port_margins;
    let cell = node_context.inside_port_label_cell(port_side);
    let padding = node_context.cells.padding_mut(cell);
    padding.top = surrounding.top;
    padding.bottom = surrounding.bottom;
}
