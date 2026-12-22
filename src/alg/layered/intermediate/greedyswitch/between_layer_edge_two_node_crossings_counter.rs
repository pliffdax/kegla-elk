// Copyright (c) 2014, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// greedyswitch/BetweenLayerEdgeTwoNodeCrossingsCounter.java. Changes: the node order Java keeps
// a reference to is passed to the methods that read it; the inner classes AdjacencyList and
// Adjacency are structs here; a port missing from `portPositions` (an edge to a layer that is not
// a neighbour of the free layer) is unboxed from null as elkjs does it, which raises the
// JavaScript TypeError `Cannot read properties of null (reading 'a')` (docs/evidence/flow/
// elk-oob, section 3, T1).

use super::super::super::p3order::counting::cross_min_util;
use crate::alg::layered::graph::{EdgeId, LGraphArena, NodeId, PortId};
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{sort, HashMap};

/// elkjs's error when an `Integer` read from a map is null and unboxed.
pub const NULL_INTEGER_UNBOXED: &str = "Cannot read properties of null (reading 'a')";

/// `BetweenLayerEdgeTwoNodeCrossingsCounter`: counts the crossings between the edges of two
/// nodes of the free layer and the neighbouring layers, in both orders.
#[derive(Debug)]
pub struct BetweenLayerEdgeTwoNodeCrossingsCounter {
    upper_lower_crossings: i32,
    lower_upper_crossings: i32,
    free_layer_index: usize,
    port_positions: HashMap<IdentityKey<PortId>, i32>,
    eastern_adjacencies: HashMap<IdentityKey<NodeId>, AdjacencyList>,
    western_adjacencies: HashMap<IdentityKey<NodeId>, AdjacencyList>,
}

impl BetweenLayerEdgeTwoNodeCrossingsCounter {
    /// `new BetweenLayerEdgeTwoNodeCrossingsCounter(currentNodeOrder, freeLayerIndex)`.
    pub fn new(
        g: &LGraphArena,
        current_node_order: &[Vec<NodeId>],
        free_layer_index: usize,
    ) -> Self {
        let mut counter = BetweenLayerEdgeTwoNodeCrossingsCounter {
            upper_lower_crossings: 0,
            lower_upper_crossings: 0,
            free_layer_index,
            port_positions: HashMap::new(),
            eastern_adjacencies: HashMap::new(),
            western_adjacencies: HashMap::new(),
        };
        counter.set_port_positions_for_neighbouring_layers(g, current_node_order);
        counter
    }

    fn set_port_positions_for_neighbouring_layers(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
    ) {
        if self.free_layer_index > 0 {
            self.set_port_positions_for_layer(g, order, self.free_layer_index - 1, PortSide::East);
        }
        if self.free_layer_index < order.len() - 1 {
            self.set_port_positions_for_layer(g, order, self.free_layer_index + 1, PortSide::West);
        }
    }

    fn set_port_positions_for_layer(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        layer_index: usize,
        port_side: PortSide,
    ) {
        let mut port_id = 0;
        for &node in &order[layer_index] {
            for port in cross_min_util::in_north_south_east_west_order(g, node, port_side) {
                self.port_positions.insert(g.port_key(port), port_id);
                port_id += 1;
            }
        }
    }

    /// `countBothSideCrossings(upperNode, lowerNode)`.
    pub fn count_both_side_crossings(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        upper_node: NodeId,
        lower_node: NodeId,
    ) -> Result<(), ElkError> {
        self.reset_crossing_count();
        if upper_node == lower_node {
            return Ok(());
        }
        self.add_crossings(g, order, upper_node, lower_node, PortSide::West)?;
        self.add_crossings(g, order, upper_node, lower_node, PortSide::East)
    }

    /// `countEasternEdgeCrossings(upperNode, lowerNode)`.
    pub fn count_eastern_edge_crossings(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        upper_node: NodeId,
        lower_node: NodeId,
    ) -> Result<(), ElkError> {
        self.reset_crossing_count();
        if upper_node == lower_node {
            return Ok(());
        }
        self.add_crossings(g, order, upper_node, lower_node, PortSide::East)
    }

