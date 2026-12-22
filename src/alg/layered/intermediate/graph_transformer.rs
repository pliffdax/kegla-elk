// Copyright (c) 2011, 2018 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// GraphTransformer.java. Changes: functions on the arena; a property with a mutable default
// that Java reads (and so stores) before changing it in place is read with get_mut.

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::direction_congruency::DirectionCongruency;
use crate::alg::layered::options::in_layer_constraint::InLayerConstraint;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layer_constraint::LayerConstraint;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::core::options::alignment::Alignment;
use crate::core::options::direction::Direction;
use crate::core::options::node_label_placement::NodeLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::graph::properties::Properties;
use crate::java::lang::math;
use crate::java::util::EnumSet;

/// `GraphTransformer.Mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// From the input direction to left-to-right.
    ToInternalLtr,
    /// From left-to-right back to the input direction.
    ToInputDirection,
}

/// `GraphTransformer`: turns the graph so that the layout direction is left to right, and back.
#[derive(Debug)]
pub struct GraphTransformer {
    mode: Mode,
}

impl GraphTransformer {
    pub fn new(mode: Mode) -> Self {
        GraphTransformer { mode }
    }
}

impl ILayoutProcessor for GraphTransformer {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let mut nodes: Vec<NodeId> = g[layered_graph].layerless_nodes.clone();
        nodes.extend(g.layered_nodes(layered_graph));

        let congruency = g[layered_graph]
            .props
            .get(LayeredOptions::DIRECTION_CONGRUENCY);
        let direction = g[layered_graph].props.get(LayeredOptions::DIRECTION);
        if congruency == DirectionCongruency::ReadingDirection {
            match direction {
                Direction::Left => mirror_all_x(g, layered_graph, &nodes),
                Direction::Down => transpose_all(g, layered_graph, &nodes),
                Direction::Up => {
                    if self.mode == Mode::ToInternalLtr {
                        transpose_all(g, layered_graph, &nodes);
                        mirror_all_y(g, layered_graph, &nodes);
                    } else {
                        mirror_all_y(g, layered_graph, &nodes);
                        transpose_all(g, layered_graph, &nodes);
                    }
                }
                _ => {}
            }
        } else if self.mode == Mode::ToInternalLtr {
            match direction {
                Direction::Left => {
                    mirror_all_x(g, layered_graph, &nodes);
                    mirror_all_y(g, layered_graph, &nodes);
                }
                Direction::Down => rotate_90_clockwise(g, layered_graph, &nodes),
                Direction::Up => rotate_90_counter_clockwise(g, layered_graph, &nodes),
                _ => {}
            }
        } else {
            match direction {
                Direction::Left => {
                    mirror_all_x(g, layered_graph, &nodes);
                    mirror_all_y(g, layered_graph, &nodes);
                }
                Direction::Down => rotate_90_counter_clockwise(g, layered_graph, &nodes),
                Direction::Up => rotate_90_clockwise(g, layered_graph, &nodes),
                _ => {}
            }
        }
        Ok(())
    }
}

fn rotate_90_clockwise(g: &mut LGraphArena, graph: GraphId, nodes: &[NodeId]) {
    transpose_all(g, graph, nodes);
    mirror_all_x(g, graph, nodes);
}

fn rotate_90_counter_clockwise(g: &mut LGraphArena, graph: GraphId, nodes: &[NodeId]) {
    mirror_all_x(g, graph, nodes);
    transpose_all(g, graph, nodes);
}

fn mirror_all_x(g: &mut LGraphArena, graph: GraphId, nodes: &[NodeId]) {
    mirror_x_nodes(g, nodes, graph);
    mirror_x_spacing(&mut g[graph].padding);
    mirror_x_spacing(g[graph].props.get_mut(LayeredOptions::NODE_LABELS_PADDING));
}

fn mirror_all_y(g: &mut LGraphArena, graph: GraphId, nodes: &[NodeId]) {
    mirror_y_nodes(g, nodes, graph);
    mirror_y_spacing(&mut g[graph].padding);
    mirror_y_spacing(g[graph].props.get_mut(LayeredOptions::NODE_LABELS_PADDING));
}

fn transpose_all(g: &mut LGraphArena, graph: GraphId, nodes: &[NodeId]) {
    transpose_nodes(g, nodes);
    transpose_edge_label_placement(g, graph);
    transpose(&mut g[graph].offset);
    transpose(&mut g[graph].size);
    transpose_spacing(&mut g[graph].padding);
    transpose_spacing(g[graph].props.get_mut(LayeredOptions::NODE_LABELS_PADDING));
}

