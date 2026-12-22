// Copyright (c) 2017, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// internal/algorithm/VerticalPortPlacementSizeCalculator.java. Changes: functions taking the
// layered graph and the node context; the surrounding port margins are never null here (they
// fall back to the default), so the null checks are left out.

use super::horizontal_port_placement_size_calculator::min_size_required_to_respect_spacing;
use crate::alg::common::nodespacing::internal::algorithm::port_placement_calculator::PORT_RATIO_OR_POSITION;
use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::common::nodespacing::internal::port_context::PortContext;
use crate::alg::layered::graph::LGraphArena;
use crate::core::options::port_alignment::PortAlignment;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::core::util::elk_util;
use crate::java::lang::math;

/// `calculateVerticalPortPlacementSize(nodeContext)`: the height the eastern and western ports
/// need, as the minimum content height of the inside port label cells of those sides.
pub fn calculate_vertical_port_placement_size(g: &mut LGraphArena, node_context: &mut NodeContext) {
    match node_context.port_constraints {
        PortConstraints::FixedPos => {
            calculate_vertical_node_size_required_by_fixed_pos_ports(
                g,
                node_context,
                PortSide::East,
            );
            calculate_vertical_node_size_required_by_fixed_pos_ports(
                g,
                node_context,
                PortSide::West,
            );
        }
        PortConstraints::FixedRatio => {
            calculate_vertical_node_size_required_by_fixed_ratio_ports(
                g,
                node_context,
                PortSide::East,
            );
            calculate_vertical_node_size_required_by_fixed_ratio_ports(
                g,
                node_context,
                PortSide::West,
            );
        }
        _ => {
            calculate_vertical_node_size_required_by_free_ports(g, node_context, PortSide::East);
            calculate_vertical_node_size_required_by_free_ports(g, node_context, PortSide::West);
        }
    }
}

/// `calculateVerticalNodeSizeRequiredByFixedPosPorts(nodeContext, portSide)`.
fn calculate_vertical_node_size_required_by_fixed_pos_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let mut bottommost_port_border = 0.0;
    for port_context in node_context.port_contexts.get(port_side) {
        bottommost_port_border = math::max(
            bottommost_port_border,
            port_context.port_position.y + port_context.port.get_size(g).y,
        );
    }

    let cell = node_context.inside_port_label_cell(port_side);
    node_context.cells.padding_mut(cell).top = 0.0;
    node_context.cells.minimum_content_area_size_mut(cell).y = bottommost_port_border;
}

/// `calculateVerticalNodeSizeRequiredByFixedRatioPorts(nodeContext, portSide)`.
fn calculate_vertical_node_size_required_by_fixed_ratio_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let cell = node_context.inside_port_label_cell(port_side);
    let count = node_context.port_contexts.get(port_side).len();

    // If we don't have any ports on this side, set the padding to zero
    if count == 0 {
        node_context.cells.padding_mut(cell).top = 0.0;
        node_context.cells.padding_mut(cell).bottom = 0.0;
        return;
    }

    let port_labels_inside = node_context
        .port_labels_placement
        .contains(PortLabelPlacement::Inside);
    let mut min_height = 0.0;

    // Calculate the port margins
    if node_context
        .size_constraints
        .contains(SizeConstraint::PortLabels)
    {
        setup_port_margins(g, node_context, port_side);
    }

    let contexts = node_context.port_contexts.get(port_side);
    let mut previous: Option<usize> = None;
    let mut previous_port_ratio = 0.0;
    let mut previous_port_height = 0.0;

    for current in 0..count {
        let current_port_ratio = contexts[current].port.props(g).get(PORT_RATIO_OR_POSITION);
        let current_port_height = contexts[current].port.get_size(g).y;

        match previous {
            None => {
                // This is the first port, so we need to respect the top surrounding port margin
                if node_context.surrounding_port_margins.top > 0.0 {
                    min_height = math::max(
                        min_height,
                        min_size_required_to_respect_spacing(
                            node_context.surrounding_port_margins.top
                                + contexts[current].port_margin.top,
                            0.0,
                            current_port_ratio,
                        ),
                    );
                }
            }
            Some(previous) => {
                // This is not the first port, so we need to respect the port spacing
                let required_space = previous_port_height
                    + contexts[previous].port_margin.bottom
                    + node_context.port_port_spacing
                    + contexts[current].port_margin.top;
                min_height = math::max(
                    min_height,
                    min_size_required_to_respect_spacing(
                        required_space,
                        previous_port_ratio,
                        current_port_ratio,
                    ),
                );
            }
        }

        previous = Some(current);
        previous_port_ratio = current_port_ratio;
        previous_port_height = current_port_height;
    }

    // Take the bottom surrounding port margin into account
    if node_context.surrounding_port_margins.bottom > 0.0 {
        let mut required_space =
            previous_port_height + node_context.surrounding_port_margins.bottom;
        if port_labels_inside {
            required_space += contexts[previous.expect("a port")].port_margin.bottom;
        }

        min_height = math::max(
            min_height,
            min_size_required_to_respect_spacing(required_space, previous_port_ratio, 1.0),
        );
    }

    // Set the height of the inside port label cell
    node_context.cells.padding_mut(cell).top = 0.0;
    node_context.cells.minimum_content_area_size_mut(cell).y = min_height;
}

