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
// internal/algorithm/HorizontalPortPlacementSizeCalculator.java. Changes: functions taking the
// layered graph and the node context; the surrounding port margins are never null here (they
// fall back to the default), so the null checks are left out; the `assert` of
// minSizeRequiredToRespectSpacing is left out.

use crate::alg::common::nodespacing::internal::algorithm::port_placement_calculator::PORT_RATIO_OR_POSITION;
use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::layered::graph::LGraphArena;
use crate::core::options::port_alignment::PortAlignment;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::core::util::elk_util;
use crate::java::lang::math;

/// `calculateHorizontalPortPlacementSize(nodeContext)`: the width the northern and southern
/// ports need, as the minimum content width of the inside port label cells of those sides.
pub fn calculate_horizontal_port_placement_size(
    g: &mut LGraphArena,
    node_context: &mut NodeContext,
) {
    match node_context.port_constraints {
        PortConstraints::FixedPos => {
            calculate_horizontal_node_size_required_by_fixed_pos_ports(
                g,
                node_context,
                PortSide::North,
            );
            calculate_horizontal_node_size_required_by_fixed_pos_ports(
                g,
                node_context,
                PortSide::South,
            );
        }
        PortConstraints::FixedRatio => {
            calculate_horizontal_node_size_required_by_fixed_ratio_ports(
                g,
                node_context,
                PortSide::North,
            );
            calculate_horizontal_node_size_required_by_fixed_ratio_ports(
                g,
                node_context,
                PortSide::South,
            );
        }
        _ => {
            calculate_horizontal_node_size_required_by_free_ports(g, node_context, PortSide::North);
            calculate_horizontal_node_size_required_by_free_ports(g, node_context, PortSide::South);
        }
    }
}

/// `calculateHorizontalNodeSizeRequiredByFixedPosPorts(nodeContext, portSide)`.
fn calculate_horizontal_node_size_required_by_fixed_pos_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let mut rightmost_port_border = 0.0;
    for port_context in node_context.port_contexts.get(port_side) {
        rightmost_port_border = math::max(
            rightmost_port_border,
            port_context.port_position.x + port_context.port.get_size(g).x,
        );
    }

    let cell = node_context.inside_port_label_cell(port_side);
    node_context.cells.padding_mut(cell).left = 0.0;
    node_context.cells.minimum_content_area_size_mut(cell).x = rightmost_port_border;
}

