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
// internal/algorithm/PortLabelPlacementCalculator.java. Changes: functions taking the layered
// graph and the node context. The overlap remover works on copies of the label cells'
// rectangles, keyed by the port context's index, and they are written back to the cells after
// it ran (Java hands it the cells' rectangle objects); nothing reads them in between. The
// `assert false` of portLabelBorderOffsetForPortSide is left out.

use super::node_label_and_size_utilities;
use crate::alg::common::nodespacing::cellsystem::horizontal_label_alignment::HorizontalLabelAlignment;
use crate::alg::common::nodespacing::cellsystem::vertical_label_alignment::VerticalLabelAlignment;
use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::common::overlaps::rectangle_strip_overlap_remover::{
    OverlapRemovalDirection, RectangleStripOverlapRemover,
};
use crate::alg::layered::graph::LGraphArena;
use crate::core::math::elk_math;
use crate::core::math::elk_rectangle::ElkRectangle;
use crate::core::math::kvector::KVector;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::java::lang::math;

/// `placeHorizontalPortLabels(nodeContext)`: the labels of the northern and southern ports.
pub fn place_horizontal_port_labels(g: &LGraphArena, node_context: &mut NodeContext) {
    place_port_labels(g, node_context, PortSide::North);
    place_port_labels(g, node_context, PortSide::South);
}

/// `placeVerticalPortLabels(nodeContext)`: the labels of the eastern and western ports.
pub fn place_vertical_port_labels(g: &LGraphArena, node_context: &mut NodeContext) {
    place_port_labels(g, node_context, PortSide::East);
    place_port_labels(g, node_context, PortSide::West);
}

/// `placePortLabels(nodeContext, portSide)`.
fn place_port_labels(g: &LGraphArena, node_context: &mut NodeContext, port_side: PortSide) {
    let constrained_placement = !node_context
        .size_constraints
        .contains(SizeConstraint::PortLabels)
        || node_context.port_constraints == PortConstraints::FixedPos;

    if node_context
        .port_labels_placement
        .contains(PortLabelPlacement::Inside)
    {
        if constrained_placement {
            constrained_inside_port_label_placement(g, node_context, port_side);
        } else {
            simple_inside_port_label_placement(g, node_context, port_side);
        }
    } else if node_context
        .port_labels_placement
        .contains(PortLabelPlacement::Outside)
    {
        if constrained_placement {
            constrained_outside_port_label_placement(g, node_context, port_side);
        } else {
            simple_outside_port_label_placement(g, node_context, port_side);
        }
    }
}

/// The label cell of the port context at `index` of the side, if it has labels.
fn label_cell_with_labels(
    node_context: &NodeContext,
    port_side: PortSide,
    index: usize,
) -> Option<crate::alg::common::nodespacing::cellsystem::cell::CellId> {
    let cell = node_context.port_contexts.get(port_side)[index].port_label_cell?;
    if node_context.cells.label_cell_has_labels(cell) {
        Some(cell)
    } else {
        None
    }
}

