// Copyright (c) 2014, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/
// LGraphUtil.java. Changes: functions of the arena; only the methods the ported code calls so
// far (createPort, calcPortSide, centerPoint, provideCollectorPort, getDirection,
// getMinimalModelOrder, isDescendant, getIndividualOrInherited, findMaxNonDummyNodeWidth,
// placeNodesHorizontally).
// toEdgeArray and toPortArray are a clone of the list at their call sites.

use super::l_graph::{GraphId, LGraphArena, LayerId, NodeId, PortId};
use super::l_node::NodeType;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::port_type::PortType;
use crate::core::math::kvector::KVector;
use crate::core::options::alignment::Alignment;
use crate::core::options::direction::Direction;
use crate::core::options::port_side::PortSide;
use crate::graph::properties::Defaulted;
use crate::java::lang::math;

/// `LGraphUtil.createPort(node, endPoint, type, layeredGraph)`: a port for one end of an edge;
/// a collector port when edges are merged, else a new port on the side the layout direction
/// gives the port type (or the side of `end_point`).
pub fn create_port(
    g: &mut LGraphArena,
    node: NodeId,
    end_point: Option<KVector>,
    port_type: PortType,
    layered_graph: GraphId,
) -> Result<PortId, String> {
    let direction = get_direction(g, layered_graph);
    let merge_ports = g[layered_graph].props.get(LayeredOptions::MERGE_EDGES);

    if (merge_ports || g[node].props.get(LayeredOptions::HYPERNODE))
        && !g[node]
            .props
            .get(LayeredOptions::PORT_CONSTRAINTS)
            .is_side_fixed()
    {
        let default_side = PortSide::from_direction(direction);
        let side = if port_type == PortType::Output {
            default_side
        } else {
            default_side.opposed()
        };
        Ok(
            provide_collector_port(g, layered_graph, node, port_type, side)
                .expect("a collector port for an input or output"),
        )
    } else {
        let port = g.new_port();
        g.port_set_node(port, Some(node));

        if let Some(end_point) = end_point {
            let node_pos = g[node].pos;
            let node_size = g[node].size;
            let pos = &mut g[port].pos;
            pos.x = end_point.x - node_pos.x;
            pos.y = end_point.y - node_pos.y;
            pos.bound(0.0, 0.0, node_size.x, node_size.y)?;
            let side = calc_port_side(g, port, direction);
            g.port_set_side(port, side);
        } else {
            let default_side = PortSide::from_direction(direction);
            let side = if port_type == PortType::Output {
                default_side
            } else {
                default_side.opposed()
            };
            g.port_set_side(port, side);
        }

        let port_side = g[port].side;
        let graph_properties = g[layered_graph]
            .props
            .get_mut(InternalProperties::GRAPH_PROPERTIES);
        match direction {
            Direction::Left | Direction::Right => {
                if port_side == PortSide::North || port_side == PortSide::South {
                    graph_properties.add(GraphProperties::NorthSouthPorts);
                }
            }
            Direction::Up | Direction::Down => {
                if port_side == PortSide::East || port_side == PortSide::West {
                    graph_properties.add(GraphProperties::NorthSouthPorts);
                }
            }
            Direction::Undefined => {}
        }
        Ok(port)
    }
}