// ---------------------------------------------------------------------------------------------
// Mirror Horizontally

fn mirror_x_nodes(g: &mut LGraphArena, nodes: &[NodeId], graph: GraphId) {
    let mut offset = 0.0;
    if g[graph].size.x == 0.0 {
        for &node in nodes {
            let n = &g[node];
            offset = math::max(offset, n.pos.x + n.size.x + n.margin.right);
        }
    } else {
        offset = g[graph].size.x - g[graph].offset.x;
    }
    offset -= g[graph].offset.x;

    for &node in nodes {
        let size_x = g[node].size.x;
        mirror_x(&mut g[node].pos, offset - size_x);
        mirror_x_spacing(&mut g[node].padding);
        mirror_node_label_placement_x(&mut g[node].props);

        if let Some(p) = g[node].props.get_present_mut(LayeredOptions::POSITION) {
            mirror_x(p, offset - size_x);
        }

        match g[node].props.get(LayeredOptions::ALIGNMENT) {
            Alignment::Left => g[node]
                .props
                .set(LayeredOptions::ALIGNMENT, Alignment::Right),
            Alignment::Right => g[node]
                .props
                .set(LayeredOptions::ALIGNMENT, Alignment::Left),
            _ => {}
        }

        let node_size = g[node].size;
        for port in g[node].ports.clone() {
            let port_size = g[port].size;
            mirror_x(&mut g[port].pos, node_size.x - port_size.x);
            mirror_x(&mut g[port].anchor, port_size.x);
            let side = mirrored_port_side_x(g[port].side);
            g.port_set_side(port, side);
            reverse_index(&mut g[port].props);

            for edge in g[port].outgoing_edges.clone() {
                for bend_point in g[edge].bend_points.iter_mut() {
                    mirror_x(bend_point, offset);
                }
                for jp in g[edge]
                    .props
                    .get_mut(LayeredOptions::JUNCTION_POINTS)
                    .iter_mut()
                {
                    mirror_x(jp, offset);
                }
                for label in g[edge].labels.clone() {
                    let size_x = g[label].size.x;
                    mirror_x(&mut g[label].pos, offset - size_x);
                }
            }

            for label in g[port].labels.clone() {
                let size_x = g[label].size.x;
                mirror_x(&mut g[label].pos, port_size.x - size_x);
            }
        }

        if g[node].node_type == NodeType::ExternalPort {
            mirror_external_port_side_x(g, node);
            mirror_layer_constraint_x(g, node);
        }

        for label in g[node].labels.clone() {
            mirror_node_label_placement_x(&mut g[label].props);
            let size_x = g[label].size.x;
            mirror_x(&mut g[label].pos, node_size.x - size_x);
        }
    }
}

fn mirror_x(v: &mut KVector, offset: f64) {
    v.x = offset - v.x;
}

fn mirror_x_spacing(spacing: &mut Spacing) {
    let old_left = spacing.left;
    let old_right = spacing.right;
    spacing.left = old_right;
    spacing.right = old_left;
}

fn mirror_node_label_placement_x(props: &mut Properties) {
    if !props.has(LayeredOptions::NODE_LABELS_PLACEMENT) {
        return;
    }
    let old = props.get_mut(LayeredOptions::NODE_LABELS_PLACEMENT);
    if old.contains(NodeLabelPlacement::HLeft) {
        old.remove(NodeLabelPlacement::HLeft);
        old.add(NodeLabelPlacement::HRight);
    } else if old.contains(NodeLabelPlacement::HRight) {
        old.remove(NodeLabelPlacement::HRight);
        old.add(NodeLabelPlacement::HLeft);
    }
}

fn mirrored_port_side_x(side: PortSide) -> PortSide {
    match side {
        PortSide::East => PortSide::West,
        PortSide::West => PortSide::East,
        other => other,
    }
}

fn mirror_external_port_side_x(g: &mut LGraphArena, node: NodeId) {
    let side = mirrored_port_side_x(g[node].props.get(InternalProperties::EXT_PORT_SIDE));
    g[node].props.set(InternalProperties::EXT_PORT_SIDE, side);
}