/// `simpleInsidePortLabelPlacement(nodeContext, portSide)`.
fn simple_inside_port_label_placement(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let mut inside_north_or_south_port_label_area_height = 0.0;
    let label_border_offset = port_label_border_offset_for_port_side(node_context, port_side);
    let port_label_spacing_horizontal = node_context.port_label_spacing_horizontal;
    let port_label_spacing_vertical = node_context.port_label_spacing_vertical;
    let treat_as_group = node_context.port_labels_treat_as_group;

    for index in 0..node_context.port_contexts.get(port_side).len() {
        // If the port doesn't have labels, skip
        let Some(port_label_cell) = label_cell_with_labels(node_context, port_side, index) else {
            continue;
        };
        let port_context = &node_context.port_contexts.get(port_side)[index];
        let port_size = port_context.port.get_size(g);
        let port_border_offset = port_context
            .port
            .props(g)
            .get_opt(CoreOptions::PORT_BORDER_OFFSET)
            .unwrap_or(0.0);
        let labels_next_to_port = port_context.labels_next_to_port;

        let min_width = node_context.cells.get_minimum_width(port_label_cell);
        let min_height = node_context.cells.get_minimum_height(port_label_cell);
        let first_label_height = node_context.cells.label_cell_labels(port_label_cell)[0]
            .get_size(g)
            .y;
        let cells = &mut node_context.cells;
        let mut rect = *cells.cell_rectangle(port_label_cell);
        rect.width = min_width;
        rect.height = min_height;

        match port_side {
            PortSide::North => {
                rect.x = if labels_next_to_port {
                    (port_size.x - rect.width) / 2.0
                } else {
                    port_size.x + port_label_spacing_horizontal
                };
                rect.y = port_size.y + port_border_offset + label_border_offset;
                cells.label_cell_set_horizontal_alignment(
                    port_label_cell,
                    HorizontalLabelAlignment::Center,
                );
                cells.label_cell_set_vertical_alignment(
                    port_label_cell,
                    VerticalLabelAlignment::Top,
                );
            }
            PortSide::South => {
                rect.x = if labels_next_to_port {
                    (port_size.x - rect.width) / 2.0
                } else {
                    port_size.x + port_label_spacing_horizontal
                };
                rect.y = -port_border_offset - label_border_offset - rect.height;
                cells.label_cell_set_horizontal_alignment(
                    port_label_cell,
                    HorizontalLabelAlignment::Center,
                );
                cells.label_cell_set_vertical_alignment(
                    port_label_cell,
                    VerticalLabelAlignment::Bottom,
                );
            }
            PortSide::East => {
                rect.x = -port_border_offset - label_border_offset - rect.width;
                if labels_next_to_port {
                    let label_height = if treat_as_group {
                        rect.height
                    } else {
                        first_label_height
                    };
                    rect.y = (port_size.y - label_height) / 2.0;
                } else {
                    rect.y = port_size.y + port_label_spacing_vertical;
                }
                cells.label_cell_set_horizontal_alignment(
                    port_label_cell,
                    HorizontalLabelAlignment::Right,
                );
                cells.label_cell_set_vertical_alignment(
                    port_label_cell,
                    VerticalLabelAlignment::Center,
                );
            }
            PortSide::West => {
                rect.x = port_size.x + port_border_offset + label_border_offset;
                if labels_next_to_port {
                    let label_height = if treat_as_group {
                        rect.height
                    } else {
                        first_label_height
                    };
                    rect.y = (port_size.y - label_height) / 2.0;
                } else {
                    rect.y = port_size.y + port_label_spacing_vertical;
                }
                cells.label_cell_set_horizontal_alignment(
                    port_label_cell,
                    HorizontalLabelAlignment::Left,
                );
                cells.label_cell_set_vertical_alignment(
                    port_label_cell,
                    VerticalLabelAlignment::Center,
                );
            }
            PortSide::Undefined => {}
        }
        *cells.cell_rectangle_mut(port_label_cell) = rect;

        if port_side == PortSide::North || port_side == PortSide::South {
            inside_north_or_south_port_label_area_height =
                math::max(inside_north_or_south_port_label_area_height, rect.height);
        }
    }

    // We need to set the height of the inside port label cell
    if inside_north_or_south_port_label_area_height > 0.0 {
        let cell = node_context.inside_port_label_cell(port_side);
        node_context.cells.minimum_content_area_size_mut(cell).y =
            inside_north_or_south_port_label_area_height;
    }
}

/// `portLabelBorderOffsetForPortSide(nodeContext, portSide)`: how far inside port labels are
/// from the node's border.
fn port_label_border_offset_for_port_side(node_context: &NodeContext, port_side: PortSide) -> f64 {
    let padding = node_context.cells.padding(node_context.node_container);
    match port_side {
        PortSide::North => padding.top + node_context.port_label_spacing_vertical,
        PortSide::South => padding.bottom + node_context.port_label_spacing_vertical,
        PortSide::East => padding.right + node_context.port_label_spacing_horizontal,
        PortSide::West => padding.left + node_context.port_label_spacing_horizontal,
        PortSide::Undefined => 0.0,
    }
}