    /// `countWesternEdgeCrossings(upperNode, lowerNode)`.
    pub fn count_western_edge_crossings(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        upper_node: NodeId,
        lower_node: NodeId,
    ) -> Result<(), ElkError> {
        self.reset_crossing_count();
        if upper_node == lower_node {
            return Ok(());
        }
        self.add_crossings(g, order, upper_node, lower_node, PortSide::West)
    }

    fn reset_crossing_count(&mut self) {
        self.upper_lower_crossings = 0;
        self.lower_upper_crossings = 0;
    }

    /// `addEasternCrossings` / `addWesternCrossings`.
    fn add_crossings(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        upper_node: NodeId,
        lower_node: NodeId,
        side: PortSide,
    ) -> Result<(), ElkError> {
        self.ensure_adjacencies(g, order, side)?;
        let adjacencies = if side == PortSide::East {
            &mut self.eastern_adjacencies
        } else {
            &mut self.western_adjacencies
        };
        let mut upper = adjacencies
            .get(&g.node_key(upper_node))
            .expect("a node of the free layer")
            .clone();
        upper.reset();
        let mut lower = adjacencies
            .get(&g.node_key(lower_node))
            .expect("a node of the free layer")
            .clone();
        lower.reset();

        if upper.size() != 0 && lower.size() != 0 {
            self.count_crossings_by_merging_adjacency_lists(&mut upper, &mut lower);
        }

        // The lists are objects shared with the map in Java: write the state back.
        let adjacencies = if side == PortSide::East {
            &mut self.eastern_adjacencies
        } else {
            &mut self.western_adjacencies
        };
        if let Some(a) = adjacencies.get_mut(&g.node_key(upper_node)) {
            *a = upper;
        }
        if upper_node != lower_node {
            if let Some(a) = adjacencies.get_mut(&g.node_key(lower_node)) {
                *a = lower;
            }
        }
        Ok(())
    }

    /// The first call of `getAdjacencyFor` on an empty map fills it for every node of the free
    /// layer.
    fn ensure_adjacencies(
        &mut self,
        g: &LGraphArena,
        order: &[Vec<NodeId>],
        side: PortSide,
    ) -> Result<(), ElkError> {
        let empty = if side == PortSide::East {
            self.eastern_adjacencies.is_empty()
        } else {
            self.western_adjacencies.is_empty()
        };
        if empty {
            for &n in &order[self.free_layer_index] {
                let list = AdjacencyList::new(g, n, side, &self.port_positions)?;
                let adjacencies = if side == PortSide::East {
                    &mut self.eastern_adjacencies
                } else {
                    &mut self.western_adjacencies
                };
                adjacencies.insert(g.node_key(n), list);
            }
        }
        Ok(())
    }