fn mirror_layer_constraint_x(g: &mut LGraphArena, node: NodeId) {
    let props = &mut g[node].props;
    match props.get(LayeredOptions::LAYERING_LAYER_CONSTRAINT) {
        LayerConstraint::First => props.set(
            LayeredOptions::LAYERING_LAYER_CONSTRAINT,
            LayerConstraint::Last,
        ),
        LayerConstraint::FirstSeparate => props.set(
            LayeredOptions::LAYERING_LAYER_CONSTRAINT,
            LayerConstraint::LastSeparate,
        ),
        LayerConstraint::Last => props.set(
            LayeredOptions::LAYERING_LAYER_CONSTRAINT,
            LayerConstraint::First,
        ),
        LayerConstraint::LastSeparate => props.set(
            LayeredOptions::LAYERING_LAYER_CONSTRAINT,
            LayerConstraint::FirstSeparate,
        ),
        LayerConstraint::None => {}
    }
}

// ---------------------------------------------------------------------------------------------
// Mirror Vertically

fn mirror_y_nodes(g: &mut LGraphArena, nodes: &[NodeId], graph: GraphId) {
    let mut offset = 0.0;
    if g[graph].size.y == 0.0 {
        for &node in nodes {
            let n = &g[node];
            offset = math::max(offset, n.pos.y + n.size.y + n.margin.bottom);
        }
    } else {
        offset = g[graph].size.y - g[graph].offset.y;
    }
    offset -= g[graph].offset.y;

    for &node in nodes {
        let size_y = g[node].size.y;
        mirror_y(&mut g[node].pos, offset - size_y);
        mirror_y_spacing(&mut g[node].padding);
        mirror_node_label_placement_y(&mut g[node].props);

        if let Some(p) = g[node].props.get_present_mut(LayeredOptions::POSITION) {
            mirror_y(p, offset - size_y);
        }

        match g[node].props.get(LayeredOptions::ALIGNMENT) {
            Alignment::Top => g[node]
                .props
                .set(LayeredOptions::ALIGNMENT, Alignment::Bottom),
            Alignment::Bottom => g[node].props.set(LayeredOptions::ALIGNMENT, Alignment::Top),
            _ => {}
        }

        let node_size = g[node].size;
        for port in g[node].ports.clone() {
            let port_size = g[port].size;
            mirror_y(&mut g[port].pos, node_size.y - port_size.y);
            mirror_y(&mut g[port].anchor, port_size.y);
            let side = mirrored_port_side_y(g[port].side);
            g.port_set_side(port, side);
            reverse_index(&mut g[port].props);

            for edge in g[port].outgoing_edges.clone() {
                for bend_point in g[edge].bend_points.iter_mut() {
                    mirror_y(bend_point, offset);
                }
                for jp in g[edge]
                    .props
                    .get_mut(LayeredOptions::JUNCTION_POINTS)
                    .iter_mut()
                {
                    mirror_y(jp, offset);
                }
                for label in g[edge].labels.clone() {
                    let size_y = g[label].size.y;
                    mirror_y(&mut g[label].pos, offset - size_y);
                }
            }

            for label in g[port].labels.clone() {
                let size_y = g[label].size.y;
                mirror_y(&mut g[label].pos, port_size.y - size_y);
            }
        }

        if g[node].node_type == NodeType::ExternalPort {
            mirror_external_port_side_y(g, node);
            mirror_in_layer_constraint_y(g, node);
        }

        for label in g[node].labels.clone() {
            mirror_node_label_placement_y(&mut g[label].props);
            let size_y = g[label].size.y;
            mirror_y(&mut g[label].pos, node_size.y - size_y);
        }
    }
}

fn mirror_y(v: &mut KVector, offset: f64) {
    v.y = offset - v.y;
}

fn mirror_y_spacing(spacing: &mut Spacing) {
    let old_top = spacing.top;
    let old_bottom = spacing.bottom;
    spacing.top = old_bottom;
    spacing.bottom = old_top;
}

fn mirror_node_label_placement_y(props: &mut Properties) {
    if !props.has(LayeredOptions::NODE_LABELS_PLACEMENT) {
        return;
    }
    let old = props.get_mut(LayeredOptions::NODE_LABELS_PLACEMENT);
    if old.contains(NodeLabelPlacement::VTop) {
        old.remove(NodeLabelPlacement::VTop);
        old.add(NodeLabelPlacement::VBottom);
    } else if old.contains(NodeLabelPlacement::VBottom) {
        old.remove(NodeLabelPlacement::VBottom);
        old.add(NodeLabelPlacement::VTop);
    }
}

