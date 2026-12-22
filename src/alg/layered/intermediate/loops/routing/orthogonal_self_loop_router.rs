// Copyright (c) 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// loops/routing/OrthogonalSelfLoopRouter.java. Changes: functions on the arena and the holder,
// whose loops, ports and edges refer to each other by index (see self_loop_holder.rs); no
// subclass overrides modifyBendPoints in the ported code (the polyline and spline routers are not
// ported), so it is left out (it returns the bend points unchanged). A routing slot position read
// past its side's array, which Java would reject and elkjs reads as undefined, is NaN, which is
// how undefined enters every computation it reaches here.

use crate::alg::layered::graph::{l_graph_util, LGraphArena};
use crate::alg::layered::intermediate::loops::self_hyper_loop_labels::SelfHyperLoopLabels;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolder;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::math::kvector::KVector;
use crate::core::math::kvector_chain::KVectorChain;
use crate::core::math::spacing::Spacing;
use crate::core::options::port_side::PortSide;
use crate::java::lang::math;
use crate::java::util::JavaEnum;

/// `OrthogonalSelfLoopRouter.EdgeRoutingDirection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeRoutingDirection {
    Clockwise,
    CounterClockwise,
}

/// `OrthogonalSelfLoopRouter`: routes self loops orthogonally around their node.
#[derive(Debug, Default)]
pub struct OrthogonalSelfLoopRouter;

impl OrthogonalSelfLoopRouter {
    /// `routeSelfLoops(slHolder)`.
    pub fn route_self_loops(&self, g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
        let l_node = sl_holder.l_node();

        let node_size = g[l_node].size;
        let node_margins = g[l_node].margin;

        let edge_edge_distance =
            l_graph_util::get_individual_or_inherited(g, l_node, LayeredOptions::SPACING_EDGE_EDGE)
                .expect("an edge-edge spacing");
        let edge_label_distance = l_graph_util::get_individual_or_inherited(
            g,
            l_node,
            LayeredOptions::SPACING_EDGE_LABEL,
        )
        .expect("an edge-label spacing");
        let node_sl_distance = l_graph_util::get_individual_or_inherited(
            g,
            l_node,
            LayeredOptions::SPACING_NODE_SELF_LOOP,
        )
        .expect("a node-self loop spacing");

        let mut new_node_margins = Spacing::default();
        new_node_margins.copy(&node_margins);

        // Compute how far away from the node each routing slot on each side is (this takes labels
        // into account)
        let routing_slot_positions = compute_routing_slot_positions(
            g,
            sl_holder,
            edge_edge_distance,
            edge_label_distance,
            node_sl_distance,
        );

        for sl_loop in 0..sl_holder.sl_hyper_loops().len() {
            let sl_edges: Vec<usize> = sl_holder.sl_hyper_loops()[sl_loop].sl_edges().collect();
            for sl_edge in sl_edges {
                let l_edge = sl_holder.edges()[sl_edge].l_edge();

                let routing_direction = compute_edge_routing_direction(g, sl_holder, sl_edge);

                // Compute orthogonal bend points and give subclasses a chance to modify them to
                // suit their particular routing style. The default implementation in this class
                // won't change the bend points.
                let bend_points = compute_orthogonal_bend_points(
                    g,
                    sl_holder,
                    sl_edge,
                    routing_direction,
                    &routing_slot_positions,
                );

                g[l_edge].bend_points.points.clear();
                g[l_edge]
                    .bend_points
                    .points
                    .extend(bend_points.iter().copied());

                for bp in bend_points.iter() {
                    update_new_node_margins(node_size, &mut new_node_margins, *bp);
                }
            }

            // Place the self loop's labels (the edges were routed such that there is enough space
            // available)
            if sl_holder.sl_hyper_loops()[sl_loop].sl_labels().is_some() {
                place_labels(
                    g,
                    sl_holder,
                    sl_loop,
                    &routing_slot_positions,
                    edge_label_distance,
                );
                let sl_labels = sl_holder.sl_hyper_loops()[sl_loop]
                    .sl_labels()
                    .expect("labels");
                update_new_node_margins_for_labels(node_size, &mut new_node_margins, sl_labels);
            }
        }

        // Update the node's margins to include the space required for self loops
        g[l_node].margin.copy(&new_node_margins);
    }
}

