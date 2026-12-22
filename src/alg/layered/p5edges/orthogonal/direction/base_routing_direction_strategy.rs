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
// orthogonal/direction/BaseRoutingDirectionStrategy.java. Changes: the abstract class and its
// three subclasses are one struct that keeps its RoutingDirection, and the abstract methods
// dispatch on it to the functions in the subclasses' files; getPortPositionOnHyperNode and
// getSourcePortSide are also free functions of the direction, which the segments call (a
// segment keeps its direction, not the strategy object). getProperty(JUNCTION_POINTS), which
// stores the (cloned, mutable) default when the edge has none, is get_mut, so the null check
// after it never holds, as in ELK; createdJunctionPoints is GWT's HashSet of KVectors (KVector's
// own hashCode and equals). getCreatedJunctionPoints has no caller and is left out.

use super::north_to_south_routing_strategy;
use super::routing_direction::RoutingDirection;
use super::south_to_north_routing_strategy;
use super::west_to_east_routing_strategy;
use crate::alg::layered::graph::{EdgeId, LGraphArena, PortId};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::p5edges::orthogonal::hyper_edge_segment::{HyperEdgeSegments, SegmentId};
use crate::alg::layered::p5edges::orthogonal::orthogonal_routing_generator::TOLERANCE;
use crate::core::math::kvector::KVector;
use crate::core::options::port_side::PortSide;
use crate::java::util::HashSet;

/// `BaseRoutingDirectionStrategy`: adapts the orthogonal routing generator to a routing
/// direction.
#[derive(Debug)]
pub struct BaseRoutingDirectionStrategy {
    /// The subclass: `WestToEastRoutingStrategy`, `NorthToSouthRoutingStrategy` or
    /// `SouthToNorthRoutingStrategy`.
    direction: RoutingDirection,
    /// set of already created junction points, to avoid multiple points at the same position.
    created_junction_points: HashSet<KVector>,
}

impl BaseRoutingDirectionStrategy {
    /// `forRoutingDirection(direction)`: a strategy for the direction.
    pub fn for_routing_direction(direction: RoutingDirection) -> Self {
        BaseRoutingDirectionStrategy {
            direction,
            created_junction_points: HashSet::new(),
        }
    }

    /// The direction this strategy routes in.
    pub fn direction(&self) -> RoutingDirection {
        self.direction
    }

    /// `addJunctionPointIfNecessary(edge, segment, pos, vertical)`: adds a junction point at the
    /// bend point if it is not at one of the two ends of the segment.
    pub fn add_junction_point_if_necessary(
        &mut self,
        g: &mut LGraphArena,
        edge: EdgeId,
        segments: &HyperEdgeSegments,
        segment: SegmentId,
        pos: KVector,
        vertical: bool,
    ) {
        let p = if vertical { pos.y } else { pos.x };

        // If we already have this junction point, don't bother
        if self.created_junction_points.contains(&pos) {
            return;
        }

        let s = &segments[segment];

        // Whether the point lies somewhere inside the edge segment (without boundaries)
        let point_inside_edge_segment = p > s.start_coordinate() && p < s.end_coordinate();

        // Check if the point lies somewhere at the segment's boundary
        let mut point_at_segment_boundary = false;
        let incoming = s.incoming_connection_coordinates();
        let outgoing = s.outgoing_connection_coordinates();
        if !incoming.is_empty() && !outgoing.is_empty() {
            // Is the bend point at the start and joins another edge at the same position?
            point_at_segment_boundary |=
                (p - incoming[0]).abs() < TOLERANCE && (p - outgoing[0]).abs() < TOLERANCE;

            // Is the bend point at the end and joins another edge at the same position?
            point_at_segment_boundary |= (p - incoming[incoming.len() - 1]).abs() < TOLERANCE
                && (p - outgoing[outgoing.len() - 1]).abs() < TOLERANCE;
        }

        if point_inside_edge_segment || point_at_segment_boundary {
            // create a new junction point for the edge at the bend point's position
            let junction_points = g[edge].props.get_mut(LayeredOptions::JUNCTION_POINTS);

            let jpoint = KVector::new(pos.x, pos.y);
            junction_points.add_last(jpoint);
            self.created_junction_points.insert(jpoint);
        }
    }

    /// `clearCreatedJunctionPoints()`.
    pub fn clear_created_junction_points(&mut self) {
        self.created_junction_points.clear();
    }

    /// `getPortPositionOnHyperNode(port)`: the port's coordinate on the hyper edge axis.
    pub fn get_port_position_on_hyper_node(&self, g: &LGraphArena, port: PortId) -> f64 {
        port_position_on_hyper_node(self.direction, g, port)
    }

    /// `getSourcePortSide()`: the side of the ports considered on a source layer.
    pub fn get_source_port_side(&self) -> PortSide {
        source_port_side(self.direction)
    }

    /// `getTargetPortSide()`: the side of the ports considered on a target layer.
    pub fn get_target_port_side(&self) -> PortSide {
        target_port_side(self.direction)
    }

    /// `calculateBendPoints(hyperNode, startPos, edgeSpacing)`: bend points for the edges of the
    /// segment's ports.
    pub fn calculate_bend_points(
        &mut self,
        g: &mut LGraphArena,
        segments: &HyperEdgeSegments,
        segment: SegmentId,
        start_pos: f64,
        edge_spacing: f64,
    ) {
        match self.direction {
            RoutingDirection::WestToEast => west_to_east_routing_strategy::calculate_bend_points(
                self,
                g,
                segments,
                segment,
                start_pos,
                edge_spacing,
            ),
            RoutingDirection::NorthToSouth => {
                north_to_south_routing_strategy::calculate_bend_points(
                    self,
                    g,
                    segments,
                    segment,
                    start_pos,
                    edge_spacing,
                )
            }
            RoutingDirection::SouthToNorth => {
                south_to_north_routing_strategy::calculate_bend_points(
                    self,
                    g,
                    segments,
                    segment,
                    start_pos,
                    edge_spacing,
                )
            }
        }
    }
}

/// `getPortPositionOnHyperNode(port)` of the direction's strategy.
pub fn port_position_on_hyper_node(
    direction: RoutingDirection,
    g: &LGraphArena,
    port: PortId,
) -> f64 {
    match direction {
        RoutingDirection::WestToEast => {
            west_to_east_routing_strategy::get_port_position_on_hyper_node(g, port)
        }
        RoutingDirection::NorthToSouth => {
            north_to_south_routing_strategy::get_port_position_on_hyper_node(g, port)
        }
        RoutingDirection::SouthToNorth => {
            south_to_north_routing_strategy::get_port_position_on_hyper_node(g, port)
        }
    }
}

/// `getSourcePortSide()` of the direction's strategy.
pub fn source_port_side(direction: RoutingDirection) -> PortSide {
    match direction {
        RoutingDirection::WestToEast => west_to_east_routing_strategy::get_source_port_side(),
        RoutingDirection::NorthToSouth => north_to_south_routing_strategy::get_source_port_side(),
        RoutingDirection::SouthToNorth => south_to_north_routing_strategy::get_source_port_side(),
    }
}

/// `getTargetPortSide()` of the direction's strategy.
pub fn target_port_side(direction: RoutingDirection) -> PortSide {
    match direction {
        RoutingDirection::WestToEast => west_to_east_routing_strategy::get_target_port_side(),
        RoutingDirection::NorthToSouth => north_to_south_routing_strategy::get_target_port_side(),
        RoutingDirection::SouthToNorth => south_to_north_routing_strategy::get_target_port_side(),
    }
}
