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
// internal/algorithm/PortPlacementCalculator.java. Changes: functions taking the layered graph
// and the node context; `PORT_RATIO_OR_POSITION` is the property constant ELK Layered's
// `InternalProperties` takes over (one slot, see graph::properties).

pub use crate::alg::layered::options::internal_properties::PORT_RATIO_OR_POSITION;

use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::common::nodespacing::internal::port_context::PortContext;
use crate::alg::layered::graph::LGraphArena;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::port_alignment::PortAlignment;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_options::SizeOptions;
use crate::java::lang::math;

/// `placeHorizontalPorts(nodeContext)`: the northern and southern ports.
pub fn place_horizontal_ports(g: &LGraphArena, node_context: &mut NodeContext) {
    match node_context.port_constraints {
        PortConstraints::FixedPos => {
            place_horizontal_fixed_pos_ports(g, node_context, PortSide::North);
            place_horizontal_fixed_pos_ports(g, node_context, PortSide::South);
        }
        PortConstraints::FixedRatio => {
            place_horizontal_fixed_ratio_ports(g, node_context, PortSide::North);
            place_horizontal_fixed_ratio_ports(g, node_context, PortSide::South);
        }
        _ => {
            place_horizontal_free_ports(g, node_context, PortSide::North);
            place_horizontal_free_ports(g, node_context, PortSide::South);
        }
    }
}

/// `placeHorizontalFixedPosPorts(nodeContext, portSide)`: only the y coordinate.
fn place_horizontal_fixed_pos_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    for port_context in node_context.port_contexts.get_mut(port_side) {
        port_context.port_position.y = calculate_horizontal_port_y_coordinate(g, port_context);
    }
}

/// `placeHorizontalFixedRatioPorts(nodeContext, portSide)`.
fn place_horizontal_fixed_ratio_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let node_width = node_context.node_size.x;
    for port_context in node_context.port_contexts.get_mut(port_side) {
        port_context.port_position.x =
            node_width * port_context.port.props(g).get(PORT_RATIO_OR_POSITION);
        port_context.port_position.y = calculate_horizontal_port_y_coordinate(g, port_context);
    }
}

/// `placeHorizontalFreePorts(nodeContext, portSide)`: the ports along the inside port label
/// cell of the side, by the side's port alignment.
fn place_horizontal_free_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    // If there are no ports on that side, skip
    if node_context.port_contexts.get(port_side).is_empty() {
        return;
    }

    // We need the width of the inside port label cell, its padding, and its content size
    let inside_port_label_cell = node_context.inside_port_label_cell(port_side);
    let inside_port_label_cell_rectangle =
        *node_context.cells.cell_rectangle(inside_port_label_cell);
    let inside_port_label_cell_padding = *node_context.cells.padding(inside_port_label_cell);

    let mut port_alignment = node_context.get_port_alignment(g, port_side);
    let available_space = inside_port_label_cell_rectangle.width
        - inside_port_label_cell_padding.left
        - inside_port_label_cell_padding.right;
    let mut calculated_port_placement_width = node_context
        .cells
        .atomic(inside_port_label_cell)
        .minimum_content_area_size
        .x;
    let mut current_x_pos =
        inside_port_label_cell_rectangle.x + inside_port_label_cell_padding.left;
    let mut space_between_ports = node_context.port_port_spacing;
    let count = node_context.port_contexts.get(port_side).len();

    // A single port with distributed or justified alignment is centred
    if (port_alignment == PortAlignment::Distributed || port_alignment == PortAlignment::Justified)
        && count == 1
    {
        calculated_port_placement_width = modified_port_placement_size(
            node_context,
            port_alignment,
            calculated_port_placement_width,
        );
        port_alignment = PortAlignment::Center;
    }

    if available_space < calculated_port_placement_width
        && !node_context
            .size_options
            .contains(SizeOptions::PortsOverhang)
    {
        // The ports do not fit and may not overhang: shrink the space between them
        if port_alignment == PortAlignment::Distributed {
            space_between_ports +=
                (available_space - calculated_port_placement_width) / (count + 1) as f64;
            current_x_pos += space_between_ports;
        } else {
            space_between_ports +=
                (available_space - calculated_port_placement_width) / (count - 1) as f64;
        }
    } else {
        // The ports fit, or may overhang: centre them if they overhang
        if available_space < calculated_port_placement_width {
            calculated_port_placement_width = modified_port_placement_size(
                node_context,
                port_alignment,
                calculated_port_placement_width,
            );
            port_alignment = PortAlignment::Center;
        }

        match port_alignment {
            PortAlignment::Begin => {}
            PortAlignment::Center => {
                current_x_pos += (available_space - calculated_port_placement_width) / 2.0;
            }
            PortAlignment::End => {
                current_x_pos += available_space - calculated_port_placement_width;
            }
            PortAlignment::Distributed => {
                let additional_space_between_ports =
                    (available_space - calculated_port_placement_width) / (count + 1) as f64;
                space_between_ports += math::max(0.0, additional_space_between_ports);
                current_x_pos += space_between_ports;
            }
            PortAlignment::Justified => {
                let additional_space_between_ports =
                    (available_space - calculated_port_placement_width) / (count - 1) as f64;
                space_between_ports += math::max(0.0, additional_space_between_ports);
            }
        }
    }

    // Iterate over all ports and place them
    for port_context in node_context.port_contexts.get_mut(port_side) {
        port_context.port_position.x = current_x_pos + port_context.port_margin.left;
        port_context.port_position.y = calculate_horizontal_port_y_coordinate(g, port_context);

        current_x_pos += port_context.port_margin.left
            + port_context.port.get_size(g).x
            + port_context.port_margin.right
            + space_between_ports;
    }
}

