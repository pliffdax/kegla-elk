// Copyright (c) 2012, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// EndLabelPreprocessor.java. Changes: functions on the arena; the progress monitor is left out;
// the label cells of a node live in one cell system (the arena of cells, see
// alg/common/nodespacing/cellsystem/cell.rs), which becomes the node's END_LABELS together with
// the map from ports to cells (a GWT HashMap keyed by each port's identity hash, drawn where Java
// puts the port into it); the overlap remover works on copies of the cells' rectangles, which are
// written back to the cells after it ran (Java hands it the cells' own rectangles).

use std::cell::RefCell;
use std::rc::Rc;

use crate::alg::common::nodespacing::cellsystem::cell::{CellId, CellSystem};
use crate::alg::common::nodespacing::cellsystem::horizontal_label_alignment::HorizontalLabelAlignment;
use crate::alg::common::nodespacing::cellsystem::vertical_label_alignment::VerticalLabelAlignment;
use crate::alg::common::overlaps::rectangle_strip_overlap_remover::{
    OverlapRemovalDirection, RectangleStripOverlapRemover,
};
use crate::alg::layered::graph::l_graph_adapters::LLabelAdapter;
use crate::alg::layered::graph::{GraphId, LGraphArena, LabelId, NodeId, Origin, PortId};
use crate::alg::layered::options::internal_properties::{self as InternalProperties, EndLabels};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::math::elk_rectangle::ElkRectangle;
use crate::core::math::kvector::KVector;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::core::options::label_side::LabelSide;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::math;
use crate::java::util::{EnumSet, HashMap};

/// `EndLabelPreprocessor`: places the head and tail labels of edges next to the ports they
/// belong to, in label cells stored on the node, and enlarges the node's margins for them.
#[derive(Debug, Default)]
pub struct EndLabelPreprocessor;

impl ILayoutProcessor for EndLabelPreprocessor {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let edge_label_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_EDGE_LABEL);
        let label_label_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_LABEL_LABEL);
        let vertical_layout = g[layered_graph]
            .props
            .get(LayeredOptions::DIRECTION)
            .is_vertical();

        // We iterate over each node and place the end labels of its incident edges
        for node in g.layered_nodes(layered_graph) {
            process_node(
                g,
                node,
                edge_label_spacing,
                label_label_spacing,
                vertical_layout,
            );
        }

        Ok(())
    }
}

/// `processNode(node, edgeLabelSpacing, labelLabelSpacing, verticalLayout)`.
fn process_node(
    g: &mut LGraphArena,
    node: NodeId,
    edge_label_spacing: f64,
    label_label_spacing: f64,
    vertical_layout: bool,
) {
    // Iterate over all ports and collect their labels in label cells
    let port_count = g[node].ports.len();
    let mut cells = CellSystem::default();
    let mut port_label_cells: Vec<Option<CellId>> = vec![None; port_count];

    for port_index in 0..port_count {
        let port = g[node].ports[port_index];
        g[port].id = port_index as i32;

        let labels = gather_labels(g, port);
        port_label_cells[port_index] = create_configured_label_cell(
            g,
            &mut cells,
            labels.as_deref(),
            label_label_spacing,
            vertical_layout,
        );
    }

    // Actually go off and place them labels!
    place_labels(
        g,
        &mut cells,
        node,
        &port_label_cells,
        label_label_spacing,
        edge_label_spacing,
        vertical_layout,
    );

    // Turn the array into a map and save that in the node
    let mut port_to_label_cell_map = HashMap::new();
    for (index, cell) in port_label_cells.iter().enumerate() {
        if let Some(cell) = *cell {
            let port = g[node].ports[index];
            port_to_label_cell_map.insert(g.port_key(port), cell);
        }
    }

    if !port_to_label_cell_map.is_empty() {
        // Update the node's margins
        update_node_margins(g, &cells, node, &port_label_cells);

        g[node].props.set(
            InternalProperties::END_LABELS,
            Rc::new(RefCell::new(EndLabels {
                cells,
                map: port_to_label_cell_map,
            })),
        );
    }
}