    fn count_crossings_by_merging_adjacency_lists(
        &mut self,
        upper_adjacencies: &mut AdjacencyList,
        lower_adjacencies: &mut AdjacencyList,
    ) {
        while !upper_adjacencies.is_empty() && !lower_adjacencies.is_empty() {
            if is_below(upper_adjacencies.first(), lower_adjacencies.first()) {
                self.upper_lower_crossings += upper_adjacencies.size();
                lower_adjacencies.remove_first();
            } else if is_below(lower_adjacencies.first(), upper_adjacencies.first()) {
                self.lower_upper_crossings += lower_adjacencies.size();
                upper_adjacencies.remove_first();
            } else {
                self.upper_lower_crossings +=
                    upper_adjacencies.count_adjacencies_below_node_of_first_port();
                self.lower_upper_crossings +=
                    lower_adjacencies.count_adjacencies_below_node_of_first_port();
                upper_adjacencies.remove_first();
                lower_adjacencies.remove_first();
            }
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

fn is_below(first_port: i32, second_port: i32) -> bool {
    first_port > second_port
}

/// `Adjacency`.
#[derive(Clone, Debug)]
struct Adjacency {
    position: i32,
    cardinality: i32,
    current_cardinality: i32,
}

impl Adjacency {
    fn reset(&mut self) {
        self.current_cardinality = self.cardinality;
    }
}

/// `AdjacencyList`: the positions of the ports one side of a node connects to, sorted.
#[derive(Clone, Debug)]
struct AdjacencyList {
    adjacency_list: Vec<Adjacency>,
    size: i32,
    current_size: i32,
    current_index: usize,
}

impl AdjacencyList {
    fn new(
        g: &LGraphArena,
        node: NodeId,
        side: PortSide,
        port_positions: &HashMap<IdentityKey<PortId>, i32>,
    ) -> Result<Self, ElkError> {
        let mut list = AdjacencyList {
            adjacency_list: Vec::new(),
            size: 0,
            current_size: 0,
            current_index: 0,
        };
        // getAdjacenciesSortedByPosition()
        list.iterate_trough_edges_collecting_adjacencies(g, node, side, port_positions)?;
        sort(&mut list.adjacency_list, |a, b| {
            if a.position < b.position {
                -1
            } else if a.position == b.position {
                0
            } else {
                1
            }
        });
        Ok(list)
    }

    fn iterate_trough_edges_collecting_adjacencies(
        &mut self,
        g: &LGraphArena,
        node: NodeId,
        side: PortSide,
        port_positions: &HashMap<IdentityKey<PortId>, i32>,
    ) -> Result<(), ElkError> {
        for port in cross_min_util::in_north_south_east_west_order(g, node, side) {
            let edges = if side == PortSide::West {
                &g[port].incoming_edges
            } else {
                &g[port].outgoing_edges
            };
            for &edge in edges {
                if !g.edge_is_self_loop(edge) && is_not_in_layer(g, edge) {
                    self.add_adjacency_of(g, edge, side, port_positions)?;
                    self.size += 1;
                    self.current_size += 1;
                }
            }
        }
        Ok(())
    }

    fn add_adjacency_of(
        &mut self,
        g: &LGraphArena,
        edge: EdgeId,
        side: PortSide,
        port_positions: &HashMap<IdentityKey<PortId>, i32>,
    ) -> Result<(), ElkError> {
        let adjacent_port = if side == PortSide::West {
            g[edge].source.expect("a source")
        } else {
            g[edge].target.expect("a target")
        };
        let Some(&adjacent_port_position) = port_positions.get(&g.port_key(adjacent_port)) else {
            return Err(ElkError::Js(NULL_INTEGER_UNBOXED.into()));
        };
        match self.adjacency_list.last_mut() {
            Some(last) if last.position == adjacent_port_position => {
                last.cardinality += 1;
                last.current_cardinality += 1;
            }
            _ => self.adjacency_list.push(Adjacency {
                position: adjacent_port_position,
                cardinality: 1,
                current_cardinality: 1,
            }),
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.current_index = 0;
        self.current_size = self.size;
        if !self.is_empty() {
            self.adjacency_list[self.current_index].reset();
        }
    }

    fn count_adjacencies_below_node_of_first_port(&self) -> i32 {
        self.current_size - self.adjacency_list[self.current_index].current_cardinality
    }

    fn remove_first(&mut self) {
        if self.is_empty() {
            return;
        }

        let current_entry = &mut self.adjacency_list[self.current_index];
        if current_entry.current_cardinality == 1 {
            self.increment_current_index();
        } else {
            current_entry.current_cardinality -= 1;
        }
        self.current_size -= 1;
    }

    fn increment_current_index(&mut self) {
        self.current_index += 1;
        if self.current_index < self.adjacency_list.len() {
            self.adjacency_list[self.current_index].reset();
        }
    }

    fn is_empty(&self) -> bool {
        self.current_size == 0
    }

    fn first(&self) -> i32 {
        self.adjacency_list[self.current_index].position
    }

    fn size(&self) -> i32 {
        self.current_size
    }
}

fn is_not_in_layer(g: &LGraphArena, edge: EdgeId) -> bool {
    let s = g[g[edge].source.expect("a source")].owner.expect("a node");
    let t = g[g[edge].target.expect("a target")].owner.expect("a node");
    g[s].layer != g[t].layer
}