/// `computeEdgeRoutingDirection(slEdge)`: how the edge reaches its target.
fn compute_edge_routing_direction(
    g: &LGraphArena,
    sl_holder: &SelfLoopHolder,
    sl_edge: usize,
) -> EdgeRoutingDirection {
    let edge = &sl_holder.edges()[sl_edge];
    let source_l_port = sl_holder.ports()[edge.sl_source()].l_port();
    let source_port_side = g[source_l_port].side;

    let target_l_port = sl_holder.ports()[edge.sl_target()].l_port();
    let target_port_side = g[target_l_port].side;

    if source_port_side == target_port_side {
        // If the port sides are equal, it doesn't really matter what we return, but we'll make a
        // best effort based on port IDs
        if g[source_l_port].id < g[target_l_port].id {
            EdgeRoutingDirection::Clockwise
        } else {
            EdgeRoutingDirection::CounterClockwise
        }
    } else if source_port_side.right() == target_port_side {
        EdgeRoutingDirection::Clockwise
    } else if source_port_side.left() == target_port_side {
        EdgeRoutingDirection::CounterClockwise
    } else {
        // What we do here totally depends on the port sides occupied by the self hyper loop. We
        // prefer clockwise routing.
        let sl_loop = &sl_holder.sl_hyper_loops()[edge.sl_hyper_loop().expect("a hyper loop")];
        if sl_loop
            .occupied_port_sides()
            .contains(source_port_side.right())
        {
            EdgeRoutingDirection::Clockwise
        } else {
            EdgeRoutingDirection::CounterClockwise
        }
    }
}

/// `routingSlotPositions[portSide.ordinal()][routingSlot]`, NaN past the array (elkjs reads
/// undefined there).
fn slot_position(
    routing_slot_positions: &[Vec<f64>],
    port_side: PortSide,
    routing_slot: i32,
) -> f64 {
    let side_positions = &routing_slot_positions[port_side.ordinal()];
    if routing_slot < 0 {
        panic!("a negative routing slot ({routing_slot})");
    }
    side_positions
        .get(routing_slot as usize)
        .copied()
        .unwrap_or(f64::NAN)
}

/// `placeLabels(slLoop, slLabels, routingSlotPositions, edgeLabelDistance)`: the coordinate of
/// the labels across their side.
fn place_labels(
    g: &LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
    routing_slot_positions: &[Vec<f64>],
    mut edge_label_distance: f64,
) {
    let loop_ = &mut sl_holder.sl_hyper_loops_mut()[sl_loop];
    // Find the baseline of the routing slot (we need to offset this by the spacing to be left
    // between label and edge)
    let label_side = loop_
        .sl_labels()
        .expect("labels")
        .side()
        .expect("a label side");
    let mut label_position = slot_position(
        routing_slot_positions,
        label_side,
        loop_.routing_slot(label_side),
    );
    let sl_labels = loop_.sl_labels_mut().expect("labels");
    let mut inline = false;
    for &label in sl_labels.l_labels() {
        if g[label].props.get(LayeredOptions::EDGE_LABELS_INLINE) {
            inline = true;
            break;
        }
    }
    // Do not use edgeLabelDistance if the labels are inline
    if inline {
        edge_label_distance = 0.0;
    }

    let size = sl_labels.size();
    match label_side {
        PortSide::North => {
            label_position -= edge_label_distance + size.y;
            sl_labels.position_mut().y = label_position;
        }
        PortSide::South => {
            label_position += edge_label_distance;
            sl_labels.position_mut().y = label_position;
        }
        PortSide::West => {
            label_position -= edge_label_distance + size.x;
            sl_labels.position_mut().x = label_position;
        }
        PortSide::East => {
            label_position += edge_label_distance;
            sl_labels.position_mut().x = label_position;
        }
        PortSide::Undefined => {}
    }
}