/// `calculateHorizontalPortYCoordinate(portContext)`: above the node for a northern port, at the
/// bottom border (moved down later) for a southern one, shifted by the port's border offset.
fn calculate_horizontal_port_y_coordinate(g: &LGraphArena, port_context: &PortContext) -> f64 {
    let port = &port_context.port;
    let side = port.get_side(g);
    if let Some(offset) = port.props(g).get_opt(CoreOptions::PORT_BORDER_OFFSET) {
        if side == PortSide::North {
            -port.get_size(g).y - offset
        } else {
            offset
        }
    } else if side == PortSide::North {
        -port.get_size(g).y
    } else {
        0.0
    }
}

/// `placeVerticalPorts(nodeContext)`: the eastern and western ports.
pub fn place_vertical_ports(g: &LGraphArena, node_context: &mut NodeContext) {
    match node_context.port_constraints {
        PortConstraints::FixedPos => {
            place_vertical_fixed_pos_ports(g, node_context, PortSide::East);
            place_vertical_fixed_pos_ports(g, node_context, PortSide::West);
        }
        PortConstraints::FixedRatio => {
            place_vertical_fixed_ratio_ports(g, node_context, PortSide::East);
            place_vertical_fixed_ratio_ports(g, node_context, PortSide::West);
        }
        _ => {
            place_vertical_free_ports(g, node_context, PortSide::East);
            place_vertical_free_ports(g, node_context, PortSide::West);
        }
    }
}

/// `placeVerticalFixedPosPorts(nodeContext, portSide)`: only the x coordinate.
fn place_vertical_fixed_pos_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let node_width = node_context.node_size.x;
    for port_context in node_context.port_contexts.get_mut(port_side) {
        port_context.port_position.x =
            calculate_vertical_port_x_coordinate(g, port_context, node_width);
    }
}

/// `placeVerticalFixedRatioPorts(nodeContext, portSide)`.
fn place_vertical_fixed_ratio_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let node_size = node_context.node_size;
    for port_context in node_context.port_contexts.get_mut(port_side) {
        port_context.port_position.x =
            calculate_vertical_port_x_coordinate(g, port_context, node_size.x);
        port_context.port_position.y =
            node_size.y * port_context.port.props(g).get(PORT_RATIO_OR_POSITION);
    }
}