/// `constrainedInsidePortLabelPlacement(nodeContext, portSide)`.
fn constrained_inside_port_label_placement(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    // Eastern and western port labels are placed simply
    if port_side == PortSide::East || port_side == PortSide::West {
        simple_inside_port_label_placement(g, node_context, port_side);
        return;
    }

    let overlap_removal_direction = if port_side == PortSide::North {
        OverlapRemovalDirection::Down
    } else {
        OverlapRemovalDirection::Up
    };
    let vertical_label_alignment = if port_side == PortSide::North {
        VerticalLabelAlignment::Top
    } else {
        VerticalLabelAlignment::Bottom
    };

    // The available space is bounded by the inside port label container
    let inside_port_label_container = node_context.inside_port_label_cell(port_side);
    let label_container_rect = *node_context
        .cells
        .cell_rectangle(inside_port_label_container);
    let container_padding = *node_context.cells.padding(inside_port_label_container);
    let left_border = label_container_rect.x
        + elk_math::maxd(&[
            container_padding.left,
            node_context.surrounding_port_margins.left,
            node_context.node_label_spacing,
        ]);
    let right_border = label_container_rect.x + label_container_rect.width
        - elk_math::maxd(&[
            container_padding.right,
            node_context.surrounding_port_margins.right,
            node_context.node_label_spacing,
        ]);

    let mut overlap_remover =
        RectangleStripOverlapRemover::create_for_direction(overlap_removal_direction).with_gap(
            node_context.port_label_spacing_horizontal,
            node_context.port_label_spacing_vertical,
        );
    let mut start_coordinate = if port_side == PortSide::North {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };

    let count = node_context.port_contexts.get(port_side).len();
    for index in 0..count {
        // If the port doesn't have labels, skip
        let Some(port_label_cell) = label_cell_with_labels(node_context, port_side, index) else {
            continue;
        };
        let port_context = &node_context.port_contexts.get(port_side)[index];
        let port_size = port_context.port.get_size(g);
        let port_position = port_context.port_position;

        let min_width = node_context.cells.get_minimum_width(port_label_cell);
        let min_height = node_context.cells.get_minimum_height(port_label_cell);
        let mut rect = *node_context.cells.cell_rectangle(port_label_cell);
        rect.width = min_width;
        rect.height = min_height;

        node_context
            .cells
            .label_cell_set_vertical_alignment(port_label_cell, vertical_label_alignment);
        node_context
            .cells
            .label_cell_set_horizontal_alignment(port_label_cell, HorizontalLabelAlignment::Right);

        // Center the label below the port, within the available space
        center_port_label(
            &mut rect,
            port_position,
            port_size,
            left_border,
            right_border,
        );
        *node_context.cells.cell_rectangle_mut(port_label_cell) = rect;
        overlap_remover.add_rectangle(index, rect);

        start_coordinate = if port_side == PortSide::North {
            math::max(start_coordinate, port_position.y + port_size.y)
        } else {
            math::min(start_coordinate, port_position.y)
        };
    }

    // The labels start a label spacing away from the ports
    start_coordinate += if port_side == PortSide::North {
        node_context.port_label_spacing_vertical
    } else {
        -node_context.port_label_spacing_vertical
    };

    // Remove overlaps
    let strip_height = overlap_remover
        .with_start_coordinate(start_coordinate)
        .remove_overlaps(&g.hashes);
    write_back(node_context, port_side, &overlap_remover);

    if strip_height > 0.0 {
        let cell = node_context.inside_port_label_cell(port_side);
        node_context.cells.minimum_content_area_size_mut(cell).y = strip_height;
    }

    // The label cells' coordinates are relative to their ports
    make_label_cells_relative_to_ports(node_context, port_side);
}

/// Writes the rectangles the overlap remover moved back to the label cells they came from.
fn write_back(
    node_context: &mut NodeContext,
    port_side: PortSide,
    overlap_remover: &RectangleStripOverlapRemover,
) {
    for (index, rect) in overlap_remover.moved_rectangles() {
        let cell = node_context.port_contexts.get(port_side)[index]
            .port_label_cell
            .expect("a label cell");
        *node_context.cells.cell_rectangle_mut(cell) = rect;
    }
}

/// The last loop of the constrained placements: every label cell with labels moves from node
/// coordinates to coordinates relative to its port.
fn make_label_cells_relative_to_ports(node_context: &mut NodeContext, port_side: PortSide) {
    for index in 0..node_context.port_contexts.get(port_side).len() {
        let Some(cell) = label_cell_with_labels(node_context, port_side, index) else {
            continue;
        };
        let port_position = node_context.port_contexts.get(port_side)[index].port_position;
        let rect = node_context.cells.cell_rectangle_mut(cell);
        rect.x -= port_position.x;
        rect.y -= port_position.y;
    }
}

/// `centerPortLabel(portLabelCellRect, portPosition, portSize, minX, maxX)`: centred on the port,
/// moved inside `[minX, maxX]` (widened to the port) if it sticks out.
fn center_port_label(
    port_label_cell_rect: &mut ElkRectangle,
    port_position: KVector,
    port_size: KVector,
    min_x: f64,
    max_x: f64,
) {
    port_label_cell_rect.x = port_position.x - (port_label_cell_rect.width - port_size.x) / 2.0;

    // Make sure the label doesn't stick out of the available space
    let actual_min_x = math::min(min_x, port_position.x);
    let actual_max_x = math::max(max_x, port_position.x + port_size.x);

    if port_label_cell_rect.x < actual_min_x {
        port_label_cell_rect.x = actual_min_x;
    } else if port_label_cell_rect.x + port_label_cell_rect.width > actual_max_x {
        port_label_cell_rect.x = actual_max_x - port_label_cell_rect.width;
    }
}