/// `calculateHorizontalNodeSizeRequiredByFixedRatioPorts(nodeContext, portSide)`.
fn calculate_horizontal_node_size_required_by_fixed_ratio_ports(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let cell = node_context.inside_port_label_cell(port_side);
    let count = node_context.port_contexts.get(port_side).len();

    // If we don't have any ports on this side, set the padding to zero
    if count == 0 {
        node_context.cells.padding_mut(cell).left = 0.0;
        node_context.cells.padding_mut(cell).right = 0.0;
        return;
    }

    let port_labels_inside = node_context
        .port_labels_placement
        .contains(PortLabelPlacement::Inside);
    let mut min_width = 0.0;

    let mut previous: Option<usize> = None;
    let mut previous_port_ratio = 0.0;
    let mut previous_port_width = 0.0;

    for current in 0..count {
        let current_port = node_context.port_contexts.get(port_side)[current].port;
        let current_port_ratio = current_port.props(g).get(PORT_RATIO_OR_POSITION);
        let current_port_width = current_port.get_size(g).x;

        // Calculate the port's margins
        if node_context
            .size_constraints
            .contains(SizeConstraint::PortLabels)
        {
            setup_port_margins(g, node_context, port_side);
        }

        let contexts = node_context.port_contexts.get(port_side);
        match previous {
            None => {
                // This is the first port, so we need to respect the left surrounding port margin
                if node_context.surrounding_port_margins.left > 0.0 {
                    min_width = math::max(
                        min_width,
                        min_size_required_to_respect_spacing(
                            node_context.surrounding_port_margins.left
                                + contexts[current].port_margin.left,
                            0.0,
                            current_port_ratio,
                        ),
                    );
                }
            }
            Some(previous) => {
                // This is not the first port, so we need to respect the port spacing
                let required_space = previous_port_width
                    + contexts[previous].port_margin.right
                    + node_context.port_port_spacing
                    + contexts[current].port_margin.left;
                min_width = math::max(
                    min_width,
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
        previous_port_width = current_port_width;
    }

    // Take the right surrounding port margin into account
    if node_context.surrounding_port_margins.right > 0.0 {
        let mut required_space = previous_port_width + node_context.surrounding_port_margins.right;
        if port_labels_inside {
            let previous = previous.expect("a port");
            required_space += node_context.port_contexts.get(port_side)[previous]
                .port_margin
                .right;
        }

        min_width = math::max(
            min_width,
            min_size_required_to_respect_spacing(required_space, previous_port_ratio, 1.0),
        );
    }

    // Set the width of the inside port label cell
    node_context.cells.padding_mut(cell).left = 0.0;
    node_context.cells.minimum_content_area_size_mut(cell).x = min_width;
}

/// `EQUALITY_TOLERANCE`.
const EQUALITY_TOLERANCE: f64 = 0.01;

/// `minSizeRequiredToRespectSpacing(spacing, firstRatio, secondRatio)`: the size at which two
/// ports at the given ratios are `spacing` apart, 0 for (nearly) equal ratios.
pub(super) fn min_size_required_to_respect_spacing(
    spacing: f64,
    first_ratio: f64,
    second_ratio: f64,
) -> f64 {
    if math::fuzzy_equals(first_ratio, second_ratio, EQUALITY_TOLERANCE) {
        0.0
    } else {
        spacing / (second_ratio - first_ratio)
    }
}

/// `calculateHorizontalNodeSizeRequiredByFreePorts(nodeContext, portSide)`.
fn calculate_horizontal_node_size_required_by_free_ports(
    g: &mut LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let cell = node_context.inside_port_label_cell(port_side);

    // If we don't have any ports on this side, set the padding to zero
    if node_context.port_contexts.get(port_side).is_empty() {
        node_context.cells.padding_mut(cell).left = 0.0;
        node_context.cells.padding_mut(cell).right = 0.0;
        return;
    }

    // The left and right padding of the cell are the surrounding port margins
    node_context.cells.padding_mut(cell).left = node_context.surrounding_port_margins.left;
    node_context.cells.padding_mut(cell).right = node_context.surrounding_port_margins.right;

    // Calculate the port margins, if the port labels are to be considered
    if node_context
        .size_constraints
        .contains(SizeConstraint::PortLabels)
    {
        setup_port_margins(g, node_context, port_side);
    }

    // The width the ports need
    let mut width = port_width_plus_port_port_spacing(g, node_context, port_side);

    // With distributed alignment, there is spacing before the first and after the last port
    if node_context.get_port_alignment(g, port_side) == PortAlignment::Distributed {
        width += 2.0 * node_context.port_port_spacing;
    }

    // Set the cell size
    node_context.cells.minimum_content_area_size_mut(cell).x = width;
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

    // Compute the port margins (Java's iteration over contexts that are all present)
    compute_horizontal_port_margins(g, node_context, port_side, port_labels_outside);

    // The leftmost and rightmost ports have no margins towards the node's border
    let mut leftmost = None;
    let mut rightmost = None;
    if port_labels_outside {
        let contexts = node_context.port_contexts.get_mut(port_side);
        let first = 0;
        let last = contexts.len() - 1;
        leftmost = Some(first);
        rightmost = Some(last);

        contexts[first].port_margin.left = 0.0;
        contexts[last].port_margin.right = 0.0;

        if space_efficient_port_labels && !contexts[first].labels_next_to_port {
            contexts[first].port_margin.right = 0.0;
        }
    }

    // Make all margins the same if requested
    if uniform_port_spacing {
        unify_port_margins(node_context.port_contexts.get_mut(port_side));

        if port_labels_outside {
            let contexts = node_context.port_contexts.get_mut(port_side);
            contexts[leftmost.expect("a port")].port_margin.left = 0.0;
            contexts[rightmost.expect("a port")].port_margin.right = 0.0;
        }
    }
}

/// `computeHorizontalPortMargins(nodeContext, portSide, portLabelsOutside)`.
fn compute_horizontal_port_margins(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
    _port_labels_outside: bool,
) {
    let fixed = PortLabelPlacement::is_fixed(&node_context.port_labels_placement);
    let port_label_spacing_horizontal = node_context.port_label_spacing_horizontal;
    let cells = &node_context.cells;
    for port_context in node_context.port_contexts.get_mut(port_side) {
        // Find out how wide the labels are
        let label_width = match port_context.port_label_cell {
            Some(cell) => cells.get_minimum_width(cell),
            None => 0.0,
        };

        if label_width > 0.0 {
            if port_context.labels_next_to_port {
                // The label is centred below the port; it may overhang on both sides
                let port_width = port_context.port.get_size(g).x;
                if label_width > port_width {
                    let overhang = (label_width - port_width) / 2.0;
                    port_context.port_margin.left = overhang;
                    port_context.port_margin.right = overhang;
                }
            } else {
                // The label is placed to the right of the port
                port_context.port_margin.right = port_label_spacing_horizontal + label_width;
            }
        } else if fixed {
            // The labels were placed by the user: make room for them where they are
            let labels_bounds = elk_util::get_labels_bounds(g, &port_context.port);
            if labels_bounds.x < 0.0 {
                port_context.port_margin.left = -labels_bounds.x;
            }
            if labels_bounds.x + labels_bounds.width > port_context.port.get_size(g).x {
                port_context.port_margin.right =
                    labels_bounds.x + labels_bounds.width - port_context.port.get_size(g).x;
            }
        }
    }
}

/// `unifyPortMargins(portContexts)`: every port gets the largest left and right margin.
fn unify_port_margins(
    port_contexts: &mut [crate::alg::common::nodespacing::internal::port_context::PortContext],
) {
    let mut max_left = 0.0;
    let mut max_right = 0.0;
    for port_context in port_contexts.iter() {
        max_left = math::max(max_left, port_context.port_margin.left);
        max_right = math::max(max_right, port_context.port_margin.right);
    }
    for port_context in port_contexts.iter_mut() {
        port_context.port_margin.left = max_left;
        port_context.port_margin.right = max_right;
    }
}

/// `portWidthPlusPortPortSpacing(nodeContext, portSide)`: the ports' widths with their margins,
/// and the port spacing between each two.
fn port_width_plus_port_port_spacing(
    g: &LGraphArena,
    node_context: &NodeContext,
    port_side: PortSide,
) -> f64 {
    let mut result = 0.0;
    let contexts = node_context.port_contexts.get(port_side);
    for (i, port_context) in contexts.iter().enumerate() {
        result += port_context.port_margin.left
            + port_context.port.get_size(g).x
            + port_context.port_margin.right;
        if i + 1 < contexts.len() {
            result += node_context.port_port_spacing;
        }
    }
    result
}