/// `placeVerticalFreePorts(nodeContext, portSide)`: the ports along the inside port label cell
/// of the side, by the side's port alignment.
fn place_vertical_free_ports(g: &LGraphArena, node_context: &mut NodeContext, port_side: PortSide) {
    // If there are no ports on that side, skip
    if node_context.port_contexts.get(port_side).is_empty() {
        return;
    }

    // We need the height of the inside port label cell, its padding, and its content size
    let inside_port_label_cell = node_context.inside_port_label_cell(port_side);
    let inside_port_label_cell_rectangle =
        *node_context.cells.cell_rectangle(inside_port_label_cell);
    let inside_port_label_cell_padding = *node_context.cells.padding(inside_port_label_cell);

    let mut port_alignment = node_context.get_port_alignment(g, port_side);
    let available_space = inside_port_label_cell_rectangle.height
        - inside_port_label_cell_padding.top
        - inside_port_label_cell_padding.bottom;
    let mut calculated_port_placement_height = node_context
        .cells
        .atomic(inside_port_label_cell)
        .minimum_content_area_size
        .y;
    let mut current_y_pos = inside_port_label_cell_rectangle.y + inside_port_label_cell_padding.top;
    let mut space_between_ports = node_context.port_port_spacing;
    let node_width = node_context.node_size.x;
    let count = node_context.port_contexts.get(port_side).len();

    // A single port with distributed or justified alignment is centred
    if (port_alignment == PortAlignment::Distributed || port_alignment == PortAlignment::Justified)
        && count == 1
    {
        calculated_port_placement_height = modified_port_placement_size(
            node_context,
            port_alignment,
            calculated_port_placement_height,
        );
        port_alignment = PortAlignment::Center;
    }

    if available_space < calculated_port_placement_height
        && !node_context
            .size_options
            .contains(SizeOptions::PortsOverhang)
    {
        // The ports do not fit and may not overhang: shrink the space between them
        if port_alignment == PortAlignment::Distributed {
            space_between_ports +=
                (available_space - calculated_port_placement_height) / (count + 1) as f64;
            current_y_pos += space_between_ports;
        } else {
            space_between_ports +=
                (available_space - calculated_port_placement_height) / (count - 1) as f64;
        }
    } else {
        // The ports fit, or may overhang: centre them if they overhang
        if available_space < calculated_port_placement_height {
            calculated_port_placement_height = modified_port_placement_size(
                node_context,
                port_alignment,
                calculated_port_placement_height,
            );
            port_alignment = PortAlignment::Center;
        }

        match port_alignment {
            PortAlignment::Begin => {}
            PortAlignment::Center => {
                current_y_pos += (available_space - calculated_port_placement_height) / 2.0;
            }
            PortAlignment::End => {
                current_y_pos += available_space - calculated_port_placement_height;
            }
            PortAlignment::Distributed => {
                let additional_space_between_ports =
                    (available_space - calculated_port_placement_height) / (count + 1) as f64;
                space_between_ports += math::max(0.0, additional_space_between_ports);
                current_y_pos += space_between_ports;
            }
            PortAlignment::Justified => {
                let additional_space_between_ports =
                    (available_space - calculated_port_placement_height) / (count - 1) as f64;
                space_between_ports += math::max(0.0, additional_space_between_ports);
            }
        }
    }

    // Iterate over all ports and place them
    for port_context in node_context.port_contexts.get_mut(port_side) {
        port_context.port_position.x =
            calculate_vertical_port_x_coordinate(g, port_context, node_width);
        port_context.port_position.y = current_y_pos + port_context.port_margin.top;

        current_y_pos += port_context.port_margin.top
            + port_context.port.get_size(g).y
            + port_context.port_margin.bottom
            + space_between_ports;
    }
}

/// `calculateVerticalPortXCoordinate(portContext, nodeWidth)`: left of the node for a western
/// port, at its right border for an eastern one, shifted by the port's border offset.
fn calculate_vertical_port_x_coordinate(
    g: &LGraphArena,
    port_context: &PortContext,
    node_width: f64,
) -> f64 {
    let port = &port_context.port;
    let side = port.get_side(g);
    if let Some(offset) = port.props(g).get_opt(CoreOptions::PORT_BORDER_OFFSET) {
        if side == PortSide::West {
            -port.get_size(g).x - offset
        } else {
            node_width + offset
        }
    } else if side == PortSide::West {
        -port.get_size(g).x
    } else {
        node_width
    }
}

/// `modifiedPortPlacementSize(nodeContext, oldPortAlignment, currentPortPlacementSize)`: without
/// the spacing before the first and after the last port that distributed alignment adds.
fn modified_port_placement_size(
    node_context: &NodeContext,
    old_port_alignment: PortAlignment,
    current_port_placement_size: f64,
) -> f64 {
    if old_port_alignment == PortAlignment::Distributed {
        current_port_placement_size - 2.0 * node_context.port_port_spacing
    } else {
        current_port_placement_size
    }
}