/// `simpleOutsidePortLabelPlacement(nodeContext, portSide)`.
fn simple_outside_port_label_placement(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let mut place_first_port_differently =
        node_label_and_size_utilities::is_first_outside_port_label_placed_differently(
            node_context,
            port_side,
        );
    let always_above = node_context
        .port_labels_placement
        .contains(PortLabelPlacement::AlwaysOtherSameSide);
    let port_label_spacing_horizontal = node_context.port_label_spacing_horizontal;
    let port_label_spacing_vertical = node_context.port_label_spacing_vertical;
    let treat_as_group = node_context.port_labels_treat_as_group;

    for index in 0..node_context.port_contexts.get(port_side).len() {
        // If the port doesn't have labels, skip
        let Some(port_label_cell) = label_cell_with_labels(node_context, port_side, index) else {
            continue;
        };
        let port_context = &node_context.port_contexts.get(port_side)[index];
        let port_size = port_context.port.get_size(g);
        let labels_next_to_port = port_context.labels_next_to_port;

        let min_width = node_context.cells.get_minimum_width(port_label_cell);
        let min_height = node_context.cells.get_minimum_height(port_label_cell);
        let first_label_height = node_context.cells.label_cell_labels(port_label_cell)[0]
            .get_size(g)
            .y;
        let cells = &mut node_context.cells;
        let mut rect = *cells.cell_rectangle(port_label_cell);
        rect.width = min_width;
        rect.height = min_height;

        match port_side {
            PortSide::North => {
                if labels_next_to_port {
                    rect.x = (port_size.x - rect.width) / 2.0;
                    cells.label_cell_set_horizontal_alignment(
                        port_label_cell,
                        HorizontalLabelAlignment::Center,
                    );
                } else if place_first_port_differently || always_above {
                    rect.x = -rect.width - port_label_spacing_horizontal;
                    cells.label_cell_set_horizontal_alignment(
                        port_label_cell,
                        HorizontalLabelAlignment::Right,
                    );
                } else {
                    rect.x = port_size.x + port_label_spacing_horizontal;
                    cells.label_cell_set_horizontal_alignment(
                        port_label_cell,
                        HorizontalLabelAlignment::Left,
                    );
                }
                rect.y = -rect.height - port_label_spacing_vertical;
                cells.label_cell_set_vertical_alignment(
                    port_label_cell,
                    VerticalLabelAlignment::Bottom,
                );
            }
            PortSide::South => {
                if labels_next_to_port {
                    rect.x = (port_size.x - rect.width) / 2.0;
                    cells.label_cell_set_horizontal_alignment(
                        port_label_cell,
                        HorizontalLabelAlignment::Center,
                    );
                } else if place_first_port_differently || always_above {
                    rect.x = -rect.width - port_label_spacing_horizontal;
                    cells.label_cell_set_horizontal_alignment(
                        port_label_cell,
                        HorizontalLabelAlignment::Right,
                    );
                } else {
                    rect.x = port_size.x + port_label_spacing_horizontal;
                    cells.label_cell_set_horizontal_alignment(
                        port_label_cell,
                        HorizontalLabelAlignment::Left,
                    );
                }
                rect.y = port_size.y + port_label_spacing_vertical;
                cells.label_cell_set_vertical_alignment(
                    port_label_cell,
                    VerticalLabelAlignment::Top,
                );
            }
            PortSide::East => {
                if labels_next_to_port {
                    let label_height = if treat_as_group {
                        rect.height
                    } else {
                        first_label_height
                    };
                    rect.y = (port_size.y - label_height) / 2.0;
                    cells.label_cell_set_vertical_alignment(
                        port_label_cell,
                        VerticalLabelAlignment::Center,
                    );
                } else if place_first_port_differently || always_above {
                    rect.y = -rect.height - port_label_spacing_vertical;
                    cells.label_cell_set_vertical_alignment(
                        port_label_cell,
                        VerticalLabelAlignment::Bottom,
                    );
                } else {
                    rect.y = port_size.y + port_label_spacing_vertical;
                    cells.label_cell_set_vertical_alignment(
                        port_label_cell,
                        VerticalLabelAlignment::Top,
                    );
                }
                rect.x = port_size.x + port_label_spacing_horizontal;
                cells.label_cell_set_horizontal_alignment(
                    port_label_cell,
                    HorizontalLabelAlignment::Left,
                );
            }
            PortSide::West => {
                if labels_next_to_port {
                    let label_height = if treat_as_group {
                        rect.height
                    } else {
                        first_label_height
                    };
                    rect.y = (port_size.y - label_height) / 2.0;
                    cells.label_cell_set_vertical_alignment(
                        port_label_cell,
                        VerticalLabelAlignment::Center,
                    );
                } else if place_first_port_differently || always_above {
                    rect.y = -rect.height - port_label_spacing_vertical;
                    cells.label_cell_set_vertical_alignment(
                        port_label_cell,
                        VerticalLabelAlignment::Bottom,
                    );
                } else {
                    rect.y = port_size.y + port_label_spacing_vertical;
                    cells.label_cell_set_vertical_alignment(
                        port_label_cell,
                        VerticalLabelAlignment::Top,
                    );
                }
                rect.x = -rect.width - port_label_spacing_horizontal;
                cells.label_cell_set_horizontal_alignment(
                    port_label_cell,
                    HorizontalLabelAlignment::Right,
                );
            }
            PortSide::Undefined => {}
        }
        *cells.cell_rectangle_mut(port_label_cell) = rect;

        // Only the first port may be placed differently
        place_first_port_differently = false;
    }
}

