// Copyright (c) 2008, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/util/ElkUtil.java. Changes:
// functions on the ELK graph arena; only the methods the ported code calls (resizeNode,
// effectiveMinSizeConstraintFor, applyVectorChain, getLabelsBounds, computeInsidePart);
// resizing a node with ports is unsupported (FlowCraft's graphs have no ports); the two methods
// on a `PortAdapter` take the LGraph port adapter, the one adapter implementation the ported
// code uses.

use crate::alg::layered::graph::l_graph_adapters::LPortAdapter;
use crate::alg::layered::graph::LGraphArena;
use crate::core::math::elk_rectangle::ElkRectangle;
use crate::core::math::kvector::KVector;
use crate::core::math::kvector_chain::KVectorChain;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::error::ElkError;
use crate::graph::elk_graph::{ElkEdgeSectionId, ElkGraph, ElkNodeId};
use crate::java::lang::math;

/// `ElkUtil.DEFAULT_MIN_WIDTH` (`20.0f`).
pub const DEFAULT_MIN_WIDTH: f64 = 20.0;
/// `ElkUtil.DEFAULT_MIN_HEIGHT` (`20.0f`).
pub const DEFAULT_MIN_HEIGHT: f64 = 20.0;

/// `resizeNode(node, newWidth, newHeight, movePorts, moveLabels)`: sets the node's size to at
/// least the given one and its minimum size, moves its labels with the new size, and fixes the
/// size (`NODE_SIZE_CONSTRAINTS` empty). Returns the width and height ratios.
pub fn resize_node(
    elk: &mut ElkGraph,
    node: ElkNodeId,
    new_width: f64,
    new_height: f64,
    move_ports: bool,
    move_labels: bool,
) -> Result<KVector, ElkError> {
    let old_size = KVector::new(elk[node].shape.width, elk[node].shape.height);

    let mut new_size = effective_min_size_constraint_for(elk, node);
    new_size.x = math::max(new_size.x, new_width);
    new_size.y = math::max(new_size.y, new_height);

    let width_ratio = new_size.x / old_size.x;
    let height_ratio = new_size.y / old_size.y;
    let width_diff = new_size.x - old_size.x;
    let height_diff = new_size.y - old_size.y;

    if move_ports && !elk[node].ports.is_empty() {
        return Err(ElkError::unsupported("resizing a node with ports"));
    }

    elk[node].shape.width = new_size.x;
    elk[node].shape.height = new_size.y;

    if move_labels {
        for label in elk[node].labels.clone() {
            let l = elk[label].shape;
            let midx = l.x + l.width / 2.0;
            let midy = l.y + l.height / 2.0;
            let width_percent = midx / old_size.x;
            let height_percent = midy / old_size.y;

            if width_percent + height_percent >= 1.0 {
                let shape = &mut elk[label].shape;
                if width_percent - height_percent > 0.0 && midy >= 0.0 {
                    shape.x += width_diff;
                    shape.y += height_diff * height_percent;
                } else if width_percent - height_percent < 0.0 && midx >= 0.0 {
                    shape.x += width_diff * width_percent;
                    shape.y += height_diff;
                }
            }
        }
    }

    elk[node]
        .props
        .set(CoreOptions::NODE_SIZE_CONSTRAINTS, SizeConstraint::fixed());

    Ok(KVector::new(width_ratio, height_ratio))
}

/// `effectiveMinSizeConstraintFor(node)`: the node's minimum size if its size constraints ask
/// for one (with ELK's default minimum where none is set), else (0, 0).
pub fn effective_min_size_constraint_for(elk: &ElkGraph, node: ElkNodeId) -> KVector {
    let props = &elk[node].props;
    let size_constraint = props.get(CoreOptions::NODE_SIZE_CONSTRAINTS);
    if size_constraint.contains(SizeConstraint::MinimumSize) {
        let size_options = props.get(CoreOptions::NODE_SIZE_OPTIONS);
        let mut min_size = props.get(CoreOptions::NODE_SIZE_MINIMUM);
        if size_options.contains(SizeOptions::DefaultMinimumSize) {
            if min_size.x <= 0.0 {
                min_size.x = DEFAULT_MIN_WIDTH;
            }
            if min_size.y <= 0.0 {
                min_size.y = DEFAULT_MIN_HEIGHT;
            }
        }
        min_size
    } else {
        KVector::new(0.0, 0.0)
    }
}

/// `applyVectorChain(vectorChain, section)`: the chain's first point is the section's start, its
/// last the end, and the points in between its bend points (reusing the existing bend point
/// objects in order).
pub fn apply_vector_chain(
    elk: &mut ElkGraph,
    vector_chain: &KVectorChain,
    section: ElkEdgeSectionId,
) -> Result<(), ElkError> {
    if vector_chain.len() < 2 {
        return Err(ElkError::illegal_argument(
            "The vector chain must contain at least a source and a target point.",
        ));
    }
    let first = vector_chain.first().expect("two points");
    let s = &mut elk[section];
    s.start_x = first.x;
    s.start_y = first.y;

    let inner = &vector_chain.points[1..vector_chain.len() - 1];
    s.bend_points.truncate(inner.len());
    for (i, p) in inner.iter().enumerate() {
        if i < s.bend_points.len() {
            s.bend_points[i] = (p.x, p.y);
        } else {
            s.bend_points.push((p.x, p.y));
        }
    }

    let last = vector_chain.last().expect("two points");
    s.end_x = last.x;
    s.end_y = last.y;
    Ok(())
}

/// `getLabelsBounds(port)`: the union of the bounds of the port's labels, relative to the port;
/// an empty rectangle if it has none.
pub fn get_labels_bounds(g: &LGraphArena, port: &LPortAdapter) -> ElkRectangle {
    let mut bounds: Option<ElkRectangle> = None;
    for label in port.get_labels(g) {
        let position = label.get_position(g);
        let size = label.get_size(g);
        let current_label_bounds = ElkRectangle::new(position.x, position.y, size.x, size.y);
        match &mut bounds {
            // First label
            None => bounds = Some(current_label_bounds),
            Some(b) => b.union(&current_label_bounds),
        }
    }
    // No label case, return an empty rectangle
    bounds.unwrap_or_default()
}

/// `computeInsidePart(port, portBorderOffset)`: how far the port's labels reach into the node.
pub fn compute_inside_part_of_port(
    g: &LGraphArena,
    port: &LPortAdapter,
    port_border_offset: f64,
) -> f64 {
    let label_bounds = get_labels_bounds(g, port);
    compute_inside_part(
        KVector::new(label_bounds.x, label_bounds.y),
        KVector::new(label_bounds.width, label_bounds.height),
        port.get_size(g),
        port_border_offset,
        port.get_side(g),
    )
}

/// `computeInsidePart(labelPosition, labelSize, portSize, portBorderOffset, portSide)`.
pub fn compute_inside_part(
    label_position: KVector,
    label_size: KVector,
    port_size: KVector,
    port_border_offset: f64,
    port_side: PortSide,
) -> f64 {
    let mut inside_part = 0.0;
    match port_side {
        PortSide::North => {
            inside_part = math::max(
                0.0,
                label_size.y + label_position.y - (port_size.y + port_border_offset),
            );
        }
        PortSide::South => {
            inside_part = math::max(0.0, -label_position.y - port_border_offset);
        }
        PortSide::East => {
            inside_part = math::max(0.0, -label_position.x - port_border_offset);
        }
        PortSide::West => {
            inside_part = math::max(
                0.0,
                label_size.x + label_position.x - (port_size.x + port_border_offset),
            );
        }
        PortSide::Undefined => {}
    }
    inside_part
}
