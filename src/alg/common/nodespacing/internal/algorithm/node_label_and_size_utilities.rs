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
// internal/algorithm/NodeLabelAndSizeUtilities.java. Changes: functions taking the layered
// graph and the node context. `getProperty` of the node's `NODE_SIZE_OPTIONS` and
// `NODE_SIZE_MINIMUM` stores the default, as Java does for a `Cloneable` default.

use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::layered::graph::LGraphArena;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::core::util::elk_util;
use crate::java::lang::math;
use crate::java::util::EnumSet;

/// `setupMinimumClientAreaSize(nodeContext)`: the minimum size of the inside node label
/// container's center cell, if the minimum size is the client area's.
pub fn setup_minimum_client_area_size(g: &mut LGraphArena, node_context: &mut NodeContext) {
    if let Some(min_size) = get_minimum_client_area_size(g, node_context) {
        let inside = node_context.inside_node_label_container();
        node_context
            .cells
            .grid_set_center_cell_minimum_size(inside, min_size);
    }
}

/// `setupNodePaddingForPortsWithOffset(nodeContext)`: padding of the node container for ports
/// with a negative border offset and, with fixed port label placement, for port labels that
/// reach into the node.
pub fn setup_node_padding_for_ports_with_offset(
    g: &mut LGraphArena,
    node_context: &mut NodeContext,
) {
    let node_container = node_context.node_container;
    let fixed = PortLabelPlacement::is_fixed(&node_context.port_labels_placement);
    let ports: Vec<_> = node_context
        .port_contexts
        .values()
        .map(|pc| pc.port)
        .collect();
    for port in ports {
        let mut port_border_offset = 0.0;

        if let Some(offset) = port.props(g).get_opt(CoreOptions::PORT_BORDER_OFFSET) {
            port_border_offset = offset;

            if port_border_offset < 0.0 {
                let node_cell_padding = node_context.cells.padding_mut(node_container);
                match port.get_side(g) {
                    PortSide::North => {
                        node_cell_padding.top =
                            math::max(node_cell_padding.top, -port_border_offset);
                    }
                    PortSide::South => {
                        node_cell_padding.bottom =
                            math::max(node_cell_padding.bottom, -port_border_offset);
                    }
                    PortSide::East => {
                        node_cell_padding.right =
                            math::max(node_cell_padding.right, -port_border_offset);
                    }
                    PortSide::West => {
                        node_cell_padding.left =
                            math::max(node_cell_padding.left, -port_border_offset);
                    }
                    PortSide::Undefined => {}
                }
            }
        }

        if fixed {
            // The port labels are placed by the user: leave room for the parts inside the node
            let inside_part = elk_util::compute_inside_part_of_port(g, &port, port_border_offset);
            let symmetry = !node_context
                .node
                .props_mut(g)
                .get_mut(CoreOptions::NODE_SIZE_OPTIONS)
                .contains(SizeOptions::Asymmetrical);
            let side = port.get_side(g);
            let node_cell_padding = node_context.cells.padding_mut(node_container);
            let inside_part_is_bigger;
            match side {
                PortSide::North => {
                    inside_part_is_bigger = inside_part > node_cell_padding.top;
                    node_cell_padding.top = math::max(node_cell_padding.top, inside_part);
                    if symmetry && inside_part_is_bigger {
                        node_cell_padding.top =
                            math::max(node_cell_padding.top, node_cell_padding.bottom);
                        node_cell_padding.bottom = node_cell_padding.top + port_border_offset;
                    }
                }
                PortSide::South => {
                    inside_part_is_bigger = inside_part > node_cell_padding.bottom;
                    node_cell_padding.bottom = math::max(node_cell_padding.bottom, inside_part);
                    if symmetry && inside_part_is_bigger {
                        node_cell_padding.bottom =
                            math::max(node_cell_padding.bottom, node_cell_padding.top);
                        node_cell_padding.top = node_cell_padding.bottom + port_border_offset;
                    }
                }
                PortSide::East => {
                    inside_part_is_bigger = inside_part > node_cell_padding.right;
                    node_cell_padding.right = math::max(node_cell_padding.right, inside_part);
                    if symmetry && inside_part_is_bigger {
                        node_cell_padding.right =
                            math::max(node_cell_padding.left, node_cell_padding.right);
                        node_cell_padding.left = node_cell_padding.right + port_border_offset;
                    }
                }
                PortSide::West => {
                    inside_part_is_bigger = inside_part > node_cell_padding.left;
                    node_cell_padding.left = math::max(node_cell_padding.left, inside_part);
                    if symmetry && inside_part_is_bigger {
                        node_cell_padding.left =
                            math::max(node_cell_padding.left, node_cell_padding.right);
                        node_cell_padding.right = node_cell_padding.left + port_border_offset;
                    }
                }
                PortSide::Undefined => {}
            }
        }
    }
}