/// `updateNewNodeMargins(nodeSize, newNodeMargins, bendPoint)`: extends the margins to include
/// the bend point.
fn update_new_node_margins(
    node_size: KVector,
    new_node_margins: &mut Spacing,
    bend_point: KVector,
) {
    new_node_margins.left = math::max(new_node_margins.left, -bend_point.x);
    new_node_margins.right = math::max(new_node_margins.right, bend_point.x - node_size.x);

    new_node_margins.top = math::max(new_node_margins.top, -bend_point.y);
    new_node_margins.bottom = math::max(new_node_margins.bottom, bend_point.y - node_size.y);
}

/// `updateNewNodeMargins(nodeSize, newNodeMargins, slLabels)`: extends the margins to cover the
/// labels.
fn update_new_node_margins_for_labels(
    node_size: KVector,
    new_node_margins: &mut Spacing,
    sl_labels: &SelfHyperLoopLabels,
) {
    let mut pos = sl_labels.position();
    update_new_node_margins(node_size, new_node_margins, pos);

    pos.add(sl_labels.size());
    update_new_node_margins(node_size, new_node_margins, pos);
}

/// `computeRoutingSlotPositions(slHolder, edgeEdgeDistance, edgeLabelDistance, nodeSLDistance)`:
/// the distance of each routing slot on each side from the node, leaving room for labels between
/// adjacent slots on the northern and southern sides.
fn compute_routing_slot_positions(
    g: &LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    edge_edge_distance: f64,
    edge_label_distance: f64,
    node_sl_distance: f64,
) -> Vec<Vec<f64>> {
    // Initialize array
    let slot_count = *sl_holder.routing_slot_count();
    let mut positions: Vec<Vec<f64>> = PortSide::VALUES
        .iter()
        .map(|port_side| vec![0.0; slot_count[port_side.ordinal()] as usize])
        .collect();

    // To know how much space we need to leave between adjacent routing slots, we have to find
    // the size of labels first (for north and south sides, that is)
    initialize_with_max_label_height(&mut positions, sl_holder, PortSide::North);
    initialize_with_max_label_height(&mut positions, sl_holder, PortSide::South);

    // Compute the positions for each side
    for side in [
        PortSide::North,
        PortSide::East,
        PortSide::South,
        PortSide::West,
    ] {
        compute_positions(
            g,
            &mut positions,
            sl_holder,
            side,
            edge_edge_distance,
            edge_label_distance,
            node_sl_distance,
        );
    }

    positions
}

/// `initializeWithMaxLabelHeight(positions, slHolder, portSide)`: each northern or southern slot
/// with the height of the largest label it houses.
fn initialize_with_max_label_height(
    positions: &mut [Vec<f64>],
    sl_holder: &SelfLoopHolder,
    port_side: PortSide,
) {
    let side_positions = &mut positions[port_side.ordinal()];

    for sl_loop in sl_holder.sl_hyper_loops() {
        if let Some(sl_labels) = sl_loop.sl_labels() {
            if sl_labels.side() == Some(port_side) {
                let routing_slot = sl_loop.routing_slot(port_side) as usize;
                side_positions[routing_slot] =
                    math::max(side_positions[routing_slot], sl_labels.size().y);
            }
        }
    }
}