/// `constrainedOutsidePortLabelPlacement(nodeContext, portSide)`.
fn constrained_outside_port_label_placement(
    g: &LGraphArena,
    node_context: &mut NodeContext,
    port_side: PortSide,
) {
    let count = node_context.port_contexts.get(port_side).len();

    // If there are at most two ports, or the side is eastern or western, place them simply
    if count <= 2 || port_side == PortSide::East || port_side == PortSide::West {
        simple_outside_port_label_placement(g, node_context, port_side);
        return;
    }

    // Whether the leftmost port's labels go to its left
    let mut port_with_special_needs = node_context
        .port_labels_placement
        .contains(PortLabelPlacement::SpaceEfficient);

    let overlap_removal_direction = if port_side == PortSide::North {
        OverlapRemovalDirection::Up
    } else {
        OverlapRemovalDirection::Down
    };
    let vertical_label_alignment = if port_side == PortSide::North {
        VerticalLabelAlignment::Bottom
    } else {
        VerticalLabelAlignment::Top
    };

    let mut overlap_remover =
        RectangleStripOverlapRemover::create_for_direction(overlap_removal_direction).with_gap(
            node_context.port_label_spacing_vertical,
            node_context.port_label_spacing_horizontal,
        );
    let mut start_coordinate = if port_side == PortSide::North {
        f64::INFINITY
    } else {
        f64::NEG_INFINITY
    };

    for index in 0..count {
        // If the port doesn't have labels, skip
        let Some(port_label_cell) = label_cell_with_labels(node_context, port_side, index) else {
            continue;
        };
        let port_context = &node_context.port_contexts.get(port_side)[index];
        let port_size = port_context.port.get_size(g);
        let port_position = port_context.port_position;

        let min_width = node_context.cells.get_minimum_width(port_label_cell);
        let min_height = node_context.cells.get_minimum_height(port_label_cell);
        let mut rect = *node_context.cells.cell_rectangle(port_label_cell);
        rect.width = min_width;
        rect.height = min_height;

        if port_with_special_needs {
            // The label goes to the port's left
            rect.x = port_position.x - min_width - node_context.port_label_spacing_horizontal;
            port_with_special_needs = false;
        } else {
            rect.x = port_position.x + port_size.x + node_context.port_label_spacing_horizontal;
        }

        node_context
            .cells
            .label_cell_set_vertical_alignment(port_label_cell, vertical_label_alignment);
        node_context
            .cells
            .label_cell_set_horizontal_alignment(port_label_cell, HorizontalLabelAlignment::Right);
        *node_context.cells.cell_rectangle_mut(port_label_cell) = rect;

        overlap_remover.add_rectangle(index, rect);

        start_coordinate = if port_side == PortSide::North {
            math::min(start_coordinate, port_position.y)
        } else {
            math::max(start_coordinate, port_position.y + port_size.y)
        };
    }

    // The labels start a label spacing away from the ports
    start_coordinate += if port_side == PortSide::North {
        -node_context.port_label_spacing_vertical
    } else {
        node_context.port_label_spacing_vertical
    };

    // Remove overlaps (the strip's size is not used)
    overlap_remover
        .with_start_coordinate(start_coordinate)
        .remove_overlaps(&g.hashes);
    write_back(node_context, port_side, &overlap_remover);

    // The label cells' coordinates are relative to their ports
    make_label_cells_relative_to_ports(node_context, port_side);
}
