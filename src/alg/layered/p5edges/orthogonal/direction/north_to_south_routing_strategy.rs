// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p5edges/
// orthogonal/direction/NorthToSouthRoutingStrategy.java. Changes: the subclass's methods are
// functions that BaseRoutingDirectionStrategy dispatches to (see base_routing_direction_strategy.rs).
// Only HierarchicalPortOrthogonalEdgeRouter routes north to south, which no FlowCraft graph
// reaches (it has no external ports).

use super::base_routing_direction_strategy::BaseRoutingDirectionStrategy;
use crate::alg::layered::graph::{LGraphArena, PortId};
use crate::alg::layered::p5edges::orthogonal::hyper_edge_segment::{HyperEdgeSegments, SegmentId};
use crate::alg::layered::p5edges::orthogonal::orthogonal_routing_generator::TOLERANCE;
use crate::core::math::kvector::KVector;
use crate::core::options::port_side::PortSide;

/// `getPortPositionOnHyperNode(port)`: the port's x coordinate.
pub fn get_port_position_on_hyper_node(g: &LGraphArena, port: PortId) -> f64 {
    let node = g[port].owner.expect("a port of a node");
    g[node].pos.x + g[port].pos.x + g[port].anchor.x
}

/// `getSourcePortSide()`.
pub fn get_source_port_side() -> PortSide {
    PortSide::South
}

/// `getTargetPortSide()`.
pub fn get_target_port_side() -> PortSide {
    PortSide::North
}

/// `calculateBendPoints(segment, startPos, edgeSpacing)`.
pub fn calculate_bend_points(
    strategy: &mut BaseRoutingDirectionStrategy,
    g: &mut LGraphArena,
    segments: &HyperEdgeSegments,
    segment: SegmentId,
    start_pos: f64,
    edge_spacing: f64,
) {
    // We don't do anything with dummy segments; they are dealt with when their partner is
    // processed
    if segments[segment].is_dummy() {
        return;
    }

    // Calculate coordinates for each port's bend points
    let segment_y = start_pos + f64::from(segments[segment].routing_slot()) * edge_spacing;

    for &port in segments[segment].ports() {
        let source_x = g.port_absolute_anchor(port).x;

        for edge in g[port].outgoing_edges.clone() {
            if !g.edge_is_self_loop(edge) {
                let target = g[edge].target.expect("an edge with a target");
                let target_x = g.port_absolute_anchor(target).x;

                if (source_x - target_x).abs() > TOLERANCE {
                    // We'll update these if we find that the segment was split
                    let mut current_y = segment_y;
                    let mut current_segment = segment;

                    let mut bend = KVector::new(source_x, current_y);
                    g[edge].bend_points.add_last(bend);
                    strategy.add_junction_point_if_necessary(
                        g,
                        edge,
                        segments,
                        current_segment,
                        bend,
                        false,
                    );

                    // If this segment was split, we need two additional bend points
                    if let Some(split_partner) = segments[segment].split_partner() {
                        let split_x = segments[split_partner].incoming_connection_coordinates()[0];

                        bend = KVector::new(split_x, current_y);
                        g[edge].bend_points.add_last(bend);
                        strategy.add_junction_point_if_necessary(
                            g,
                            edge,
                            segments,
                            current_segment,
                            bend,
                            false,
                        );

                        // Advance to the split partner's routing slot
                        current_y = start_pos
                            + f64::from(segments[split_partner].routing_slot()) * edge_spacing;
                        current_segment = split_partner;

                        bend = KVector::new(split_x, current_y);
                        g[edge].bend_points.add_last(bend);
                        strategy.add_junction_point_if_necessary(
                            g,
                            edge,
                            segments,
                            current_segment,
                            bend,
                            false,
                        );
                    }

                    bend = KVector::new(target_x, current_y);
                    g[edge].bend_points.add_last(bend);
                    strategy.add_junction_point_if_necessary(
                        g,
                        edge,
                        segments,
                        current_segment,
                        bend,
                        false,
                    );
                }
            }
        }
    }
}