/// `computePositions(positions, slHolder, portSide, ...)`: the position of each slot of a side,
/// taking labels into account.
fn compute_positions(
    g: &LGraphArena,
    positions: &mut [Vec<f64>],
    sl_holder: &SelfLoopHolder,
    port_side: PortSide,
    edge_edge_distance: f64,
    edge_label_distance: f64,
    node_self_loop_distance: f64,
) {
    let mut curr_pos = compute_baseline_position(g, sl_holder, port_side, node_self_loop_distance);

    // For northern and western coordinates, we have to subtract from the current position
    let factor: f64 = if port_side == PortSide::North || port_side == PortSide::West {
        -1.0
    } else {
        1.0
    };

    let side_positions = &mut positions[port_side.ordinal()];
    for slot in side_positions.iter_mut() {
        // The slot entry currently contains the height or width of the largest label in that slot
        let mut largest_label_size = *slot;
        if largest_label_size > 0.0 {
            // Account for label spacing
            largest_label_size += edge_label_distance;
        }

        // Place the slot at the current position and advance the position
        *slot = curr_pos;
        curr_pos += factor * (largest_label_size + edge_edge_distance);
    }
}

/// `computeBaselinePosition(slHolder, portSide, nodeSelfLoopDistance)`: the offset from the node
/// origin that escapes the area its ports occupy.
fn compute_baseline_position(
    g: &LGraphArena,
    sl_holder: &SelfLoopHolder,
    port_side: PortSide,
    node_self_loop_distance: f64,
) -> f64 {
    let l_node = sl_holder.l_node();
    let l_margins = g[l_node].margin;

    match port_side {
        PortSide::North => -l_margins.top - node_self_loop_distance,
        PortSide::East => g[l_node].size.x + l_margins.right + node_self_loop_distance,
        PortSide::South => g[l_node].size.y + l_margins.bottom + node_self_loop_distance,
        PortSide::West => -l_margins.left - node_self_loop_distance,
        PortSide::Undefined => -1.0,
    }
}

/// `computeOrthogonalBendPoints(slEdge, routingDirection, routingSlotPositions)`.
fn compute_orthogonal_bend_points(
    g: &LGraphArena,
    sl_holder: &SelfLoopHolder,
    sl_edge: usize,
    routing_direction: EdgeRoutingDirection,
    routing_slot_positions: &[Vec<f64>],
) -> KVectorChain {
    let mut bend_points = KVectorChain::new();
    let edge = &sl_holder.edges()[sl_edge];
    // Make sure that you consider the label size for centering inline.
    add_outer_bend_point(
        g,
        sl_holder,
        sl_edge,
        edge.sl_source(),
        routing_slot_positions,
        &mut bend_points,
    );
    add_corner_bend_points(
        g,
        sl_holder,
        sl_edge,
        routing_direction,
        routing_slot_positions,
        &mut bend_points,
    );
    add_outer_bend_point(
        g,
        sl_holder,
        sl_edge,
        edge.sl_target(),
        routing_slot_positions,
        &mut bend_points,
    );

    bend_points
}

/// `addOuterBendPoint(slEdge, slPort, routingSlotPositions, bendPoints)`: the bend point
/// outside the port, in the loop's slot on the port's side.
fn add_outer_bend_point(
    g: &LGraphArena,
    sl_holder: &SelfLoopHolder,
    sl_edge: usize,
    sl_port: usize,
    routing_slot_positions: &[Vec<f64>],
    bend_points: &mut KVectorChain,
) {
    let sl_loop = &sl_holder.sl_hyper_loops()[sl_holder.edges()[sl_edge]
        .sl_hyper_loop()
        .expect("a hyper loop")];
    let l_port = sl_holder.ports()[sl_port].l_port();
    let port_side = g[l_port].side;

    // We'll start by computing the coordinate of the level we're on
    let mut result = get_base_vector(
        port_side,
        sl_loop.routing_slot(port_side),
        routing_slot_positions,
    );

    // Now take care of the port anchor
    let mut anchor = g[l_port].pos;
    anchor.add(g[l_port].anchor);
    match g[l_port].side {
        PortSide::North | PortSide::South => {
            result.x += anchor.x;
        }
        PortSide::East | PortSide::West => {
            result.y += anchor.y;
        }
        PortSide::Undefined => {}
    }

    bend_points.add_last(result);
}