/// `createConfiguredLabelCell(labels, labelLabelSpacing, verticalLayout)`: a label cell holding
/// the labels, sized to them; none for no labels.
fn create_configured_label_cell(
    g: &LGraphArena,
    cells: &mut CellSystem,
    labels: Option<&[LabelId]>,
    label_label_spacing: f64,
    vertical_layout: bool,
) -> Option<CellId> {
    let labels = labels.filter(|l| !l.is_empty())?;

    // Create the new label cell and setup its alignments depending on the port's side
    let label_cell = cells.new_label_cell_with_mode(label_label_spacing, !vertical_layout);

    for &label in labels {
        cells.label_cell_add_label(g, label_cell, LLabelAdapter { element: label });
    }

    // Setup the label cell's size
    let height = cells.get_minimum_height(label_cell);
    let width = cells.get_minimum_width(label_cell);
    let label_cell_rect = cells.cell_rectangle_mut(label_cell);
    label_cell_rect.height = height;
    label_cell_rect.width = width;

    Some(label_cell)
}

/// `NO_INCIDENT_EDGE_THICKNESS`.
const NO_INCIDENT_EDGE_THICKNESS: f64 = -1.0;

/// `gatherLabels(port)`: the end labels that belong to the port (and to the ports of its
/// external port dummy made for it), or none if no edge is incident to it. Remembers the maximum
/// thickness of those edges on the port if it has labels.
pub fn gather_labels(g: &mut LGraphArena, port: PortId) -> Option<Vec<LabelId>> {
    let mut labels: Vec<LabelId> = Vec::new();

    // Gather labels of the port itself
    let mut max_edge_thickness = gather_labels_into(g, port, &mut labels);

    // If it has a dummy associated with it, we need to go through the dummy's ports and process
    // those that were created for the current port (see the NorthSouthPortPreprocessor)
    if let Some(dummy_node) = g[port].props.get_opt(InternalProperties::PORT_DUMMY) {
        for dummy_port in g[dummy_node].ports.clone() {
            if g[dummy_port].props.get_opt(InternalProperties::ORIGIN) == Some(Origin::LPort(port))
            {
                max_edge_thickness = math::max(
                    max_edge_thickness,
                    gather_labels_into(g, dummy_port, &mut labels),
                );
            }
        }
    }

    // Only save the maximum edge thickness if we'll be interested in it later
    if !labels.is_empty() {
        g[port]
            .props
            .set(InternalProperties::MAX_EDGE_THICKNESS, max_edge_thickness);
    }

    if max_edge_thickness != NO_INCIDENT_EDGE_THICKNESS {
        Some(labels)
    } else {
        None
    }
}

/// `gatherLabels(port, targetList)`: the port's tail labels of outgoing and head labels of
/// incoming edges; returns the maximum thickness of its edges (-1 for none).
fn gather_labels_into(g: &mut LGraphArena, port: PortId, target_list: &mut Vec<LabelId>) -> f64 {
    let mut max_edge_thickness = -1.0;

    let mut labels: Vec<LabelId> = Vec::new();

    for incident_edge in g.port_connected_edges(port) {
        max_edge_thickness = math::max(
            max_edge_thickness,
            g[incident_edge].props.get(LayeredOptions::EDGE_THICKNESS),
        );

        let wanted = if g[incident_edge].source == Some(port) {
            // It's an outgoing edge; all tail labels belong to this port
            EdgeLabelPlacement::Tail
        } else {
            // It's an incoming edge; all head labels belong to this port
            EdgeLabelPlacement::Head
        };
        for &label in &g[incident_edge].labels {
            if g[label].props.get(LayeredOptions::EDGE_LABELS_PLACEMENT) == wanted {
                labels.push(label);
            }
        }

        // Remember the edge each label came from
        for &label in &labels {
            if !g[label].props.has(InternalProperties::END_LABEL_EDGE) {
                g[label]
                    .props
                    .set(InternalProperties::END_LABEL_EDGE, incident_edge);
            }
        }

        target_list.append(&mut labels);
    }

    max_edge_thickness
}

/// `placeLabels(node, portLabelCells, labelLabelSpacing, edgeLabelSpacing, verticalLayout)`:
/// places each port's cell, then removes overlaps on the sides where cells can overlap.
fn place_labels(
    g: &LGraphArena,
    cells: &mut CellSystem,
    node: NodeId,
    port_label_cells: &[Option<CellId>],
    label_label_spacing: f64,
    edge_label_spacing: f64,
    vertical_layout: bool,
) {
    // First, place them as we usually would. This step can result in overlaps for northern /
    // southern labels (for horizontal layout directions) or for eastern / western labels (for
    // vertical layout directions).
    let mut port_sides_with_labels: EnumSet<PortSide> = EnumSet::none_of();
    for &port in &g[node].ports {
        if let Some(cell) = port_label_cells[g[port].id as usize] {
            place_port_labels(g, cells, port, cell, edge_label_spacing);
            port_sides_with_labels.add(g[port].side);
        }
    }

    // If there are ports on the problematic sides, go ahead and remove overlaps between them
    if vertical_layout {
        for side in [PortSide::East, PortSide::West] {
            remove_label_overlaps(
                g,
                cells,
                node,
                port_label_cells,
                side,
                2.0 * label_label_spacing,
                edge_label_spacing,
            );
        }
    } else {
        for side in [PortSide::North, PortSide::South] {
            remove_label_overlaps(
                g,
                cells,
                node,
                port_label_cells,
                side,
                2.0 * label_label_spacing,
                edge_label_spacing,
            );
        }
    }
}