/// `LGraphUtil.calcPortSide(port, direction)`: the side a port's position puts it on.
pub fn calc_port_side(g: &LGraphArena, port: PortId, direction: Direction) -> PortSide {
    let node = g[port].owner.expect("a port of a node");
    let node_width = g[node].size.x;
    let node_height = g[node].size.y;
    if node_width <= 0.0 && node_height <= 0.0 {
        return PortSide::Undefined;
    }

    let xpos = g[port].pos.x;
    let ypos = g[port].pos.y;
    let width = g[port].size.x;
    let height = g[port].size.y;
    match direction {
        Direction::Left | Direction::Right => {
            if xpos < 0.0 {
                return PortSide::West;
            } else if xpos + width > node_width {
                return PortSide::East;
            }
        }
        Direction::Up | Direction::Down => {
            if ypos < 0.0 {
                return PortSide::North;
            } else if ypos + height > node_height {
                return PortSide::South;
            }
        }
        Direction::Undefined => {}
    }

    let width_percent = (xpos + width / 2.0) / node_width;
    let height_percent = (ypos + height / 2.0) / node_height;
    if width_percent + height_percent <= 1.0 && width_percent - height_percent <= 0.0 {
        PortSide::West
    } else if width_percent + height_percent >= 1.0 && width_percent - height_percent >= 0.0 {
        PortSide::East
    } else if height_percent < 1.0 / 2.0 {
        PortSide::North
    } else {
        PortSide::South
    }
}

/// `LGraphUtil.centerPoint(point, boundary, side)`.
pub fn center_point(point: &mut KVector, boundary: KVector, side: PortSide) {
    match side {
        PortSide::North => {
            point.x = boundary.x / 2.0;
            point.y = 0.0;
        }
        PortSide::East => {
            point.x = boundary.x;
            point.y = boundary.y / 2.0;
        }
        PortSide::South => {
            point.x = boundary.x / 2.0;
            point.y = boundary.y;
        }
        PortSide::West => {
            point.x = 0.0;
            point.y = boundary.y / 2.0;
        }
        PortSide::Undefined => {}
    }
}

/// `LGraphUtil.provideCollectorPort(layeredGraph, node, type, side)`: the node's input (or
/// output) collector port, created on `side` if there is none; `None` for an undefined type.
pub fn provide_collector_port(
    g: &mut LGraphArena,
    _layered_graph: GraphId,
    node: NodeId,
    port_type: PortType,
    side: PortSide,
) -> Option<PortId> {
    let port = match port_type {
        PortType::Input => {
            for &inport in &g[node].ports {
                if g[inport].props.get(InternalProperties::INPUT_COLLECT) {
                    return Some(inport);
                }
            }
            let port = g.new_port();
            g[port].props.set(InternalProperties::INPUT_COLLECT, true);
            port
        }
        PortType::Output => {
            for &outport in &g[node].ports {
                if g[outport].props.get(InternalProperties::OUTPUT_COLLECT) {
                    return Some(outport);
                }
            }
            let port = g.new_port();
            g[port].props.set(InternalProperties::OUTPUT_COLLECT, true);
            port
        }
        PortType::Undefined => return None,
    };
    g.port_set_node(port, Some(node));
    g.port_set_side(port, side);
    let node_size = g[node].size;
    center_point(&mut g[port].pos, node_size, side);
    Some(port)
}

/// `LGraphUtil.getIndividualOrInherited(node, property)`: the node's individual spacing value if
/// it has one, else the value of the node's graph (`None` for a node without a graph).
pub fn get_individual_or_inherited<P: Defaulted>(
    g: &LGraphArena,
    node: NodeId,
    property: P,
) -> Option<P::Value> {
    let mut result = None;
    if let Some(individual_spacings) = g[node].props.get_opt(LayeredOptions::SPACING_INDIVIDUAL) {
        if individual_spacings.has(property) {
            result = Some(individual_spacings.get(property));
        }
    }
    if result.is_none() {
        if let Some(graph) = g.node_graph(node) {
            result = Some(g[graph].props.get(property));
        }
    }
    result
}

/// `LGraphUtil.findMaxNonDummyNodeWidth(layer, respectNodeMargins)`: the width of the layer's
/// widest normal node, 0 for a vertical layout.
pub fn find_max_non_dummy_node_width(
    g: &LGraphArena,
    layer: LayerId,
    respect_node_margins: bool,
) -> f64 {
    let graph = g[layer].owner;
    if g[graph].props.get(LayeredOptions::DIRECTION).is_vertical() {
        return 0.0;
    }

    let mut max_width = 0.0;

    for &node in &g[layer].nodes {
        if g[node].node_type == NodeType::Normal {
            let mut width = g[node].size.x;
            if respect_node_margins {
                width += g[node].margin.left + g[node].margin.right;
            }
            max_width = math::max(max_width, width);
        }
    }

    max_width
}