/// `addCornerBendPoints(slEdge, routingDirection, routingSlotPositions, bendPoints)`: a bend
/// point at each corner the edge passes.
fn add_corner_bend_points(
    g: &LGraphArena,
    sl_holder: &SelfLoopHolder,
    sl_edge: usize,
    routing_direction: EdgeRoutingDirection,
    routing_slot_positions: &[Vec<f64>],
    bend_points: &mut KVectorChain,
) {
    // Check if we even need corner bend points
    let edge = &sl_holder.edges()[sl_edge];
    let l_source_port = sl_holder.ports()[edge.sl_source()].l_port();
    let l_target_port = sl_holder.ports()[edge.sl_target()].l_port();

    if g[l_source_port].side == g[l_target_port].side {
        return;
    }

    let sl_loop = &sl_holder.sl_hyper_loops()[edge.sl_hyper_loop().expect("a hyper loop")];
    // Use inline labels side and its size to determine the bendpoint offset required to place the
    // label.
    let mut label_side: Option<PortSide> = None;
    let mut l_size: Option<KVector> = None;
    let inline = edge.is_inline(g);
    if inline {
        if let Some(sl_labels) = sl_loop.sl_labels() {
            // slEdge.getLabelSide()
            label_side = sl_labels.side();
            l_size = Some(sl_labels.size());
        }
    }

    // Compute corner points
    let mut curr_port_side = g[l_source_port].side;

    while curr_port_side != g[l_target_port].side {
        // Next port side depends on the direction we're going
        let next_port_side = if routing_direction == EdgeRoutingDirection::Clockwise {
            curr_port_side.right()
        } else {
            curr_port_side.left()
        };

        // Compute the coordinates contributes by the current and next port sides
        let mut curr_port_side_component = get_base_vector(
            curr_port_side,
            sl_loop.routing_slot(curr_port_side),
            routing_slot_positions,
        );
        let mut next_port_side_component = get_base_vector(
            next_port_side,
            sl_loop.routing_slot(next_port_side),
            routing_slot_positions,
        );
        // If the label is inline, we need to reserve space for each side to accommodate it.
        if inline {
            if let (Some(label_side), Some(l_size)) = (label_side, l_size) {
                if curr_port_side == label_side {
                    adjust_vector_for_label_side(&mut curr_port_side_component, label_side, l_size);
                } else if next_port_side == label_side {
                    adjust_vector_for_label_side(&mut next_port_side_component, label_side, l_size);
                }
            }
        }

        // One has its x coordinate set, the other has its y coordinate set -- their sum is our
        // final bend point
        curr_port_side_component.add(next_port_side_component);
        bend_points.add_last(curr_port_side_component);

        // Advance to next port side
        curr_port_side = next_port_side;
    }
}

/// `getBaseVector(portSide, routingSlot, routingSlotPositions)`.
fn get_base_vector(
    port_side: PortSide,
    routing_slot: i32,
    routing_slot_positions: &[Vec<f64>],
) -> KVector {
    let position = slot_position(routing_slot_positions, port_side, routing_slot);

    match port_side {
        PortSide::North | PortSide::South => KVector::new(0.0, position),
        PortSide::East | PortSide::West => KVector::new(position, 0.0),
        PortSide::Undefined => panic!("java.lang.NullPointerException: a base vector of no side"),
    }
}

/// `adjustVectorForLabelSide(portSideComponent, labelSide, labelSize)`: centres an inline label
/// on the bend point.
fn adjust_vector_for_label_side(
    port_side_component: &mut KVector,
    label_side: PortSide,
    label_size: KVector,
) {
    match label_side {
        PortSide::North => port_side_component.y -= label_size.y / 2.0,
        PortSide::South => port_side_component.y += label_size.y / 2.0,
        PortSide::West => port_side_component.x -= label_size.x / 2.0,
        PortSide::East => port_side_component.x += label_size.x / 2.0,
        PortSide::Undefined => {}
    }
}
