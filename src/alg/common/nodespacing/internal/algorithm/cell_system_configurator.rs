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
// internal/algorithm/CellSystemConfigurator.java. Changes: functions taking the node context.

use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::common::nodespacing::internal::node_label_location::NodeLabelLocation;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::java::lang::math;
use crate::java::util::JavaEnum;

/// `configureCellSystemSizeContributions(nodeContext)`: which cells contribute to the node's
/// minimum size, from its size constraints.
pub fn configure_cell_system_size_contributions(node_context: &mut NodeContext) {
    // If the node has fixed size constraints, there's nothing to do
    if node_context.size_constraints.is_empty() {
        return;
    }

    let north = node_context.inside_port_label_cell(PortSide::North);
    let south = node_context.inside_port_label_cell(PortSide::South);
    let east = node_context.inside_port_label_cell(PortSide::East);
    let west = node_context.inside_port_label_cell(PortSide::West);
    let middle_row = node_context.node_container_middle_row;
    let cells = &mut node_context.cells;

    // Ports and port labels
    if node_context
        .size_constraints
        .contains(SizeConstraint::Ports)
    {
        cells.set_contributes_to_minimum_width(north, true);
        cells.set_contributes_to_minimum_width(south, true);

        // Eastern and western ports contribute to the height only if they are placed freely
        let free_port_placement = node_context.port_constraints != PortConstraints::FixedRatio
            && node_context.port_constraints != PortConstraints::FixedPos;
        cells.set_contributes_to_minimum_height(east, free_port_placement);
        cells.set_contributes_to_minimum_height(west, free_port_placement);
        cells.set_contributes_to_minimum_height(middle_row, free_port_placement);

        if node_context
            .size_constraints
            .contains(SizeConstraint::PortLabels)
        {
            cells.set_contributes_to_minimum_height(north, true);
            cells.set_contributes_to_minimum_height(south, true);
            cells.set_contributes_to_minimum_width(east, true);
            cells.set_contributes_to_minimum_width(west, true);
            cells.set_contributes_to_minimum_width(middle_row, true);
        }
    }

    // Node labels
    if node_context
        .size_constraints
        .contains(SizeConstraint::NodeLabels)
    {
        let inside = node_context
            .inside_node_label_container
            .expect("the inside node label container");
        cells.set_contributes_to_minimum_height(inside, true);
        cells.set_contributes_to_minimum_width(inside, true);
        cells.set_contributes_to_minimum_height(middle_row, true);
        cells.set_contributes_to_minimum_width(middle_row, true);

        let overhang = node_context
            .size_options
            .contains(SizeOptions::OutsideNodeLabelsOverhang);
        for &location in NodeLabelLocation::VALUES {
            if let Some(label_cell) = node_context.node_label_cells[location.ordinal()] {
                if location.is_inside_location() {
                    cells.set_contributes_to_minimum_height(label_cell, true);
                    cells.set_contributes_to_minimum_width(label_cell, true);
                } else {
                    cells.set_contributes_to_minimum_height(label_cell, !overhang);
                    cells.set_contributes_to_minimum_width(label_cell, !overhang);
                }
            }
        }
    }

    // A minimum size that accounts for the padding is the client area's
    if node_context
        .size_constraints
        .contains(SizeConstraint::MinimumSize)
        && node_context
            .size_options
            .contains(SizeOptions::MinimumSizeAccountsForPadding)
    {
        cells.set_contributes_to_minimum_height(middle_row, true);
        cells.set_contributes_to_minimum_height(middle_row, true);

        let inside = node_context
            .inside_node_label_container
            .expect("the inside node label container");
        if !cells.is_contributing_to_minimum_height(inside) {
            cells.set_contributes_to_minimum_height(inside, true);
            cells.set_contributes_to_minimum_width(inside, true);
            cells.grid_set_only_center_cell_contributes_to_minimum_size(inside, true);
        }
    }
}

/// `updateVerticalInsidePortLabelCellPadding(nodeContext)`: the top and bottom padding of the
/// eastern and western inside port label cells, less what the northern and southern cells
/// already take.
pub fn update_vertical_inside_port_label_cell_padding(node_context: &mut NodeContext) {
    // With fixed port positions, the cells have no padding to update
    if node_context.port_constraints == PortConstraints::FixedRatio
        || node_context.port_constraints == PortConstraints::FixedPos
    {
        return;
    }

    let north = node_context.inside_port_label_cell(PortSide::North);
    let south = node_context.inside_port_label_cell(PortSide::South);
    let east_cell = node_context.inside_port_label_cell(PortSide::East);
    let west_cell = node_context.inside_port_label_cell(PortSide::West);
    let cells = &mut node_context.cells;

    let top_border_offset = cells.padding(node_context.node_container).top
        + cells.get_minimum_height(north)
        + node_context.label_cell_spacing;
    let bottom_border_offset = cells.padding(node_context.node_container).bottom
        + cells.get_minimum_height(south)
        + node_context.label_cell_spacing;

    let mut top_padding = math::max(0.0, cells.padding(east_cell).top - top_border_offset);
    top_padding = math::max(
        top_padding,
        cells.padding(west_cell).top - top_border_offset,
    );

    let mut bottom_padding = math::max(0.0, cells.padding(east_cell).bottom - bottom_border_offset);
    bottom_padding = math::max(
        bottom_padding,
        cells.padding(west_cell).bottom - bottom_border_offset,
    );

    cells.padding_mut(east_cell).top = top_padding;
    cells.padding_mut(west_cell).top = top_padding;
    cells.padding_mut(east_cell).bottom = bottom_padding;
    cells.padding_mut(west_cell).bottom = bottom_padding;
}