/// `LGraphUtil.placeNodesHorizontally(layer, xoffset)`: places the layer's nodes within the
/// layer's width by their alignment (by their ratio of output ports if it is automatic), with
/// the layer's largest margins and each node's own.
pub fn place_nodes_horizontally(g: &mut LGraphArena, layer: LayerId, xoffset: f64) {
    // determine maximal left and right margin
    let mut max_left_margin = 0.0;
    let mut max_right_margin = 0.0;
    for &node in &g[layer].nodes {
        max_left_margin = math::max(max_left_margin, g[node].margin.left);
        max_right_margin = math::max(max_right_margin, g[node].margin.right);
    }

    for node in g[layer].nodes.clone() {
        let alignment = g[node].props.get(LayeredOptions::ALIGNMENT);
        let ratio = match alignment {
            Alignment::Left => 0.0,
            Alignment::Right => 1.0,
            Alignment::Center => 0.5,
            _ => {
                // determine the number of input and output ports for the node
                let mut inports = 0;
                let mut outports = 0;
                for &port in &g[node].ports {
                    if !g[port].incoming_edges.is_empty() {
                        inports += 1;
                    }

                    if !g[port].outgoing_edges.is_empty() {
                        outports += 1;
                    }
                }

                // calculate node placement based on the port numbers
                if inports + outports == 0 {
                    0.5
                } else {
                    f64::from(outports) / f64::from(inports + outports)
                }
            }
        };

        // align nodes to the layer's maximal margin
        let size = g[layer].size;
        let node_size = g[node].size.x;
        let mut xpos = (size.x - node_size) * ratio;
        if ratio > 0.5 {
            xpos -= max_right_margin * 2.0 * (ratio - 0.5);
        } else if ratio < 0.5 {
            xpos += max_left_margin * 2.0 * (0.5 - ratio);
        }

        // consider the node's individual margin
        let left_margin = g[node].margin.left;
        if xpos < left_margin {
            xpos = left_margin;
        }
        let right_margin = g[node].margin.right;
        if xpos > size.x - right_margin - node_size {
            xpos = size.x - right_margin - node_size;
        }

        g[node].pos.x = xoffset + xpos;
    }
}

/// `LGraphUtil.getDirection(graph)`: the layout direction, or the one the aspect ratio implies.
pub fn get_direction(g: &LGraphArena, graph: GraphId) -> Direction {
    let direction = g[graph].props.get(LayeredOptions::DIRECTION);
    if direction == Direction::Undefined {
        let aspect_ratio = g[graph].props.get(LayeredOptions::ASPECT_RATIO);
        if aspect_ratio >= 1.0 {
            return Direction::Right;
        } else {
            return Direction::Down;
        }
    }
    direction
}

/// `LGraphUtil.getMinimalModelOrder(graph)`.
pub fn get_minimal_model_order(g: &LGraphArena, graph: GraphId) -> i32 {
    let mut order = i32::MAX;
    for &node in &g[graph].layerless_nodes {
        if let Some(m) = g[node].props.get_opt(InternalProperties::MODEL_ORDER) {
            order = math::min_int(order, m);
        }
    }
    order
}

/// `LGraphUtil.isDescendant(child, parent)`: whether `parent` contains `child`, through nested
/// graphs.
pub fn is_descendant(g: &LGraphArena, child: NodeId, parent: NodeId) -> bool {
    let mut current;
    let mut next = g.node_graph(child).and_then(|gr| g[gr].parent_node);
    while let Some(n) = next {
        current = n;
        if current == parent {
            return true;
        }
        next = g.node_graph(current).and_then(|gr| g[gr].parent_node);
    }
    false
}