/// `offsetSouthernPortsByNodeSize(nodeContext)`: southern ports were placed relative to the
/// bottom border; move them down by the node's height.
pub fn offset_southern_ports_by_node_size(node_context: &mut NodeContext) {
    let node_height = node_context.node_size.y;
    for port_context in node_context.port_contexts.get_mut(PortSide::South) {
        port_context.port_position.y += node_height;
    }
}

/// `setNodePadding(nodeContext)`: the node's padding from its client area, if the size options
/// ask for it.
pub fn set_node_padding(g: &mut LGraphArena, node_context: &NodeContext) {
    if !node_context
        .size_options
        .contains(SizeOptions::ComputePadding)
    {
        return;
    }

    let node_rect = *node_context
        .cells
        .cell_rectangle(node_context.node_container);
    let client_area = node_context
        .cells
        .grid_center_cell_rectangle(node_context.inside_node_label_container());
    let mut node_padding = Spacing::default();

    node_padding.left = client_area.x - node_rect.x;
    node_padding.top = client_area.y - node_rect.y;
    node_padding.right = (node_rect.x + node_rect.width) - (client_area.x + client_area.width);
    node_padding.bottom = (node_rect.y + node_rect.height) - (client_area.y + client_area.height);

    node_context.node.set_padding(g, &node_padding);
}

/// `applyStuff(nodeContext)`: the node's size and every port's position.
pub fn apply_stuff(g: &mut LGraphArena, node_context: &NodeContext) {
    node_context.apply_node_size(g);
    for pc in node_context.port_contexts.values() {
        pc.apply_port_position(g);
    }
}

/// `getMinimumClientAreaSize(nodeContext)`: the minimum size, if it is the client area's.
pub fn get_minimum_client_area_size(
    g: &mut LGraphArena,
    node_context: &NodeContext,
) -> Option<KVector> {
    if node_context
        .size_constraints
        .contains(SizeConstraint::MinimumSize)
        && node_context
            .size_options
            .contains(SizeOptions::MinimumSizeAccountsForPadding)
    {
        Some(get_minimum_node_or_client_area_size(g, node_context))
    } else {
        None
    }
}

/// `getMinimumNodeSize(nodeContext)`: the minimum size, if it is the node's.
pub fn get_minimum_node_size(g: &mut LGraphArena, node_context: &NodeContext) -> Option<KVector> {
    if node_context
        .size_constraints
        .contains(SizeConstraint::MinimumSize)
        && !node_context
            .size_options
            .contains(SizeOptions::MinimumSizeAccountsForPadding)
    {
        return Some(get_minimum_node_or_client_area_size(g, node_context));
    }
    None
}

/// `getMinimumNodeOrClientAreaSize(nodeContext)`: the node's minimum size, with ELK's default
/// minimum for a coordinate that is not positive if the size options ask for it.
pub fn get_minimum_node_or_client_area_size(
    g: &mut LGraphArena,
    node_context: &NodeContext,
) -> KVector {
    let mut min_size = *node_context
        .node
        .props_mut(g)
        .get_mut(CoreOptions::NODE_SIZE_MINIMUM);

    // If the size options say so, apply the default minimum size
    if node_context
        .size_options
        .contains(SizeOptions::DefaultMinimumSize)
    {
        if min_size.x <= 0.0 {
            min_size.x = elk_util::DEFAULT_MIN_WIDTH;
        }
        if min_size.y <= 0.0 {
            min_size.y = elk_util::DEFAULT_MIN_HEIGHT;
        }
    }

    min_size
}

/// `EFFECTIVELY_FIXED_SIZE_CONSTRAINTS`.
fn effectively_fixed_size_constraints() -> EnumSet<SizeConstraint> {
    EnumSet::of(&[SizeConstraint::PortLabels])
}

/// `areSizeConstraintsFixed(nodeContext)`: no size constraints, or only `PORT_LABELS`.
pub fn are_size_constraints_fixed(node_context: &NodeContext) -> bool {
    node_context.size_constraints.is_empty()
        || node_context.size_constraints == effectively_fixed_size_constraints()
}

/// `isFirstOutsidePortLabelPlacedDifferently(nodeContext, portSide)`: whether the first port of
/// the side gets its outside labels on the other side of it.
pub fn is_first_outside_port_label_placed_differently(
    node_context: &NodeContext,
    port_side: PortSide,
) -> bool {
    let port_contexts = node_context.port_contexts.get(port_side);
    if port_contexts.len() >= 2 {
        let first_port = &port_contexts[0];
        let always_same_side = node_context
            .port_labels_placement
            .contains(PortLabelPlacement::AlwaysSameSide);
        let space_efficient = node_context
            .port_labels_placement
            .contains(PortLabelPlacement::SpaceEfficient);
        !first_port.labels_next_to_port
            && !always_same_side
            && (port_contexts.len() == 2 || space_efficient)
    } else {
        false
    }
}