/// `placeLabels(port, labelCell, edgeLabelSpacing)`: the cell's position next to the port.
fn place_port_labels(
    g: &LGraphArena,
    cells: &mut CellSystem,
    port: PortId,
    label_cell: CellId,
    edge_label_spacing: f64,
) {
    // Some necessary position information
    let node = g[port].owner.expect("a port of a node");
    let node_size = g[node].size;
    let node_margin = g[node].margin;
    let port_pos = g[port].pos;
    let port_anchor = KVector::sum(&[port_pos, g[port].anchor]);
    let label_side = get_label_side(g, cells, label_cell);
    let max_edge_thickness = max_edge_thickness(g, port);

    // Calculate cell position depending on port side
    match g[port].side {
        PortSide::North => {
            cells.label_cell_set_vertical_alignment(label_cell, VerticalLabelAlignment::Bottom);
            let r = cells.cell_rectangle_mut(label_cell);
            r.y = -node_margin.top - edge_label_spacing - r.height;

            if label_side == LabelSide::Above {
                cells.label_cell_set_horizontal_alignment(
                    label_cell,
                    HorizontalLabelAlignment::Right,
                );
                let r = cells.cell_rectangle_mut(label_cell);
                r.x = port_anchor.x - max_edge_thickness - edge_label_spacing - r.width;
            } else {
                cells.label_cell_set_horizontal_alignment(
                    label_cell,
                    HorizontalLabelAlignment::Left,
                );
                let r = cells.cell_rectangle_mut(label_cell);
                r.x = port_anchor.x + max_edge_thickness + edge_label_spacing;
            }
        }

        PortSide::East => {
            cells.label_cell_set_horizontal_alignment(label_cell, HorizontalLabelAlignment::Left);
            let r = cells.cell_rectangle_mut(label_cell);
            r.x = node_size.x + node_margin.right + edge_label_spacing;

            if label_side == LabelSide::Above {
                cells.label_cell_set_vertical_alignment(label_cell, VerticalLabelAlignment::Bottom);
                let r = cells.cell_rectangle_mut(label_cell);
                r.y = port_anchor.y - max_edge_thickness - edge_label_spacing - r.height;
            } else {
                cells.label_cell_set_vertical_alignment(label_cell, VerticalLabelAlignment::Top);
                let r = cells.cell_rectangle_mut(label_cell);
                r.y = port_anchor.y + max_edge_thickness + edge_label_spacing;
            }
        }

        PortSide::South => {
            cells.label_cell_set_vertical_alignment(label_cell, VerticalLabelAlignment::Top);
            let r = cells.cell_rectangle_mut(label_cell);
            r.y = node_size.y + node_margin.bottom + edge_label_spacing;

            if label_side == LabelSide::Above {
                cells.label_cell_set_horizontal_alignment(
                    label_cell,
                    HorizontalLabelAlignment::Right,
                );
                let r = cells.cell_rectangle_mut(label_cell);
                r.x = port_anchor.x - max_edge_thickness - edge_label_spacing - r.width;
            } else {
                cells.label_cell_set_horizontal_alignment(
                    label_cell,
                    HorizontalLabelAlignment::Left,
                );
                let r = cells.cell_rectangle_mut(label_cell);
                r.x = port_anchor.x + max_edge_thickness + edge_label_spacing;
            }
        }

        PortSide::West => {
            cells.label_cell_set_horizontal_alignment(label_cell, HorizontalLabelAlignment::Right);
            let r = cells.cell_rectangle_mut(label_cell);
            r.x = -node_margin.left - edge_label_spacing - r.width;

            if label_side == LabelSide::Above {
                cells.label_cell_set_vertical_alignment(label_cell, VerticalLabelAlignment::Bottom);
                let r = cells.cell_rectangle_mut(label_cell);
                r.y = port_anchor.y - max_edge_thickness - edge_label_spacing - r.height;
            } else {
                cells.label_cell_set_vertical_alignment(label_cell, VerticalLabelAlignment::Top);
                let r = cells.cell_rectangle_mut(label_cell);
                r.y = port_anchor.y + max_edge_thickness + edge_label_spacing;
            }
        }

        PortSide::Undefined => {}
    }
}