fn mirrored_port_side_y(side: PortSide) -> PortSide {
    match side {
        PortSide::North => PortSide::South,
        PortSide::South => PortSide::North,
        other => other,
    }
}

fn mirror_external_port_side_y(g: &mut LGraphArena, node: NodeId) {
    let side = mirrored_port_side_y(g[node].props.get(InternalProperties::EXT_PORT_SIDE));
    g[node].props.set(InternalProperties::EXT_PORT_SIDE, side);
}

fn mirror_in_layer_constraint_y(g: &mut LGraphArena, node: NodeId) {
    let props = &mut g[node].props;
    match props.get(InternalProperties::IN_LAYER_CONSTRAINT) {
        InLayerConstraint::Top => props.set(
            InternalProperties::IN_LAYER_CONSTRAINT,
            InLayerConstraint::Bottom,
        ),
        InLayerConstraint::Bottom => props.set(
            InternalProperties::IN_LAYER_CONSTRAINT,
            InLayerConstraint::Top,
        ),
        InLayerConstraint::None => {}
    }
}

// ---------------------------------------------------------------------------------------------
// Transpose

fn transpose_nodes(g: &mut LGraphArena, nodes: &[NodeId]) {
    for &node in nodes {
        transpose(&mut g[node].pos);
        transpose(&mut g[node].size);
        transpose_spacing(&mut g[node].padding);
        transpose_node_label_placement(&mut g[node].props);
        transpose_properties(g, node);

        for port in g[node].ports.clone() {
            transpose(&mut g[port].pos);
            transpose(&mut g[port].anchor);
            transpose(&mut g[port].size);
            let side = transpose_port_side(g[port].side);
            g.port_set_side(port, side);
            reverse_index(&mut g[port].props);

            for edge in g[port].outgoing_edges.clone() {
                for bend_point in g[edge].bend_points.iter_mut() {
                    transpose(bend_point);
                }
                for jp in g[edge]
                    .props
                    .get_mut(LayeredOptions::JUNCTION_POINTS)
                    .iter_mut()
                {
                    transpose(jp);
                }
                for label in g[edge].labels.clone() {
                    transpose(&mut g[label].pos);
                    transpose(&mut g[label].size);
                }
            }

            for label in g[port].labels.clone() {
                transpose(&mut g[label].pos);
                transpose(&mut g[label].size);
            }
        }

        if g[node].node_type == NodeType::ExternalPort {
            transpose_external_port_side(g, node);
            transpose_layer_constraint(g, node);
        }

        for label in g[node].labels.clone() {
            transpose_node_label_placement(&mut g[label].props);
            transpose(&mut g[label].size);
            transpose(&mut g[label].pos);
        }
    }
}

// The swaps are written as the Java writes them.
#[allow(clippy::manual_swap)]
fn transpose(v: &mut KVector) {
    let temp = v.x;
    v.x = v.y;
    v.y = temp;
}

fn transpose_spacing(spacing: &mut Spacing) {
    let old_top = spacing.top;
    let old_bottom = spacing.bottom;
    let old_left = spacing.left;
    let old_right = spacing.right;
    spacing.top = old_left;
    spacing.bottom = old_right;
    spacing.left = old_top;
    spacing.right = old_bottom;
}

fn transpose_node_label_placement(props: &mut Properties) {
    if !props.has(LayeredOptions::NODE_LABELS_PLACEMENT) {
        return;
    }
    let old = props.get(LayeredOptions::NODE_LABELS_PLACEMENT);
    if old.is_empty() {
        return;
    }
    let mut new: EnumSet<NodeLabelPlacement> = EnumSet::none_of();
    if old.contains(NodeLabelPlacement::Inside) {
        new.add(NodeLabelPlacement::Inside);
    } else {
        new.add(NodeLabelPlacement::Outside);
    }
    if !old.contains(NodeLabelPlacement::HPriority) {
        new.add(NodeLabelPlacement::HPriority);
    }
    if old.contains(NodeLabelPlacement::HLeft) {
        new.add(NodeLabelPlacement::VTop);
    } else if old.contains(NodeLabelPlacement::HCenter) {
        new.add(NodeLabelPlacement::VCenter);
    } else if old.contains(NodeLabelPlacement::HRight) {
        new.add(NodeLabelPlacement::VBottom);
    }
    if old.contains(NodeLabelPlacement::VTop) {
        new.add(NodeLabelPlacement::HLeft);
    } else if old.contains(NodeLabelPlacement::VCenter) {
        new.add(NodeLabelPlacement::HCenter);
    } else if old.contains(NodeLabelPlacement::VBottom) {
        new.add(NodeLabelPlacement::HRight);
    }
    props.set(LayeredOptions::NODE_LABELS_PLACEMENT, new);
}