/// `calculateVerticalNodeSizeRequiredByFreePorts(nodeContext, portSide)`.
fn calculate_vertical_node_size_required_by_free_ports(
    g: &mut LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let cell = node_context.inside_port_label_cell(port_side);

    // If we don't have any ports on this side, set the padding to zero
    if node_context.port_contexts.get(port_side).is_empty() {
        node_context.cells.padding_mut(cell).top = 0.0;
        node_context.cells.padding_mut(cell).bottom = 0.0;
        return;
    }

    // The top and bottom padding of the cell are the surrounding port margins
    node_context.cells.padding_mut(cell).top = node_context.surrounding_port_margins.top;
    node_context.cells.padding_mut(cell).bottom = node_context.surrounding_port_margins.bottom;

    // Calculate the port margins, if the port labels are to be considered
    if node_context
        .size_constraints
        .contains(SizeConstraint::PortLabels)
    {
        setup_port_margins(g, node_context, port_side);
    }

    // The height the ports need
    let mut height = port_height_plus_port_port_spacing(g, node_context, port_side);

    // With distributed alignment, there is spacing above the first and below the last port
    if node_context.get_port_alignment(g, port_side) == PortAlignment::Distributed {
        height += 2.0 * node_context.port_port_spacing;
    }

    // Set the cell size
    node_context.cells.minimum_content_area_size_mut(cell).y = height;
}

/// `setupPortMargins(nodeContext, portSide)`: the space each port's labels need beside it.
fn setup_port_margins(g: &LGraphArena, node_context: &mut NodeContext, port_side: PortSide) {
    let count = node_context.port_contexts.get(port_side).len();
    let port_labels_outside = node_context
        .port_labels_placement
        .contains(PortLabelPlacement::Outside);
    let always_same_side = node_context
        .port_labels_placement
        .contains(PortLabelPlacement::AlwaysSameSide);
    let always_same_side_above = node_context
        .port_labels_placement
        .contains(PortLabelPlacement::AlwaysOtherSameSide);
    let space_efficient = node_context
        .port_labels_placement
        .contains(PortLabelPlacement::SpaceEfficient);
    let uniform_port_spacing = node_context
        .size_options
        .contains(SizeOptions::UniformPortSpacing);
    let space_efficient_port_labels =
        !always_same_side && !always_same_side_above && (space_efficient || count == 2);

    // Compute the port margins
    compute_vertical_port_margins(g, node_context, port_side, port_labels_outside);

    // The topmost and bottommost ports have no margins towards the node's border
    let mut topmost = None;
    let mut bottommost = None;
    if port_labels_outside {
        let contexts = node_context.port_contexts.get_mut(port_side);
        let first = 0;
        let last = contexts.len() - 1;
        topmost = Some(first);
        bottommost = Some(last);

        contexts[first].port_margin.top = 0.0;
        contexts[last].port_margin.bottom = 0.0;

        if space_efficient_port_labels && !contexts[first].labels_next_to_port {
            contexts[first].port_margin.bottom = 0.0;
        }
    }

    // Make all margins the same if requested
    if uniform_port_spacing {
        unify_port_margins(node_context.port_contexts.get_mut(port_side));

        if port_labels_outside {
            let contexts = node_context.port_contexts.get_mut(port_side);
            contexts[topmost.expect("a port")].port_margin.top = 0.0;
            contexts[bottommost.expect("a port")].port_margin.bottom = 0.0;
        }
    }
}