/// `removeLabelOverlaps(node, portLabelCells, portSide, labelLabelSpacing, edgeLabelSpacing)`.
fn remove_label_overlaps(
    g: &LGraphArena,
    cells: &mut CellSystem,
    node: NodeId,
    port_label_cells: &[Option<CellId>],
    port_side: PortSide,
    label_label_spacing: f64,
    edge_label_spacing: f64,
) {
    let mut overlap_remover = RectangleStripOverlapRemover::create_for_direction(
        port_side_to_overlap_removal_direction(port_side),
    )
    .with_gap(label_label_spacing, label_label_spacing);
    overlap_remover.with_start_coordinate(calculate_overlap_start_coordinate(
        g,
        node,
        port_side,
        edge_label_spacing,
    ));

    // Gather the rectangles
    for &port in &g[node].ports {
        if g[port].side != port_side {
            continue;
        }
        if let Some(cell) = port_label_cells[g[port].id as usize] {
            let label_cell_rect = *cells.cell_rectangle(cell);
            overlap_remover.add_rectangle(cell.0, label_cell_rect);
        }
    }

    // Remove overlaps. Since we have stuffed the original label cell rectangles into this thing,
    // we won't evern have to apply or post-process anything. The marvels of modern technology.
    overlap_remover.remove_overlaps(&g.hashes);
    for (cell, rectangle) in overlap_remover.moved_rectangles() {
        *cells.cell_rectangle_mut(CellId(cell)) = rectangle;
    }
}

/// `calculateOverlapStartCoordinate(node, portSide, edgeLabelSpacing)`.
fn calculate_overlap_start_coordinate(
    g: &LGraphArena,
    node: NodeId,
    port_side: PortSide,
    edge_label_spacing: f64,
) -> f64 {
    let node_size = g[node].size;
    let node_margin = g[node].margin;

    match port_side {
        PortSide::North => -node_margin.top - edge_label_spacing,
        PortSide::South => node_size.y + node_margin.bottom + edge_label_spacing,
        PortSide::East => node_size.x + node_margin.right + edge_label_spacing,
        PortSide::West => -node_margin.left - edge_label_spacing,
        // Should never happen
        PortSide::Undefined => 0.0,
    }
}

/// `updateNodeMargins(node, labelCells)`: the margins grow to contain every label cell.
fn update_node_margins(
    g: &mut LGraphArena,
    cells: &CellSystem,
    node: NodeId,
    label_cells: &[Option<CellId>],
) {
    let node_margin = g[node].margin;
    let node_size = g[node].size;

    // Calculate the rectangle that describes the node's current margin
    let mut node_margin_rectangle = ElkRectangle::new(
        -node_margin.left,
        -node_margin.top,
        node_margin.left + node_size.x + node_margin.right,
        node_margin.top + node_size.y + node_margin.bottom,
    );

    // Union the rectangle with each rectangle that describes a label cell
    for label_cell in label_cells.iter().flatten() {
        node_margin_rectangle.union(cells.cell_rectangle(*label_cell));
    }

    // Reapply the new rectangle to the margin
    let node_margin = &mut g[node].margin;
    node_margin.left = -node_margin_rectangle.x;
    node_margin.top = -node_margin_rectangle.y;
    node_margin.right = node_margin_rectangle.width - node_margin.left - node_size.x;
    node_margin.bottom = node_margin_rectangle.height - node_margin.top - node_size.y;
}

/// `getLabelSide(labelCell)`: the side of the cell's first label.
fn get_label_side(g: &LGraphArena, cells: &CellSystem, label_cell: CellId) -> LabelSide {
    cells.label_cell_labels(label_cell)[0]
        .props(g)
        .get(InternalProperties::LABEL_SIDE)
}

/// `maxEdgeThickness(port)`.
fn max_edge_thickness(g: &LGraphArena, port: PortId) -> f64 {
    g[port].props.get(InternalProperties::MAX_EDGE_THICKNESS)
}

/// `portSideToOverlapRemovalDirection(portSide)`.
fn port_side_to_overlap_removal_direction(port_side: PortSide) -> OverlapRemovalDirection {
    match port_side {
        PortSide::North => OverlapRemovalDirection::Up,
        PortSide::South => OverlapRemovalDirection::Down,
        PortSide::East => OverlapRemovalDirection::Right,
        PortSide::West => OverlapRemovalDirection::Left,
        PortSide::Undefined => unreachable!("an overlap removal direction for no side"),
    }
}
