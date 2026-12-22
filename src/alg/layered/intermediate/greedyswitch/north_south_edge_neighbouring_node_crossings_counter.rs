// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// greedyswitch/NorthSouthEdgeNeighbouringNodeCrossingsCounter.java. Changes: the null `Integer`
// unboxed where an origin port has no position is elkjs's TypeError.

use super::between_layer_edge_two_node_crossings_counter::NULL_INTEGER_UNBOXED;
use crate::alg::layered::graph::{LGraphArena, NodeId, NodeType, Origin, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::p3order::counting::cross_min_util;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::object::IdentityKey;
use crate::java::util::HashMap;

/// `NorthSouthEdgeNeighbouringNodeCrossingsCounter`: crossings of north/south port edges between
/// two neighbouring nodes.
#[derive(Debug)]
pub struct NorthSouthEdgeNeighbouringNodeCrossingsCounter {
    upper_lower_crossings: i32,
    lower_upper_crossings: i32,
    port_positions: HashMap<IdentityKey<PortId>, i32>,
}

impl NorthSouthEdgeNeighbouringNodeCrossingsCounter {
    /// `new NorthSouthEdgeNeighbouringNodeCrossingsCounter(nodes)`.
    pub fn new(g: &LGraphArena, nodes: &[NodeId]) -> Self {
        let mut counter = NorthSouthEdgeNeighbouringNodeCrossingsCounter {
            upper_lower_crossings: 0,
            lower_upper_crossings: 0,
            port_positions: HashMap::new(),
        };
        for &node in nodes {
            counter.set_port_ids_on(g, node, PortSide::South);
            counter.set_port_ids_on(g, node, PortSide::North);
        }
        counter
    }

    fn set_port_ids_on(&mut self, g: &LGraphArena, node: NodeId, side: PortSide) {
        let mut port_id = 0;
        for port in cross_min_util::in_north_south_east_west_order(g, node, side) {
            self.port_positions.insert(g.port_key(port), port_id);
            port_id += 1;
        }
    }

    /// `countCrossings(upperNode, lowerNode)`.
    pub fn count_crossings(
        &mut self,
        g: &LGraphArena,
        upper_node: NodeId,
        lower_node: NodeId,
    ) -> Result<(), ElkError> {
        self.upper_lower_crossings = 0;
        self.lower_upper_crossings = 0;
        self.process_if_two_north_south_nodes(g, upper_node, lower_node)?;
        self.process_if_north_south_long_edge_dummy_crossing(g, upper_node, lower_node);
        self.process_if_normal_node_with_ns_ports_and_long_edge_dummy(g, upper_node, lower_node);
        Ok(())
    }

    fn process_if_two_north_south_nodes(
        &mut self,
        g: &LGraphArena,
        upper_node: NodeId,
        lower_node: NodeId,
    ) -> Result<(), ElkError> {
        if is_north_south(g, upper_node)
            && is_north_south(g, lower_node)
            && !have_different_origins(g, upper_node, lower_node)
        {
            if is_north_of_normal_node(g, upper_node) {
                self.count_crossings_of_two_north_south_dummies(g, upper_node, lower_node)?;
            } else {
                self.count_crossings_of_two_north_south_dummies(g, lower_node, upper_node)?;
            }
        }
        Ok(())
    }

    fn count_crossings_of_two_north_south_dummies(
        &mut self,
        g: &LGraphArena,
        further_from_normal_node: NodeId,
        closer_to_normal_node: NodeId,
    ) -> Result<(), ElkError> {
        let degree_of_first = |node: NodeId, side: PortSide| -> i32 {
            let ports = g.node_port_side_view_ports(node, side);
            ports.first().map_or(0, |&p| g.port_degree(p) as i32)
        };
        if self.origin_port_position_of(g, further_from_normal_node)?
            > self.origin_port_position_of(g, closer_to_normal_node)?
        {
            self.upper_lower_crossings = degree_of_first(closer_to_normal_node, PortSide::East);
            self.lower_upper_crossings = degree_of_first(further_from_normal_node, PortSide::West);
        } else {
            self.upper_lower_crossings = degree_of_first(closer_to_normal_node, PortSide::West);
            self.lower_upper_crossings = degree_of_first(further_from_normal_node, PortSide::East);
        }
        Ok(())
    }

    fn process_if_north_south_long_edge_dummy_crossing(
        &mut self,
        g: &LGraphArena,
        upper_node: NodeId,
        lower_node: NodeId,
    ) {
        if is_north_south(g, upper_node) && is_long_edge_dummy(g, lower_node) {
            if is_north_of_normal_node(g, upper_node) {
                self.upper_lower_crossings = 1;
            } else {
                self.lower_upper_crossings = 1;
            }
        } else if is_north_south(g, lower_node) && is_long_edge_dummy(g, upper_node) {
            if is_north_of_normal_node(g, lower_node) {
                self.lower_upper_crossings = 1;
            } else {
                self.upper_lower_crossings = 1;
            }
        }
    }

    fn process_if_normal_node_with_ns_ports_and_long_edge_dummy(
        &mut self,
        g: &LGraphArena,
        upper_node: NodeId,
        lower_node: NodeId,
    ) {
        if is_normal(g, upper_node) && is_long_edge_dummy(g, lower_node) {
            self.upper_lower_crossings =
                number_of_north_south_edges(g, upper_node, PortSide::South);
            self.lower_upper_crossings =
                number_of_north_south_edges(g, upper_node, PortSide::North);
        }
        if is_normal(g, lower_node) && is_long_edge_dummy(g, upper_node) {
            self.upper_lower_crossings =
                number_of_north_south_edges(g, lower_node, PortSide::North);
            self.lower_upper_crossings =
                number_of_north_south_edges(g, lower_node, PortSide::South);
        }
    }

    fn origin_port_position_of(&self, g: &LGraphArena, node: NodeId) -> Result<i32, ElkError> {
        let origin = origin_port_of(g, node);
        match self.port_positions.get(&g.port_key(origin)) {
            Some(&p) => Ok(p),
            None => Err(ElkError::Js(NULL_INTEGER_UNBOXED.into())),
        }
    }

    /// `getUpperLowerCrossings()`.
    pub fn upper_lower_crossings(&self) -> i32 {
        self.upper_lower_crossings
    }

    /// `getLowerUpperCrossings()`.
    pub fn lower_upper_crossings(&self) -> i32 {
        self.lower_upper_crossings
    }
}

fn number_of_north_south_edges(g: &LGraphArena, node: NodeId, side: PortSide) -> i32 {
    let mut number_of_edges = 0;
    for port in g.node_port_side_view_ports(node, side) {
        number_of_edges += if g[port].props.has(InternalProperties::PORT_DUMMY) {
            1
        } else {
            0
        };
    }
    number_of_edges
}

fn have_different_origins(g: &LGraphArena, upper_node: NodeId, lower_node: NodeId) -> bool {
    g[upper_node].props.get_opt(InternalProperties::ORIGIN)
        != g[lower_node].props.get_opt(InternalProperties::ORIGIN)
}

fn origin_port_of(g: &LGraphArena, node: NodeId) -> PortId {
    let port = g[node].ports[0];
    match g[port].props.get_opt(InternalProperties::ORIGIN) {
        Some(Origin::LPort(origin)) => origin,
        _ => panic!("a north/south port dummy's port has a port as its origin"),
    }
}

fn is_north_of_normal_node(g: &LGraphArena, upper_node: NodeId) -> bool {
    g[origin_port_of(g, upper_node)].side == PortSide::North
}

fn is_long_edge_dummy(g: &LGraphArena, node: NodeId) -> bool {
    g[node].node_type == NodeType::LongEdge
}

fn is_north_south(g: &LGraphArena, node: NodeId) -> bool {
    g[node].node_type == NodeType::NorthSouthPort
}

fn is_normal(g: &LGraphArena, node: NodeId) -> bool {
    g[node].node_type == NodeType::Normal
}