/// `computeVerticalPortMargins(nodeContext, portSide, portLabelsOutside)`.
fn compute_vertical_port_margins(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
    _port_labels_outside: bool,
) {
    let fixed = PortLabelPlacement::is_fixed(&node_context.port_labels_placement);
    let port_label_spacing_vertical = node_context.port_label_spacing_vertical;
    let treat_as_group = node_context.port_labels_treat_as_group;
    let cells = &node_context.cells;
    for port_context in node_context.port_contexts.get_mut(port_side) {
        // Find out how high the labels are
        let label_height = match port_context.port_label_cell {
            Some(cell) => cells.get_minimum_height(cell),
            None => 0.0,
        };

        if label_height > 0.0 {
            if port_context.labels_next_to_port {
                // The labels are centred next to the port; they may overhang above and below
                let port_height = port_context.port.get_size(g).y;
                if label_height > port_height {
                    let label_cell = port_context.port_label_cell.expect("a label cell");
                    if treat_as_group || cells.label_cell_labels(label_cell).len() == 1 {
                        let overhang = (label_height - port_height) / 2.0;
                        port_context.port_margin.top = overhang;
                        port_context.port_margin.bottom = overhang;
                    } else {
                        // Only the first label is centred next to the port
                        let first_label_height =
                            cells.label_cell_labels(label_cell)[0].get_size(g).y;
                        let first_label_overhang = (first_label_height - port_height) / 2.0;
                        port_context.port_margin.top = math::max(0.0, first_label_overhang);
                        port_context.port_margin.bottom =
                            label_height - first_label_overhang - port_height;
                    }
                }
            } else {
                // The labels are placed below the port
                port_context.port_margin.bottom = port_label_spacing_vertical + label_height;
            }
        } else if fixed {
            // The labels were placed by the user: make room for them where they are
            let labels_bounds = elk_util::get_labels_bounds(g, &port_context.port);
            if labels_bounds.y < 0.0 {
                port_context.port_margin.top = -labels_bounds.y;
            }
            if labels_bounds.y + labels_bounds.height > port_context.port.get_size(g).y {
                port_context.port_margin.bottom =
                    labels_bounds.y + labels_bounds.height - port_context.port.get_size(g).y;
            }
        }
    }
}

/// `unifyPortMargins(portContexts)`: every port gets the largest top and bottom margin.
fn unify_port_margins(port_contexts: &mut [PortContext]) {
    let mut max_top = 0.0;
    let mut max_bottom = 0.0;
    for port_context in port_contexts.iter() {
        max_top = math::max(max_top, port_context.port_margin.top);
        max_bottom = math::max(max_bottom, port_context.port_margin.bottom);
    }
    for port_context in port_contexts.iter_mut() {
        port_context.port_margin.top = max_top;
        port_context.port_margin.bottom = max_bottom;
    }
}

/// `portHeightPlusPortPortSpacing(nodeContext, portSide)`: the ports' heights with their
/// margins, and the port spacing between each two.
fn port_height_plus_port_port_spacing(
    g: &LGraphArena,
    node_context: &NodeContext,
    port_side: PortSide,
) -> f64 {
    let mut result = 0.0;
    let contexts = node_context.port_contexts.get(port_side);
    for (i, port_context) in contexts.iter().enumerate() {
        result += port_context.port_margin.top
            + port_context.port.get_size(g).y
            + port_context.port_margin.bottom;
        if i + 1 < contexts.len() {
            result += node_context.port_port_spacing;
        }
    }
    result
}