fn transpose_port_side(side: PortSide) -> PortSide {
    match side {
        PortSide::North => PortSide::West,
        PortSide::West => PortSide::North,
        PortSide::South => PortSide::East,
        PortSide::East => PortSide::South,
        PortSide::Undefined => PortSide::Undefined,
    }
}

fn transpose_edge_label_placement(g: &mut LGraphArena, graph: GraphId) {
    // The property has a (non-null) default, so the old side is never null.
    let old_side = g[graph]
        .props
        .get(LayeredOptions::EDGE_LABELS_SIDE_SELECTION);
    g[graph].props.set(
        LayeredOptions::EDGE_LABELS_SIDE_SELECTION,
        old_side.transpose(),
    );
}

fn transpose_external_port_side(g: &mut LGraphArena, node: NodeId) {
    let side = transpose_port_side(g[node].props.get(InternalProperties::EXT_PORT_SIDE));
    g[node].props.set(InternalProperties::EXT_PORT_SIDE, side);
}

fn transpose_layer_constraint(g: &mut LGraphArena, node: NodeId) {
    let props = &mut g[node].props;
    let layer_constraint = props.get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);
    let in_layer_constraint = props.get(InternalProperties::IN_LAYER_CONSTRAINT);
    if layer_constraint == LayerConstraint::FirstSeparate {
        props.set(
            LayeredOptions::LAYERING_LAYER_CONSTRAINT,
            LayerConstraint::None,
        );
        props.set(
            InternalProperties::IN_LAYER_CONSTRAINT,
            InLayerConstraint::Top,
        );
    } else if layer_constraint == LayerConstraint::LastSeparate {
        props.set(
            LayeredOptions::LAYERING_LAYER_CONSTRAINT,
            LayerConstraint::None,
        );
        props.set(
            InternalProperties::IN_LAYER_CONSTRAINT,
            InLayerConstraint::Bottom,
        );
    } else if in_layer_constraint == InLayerConstraint::Top {
        props.set(
            LayeredOptions::LAYERING_LAYER_CONSTRAINT,
            LayerConstraint::FirstSeparate,
        );
        props.set(
            InternalProperties::IN_LAYER_CONSTRAINT,
            InLayerConstraint::None,
        );
    } else if in_layer_constraint == InLayerConstraint::Bottom {
        props.set(
            LayeredOptions::LAYERING_LAYER_CONSTRAINT,
            LayerConstraint::LastSeparate,
        );
        props.set(
            InternalProperties::IN_LAYER_CONSTRAINT,
            InLayerConstraint::None,
        );
    }
}

#[allow(clippy::manual_swap)]
fn transpose_properties(g: &mut LGraphArena, node: NodeId) {
    let props = &mut g[node].props;
    let min_size = props.get(LayeredOptions::NODE_SIZE_MINIMUM);
    props.set(
        LayeredOptions::NODE_SIZE_MINIMUM,
        KVector::new(min_size.y, min_size.x),
    );

    match props.get(LayeredOptions::ALIGNMENT) {
        Alignment::Left => props.set(LayeredOptions::ALIGNMENT, Alignment::Top),
        Alignment::Right => props.set(LayeredOptions::ALIGNMENT, Alignment::Bottom),
        Alignment::Top => props.set(LayeredOptions::ALIGNMENT, Alignment::Left),
        Alignment::Bottom => props.set(LayeredOptions::ALIGNMENT, Alignment::Right),
        _ => {}
    }

    if let Some(pos) = props.get_present_mut(LayeredOptions::POSITION) {
        let tmp = pos.x;
        pos.x = pos.y;
        pos.y = tmp;
    }
}

fn reverse_index(props: &mut Properties) {
    if let Some(index) = props.get_opt(LayeredOptions::PORT_INDEX) {
        props.set(LayeredOptions::PORT_INDEX, -index);
    }
}
