// Copyright (c) 2014, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/counting/
// AllCrossingsCounter.java. Changes: crossing counts are `f64` (docs/evidence/flow/elk-oob,
// section 5, S2); the IInitializable methods are called by GraphInfoHolder in ELK's order; the
// HyperedgeCrossingsCounter (layers with a port of two or more edges) is not ported: no
// FlowCraft graph has such a port when crossings are counted (0 of the corpus's 7,514
// components; the importer makes one port per edge end and edges are not merged), so counting
// such a layer is an unsupported error.

use super::crossings_counter::{new_int_array, CrossingsCounter};
use crate::alg::layered::graph::{EdgeId, LGraphArena, NodeId, NodeType, PortId};
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;

/// `AllCrossingsCounter`: counts every crossing of a node order.
#[derive(Debug)]
pub struct AllCrossingsCounter {
    crossing_counter: Option<CrossingsCounter>,
    has_hyper_edges_east_of_index: Vec<bool>,
    in_layer_edge_counts: Vec<i32>,
    has_north_south_ports: Vec<bool>,
    n_ports: i32,
}

impl AllCrossingsCounter {
    /// `new AllCrossingsCounter(graph)`.
    pub fn new(graph: &[Vec<NodeId>]) -> Self {
        AllCrossingsCounter {
            crossing_counter: None,
            has_hyper_edges_east_of_index: vec![false; graph.len()],
            in_layer_edge_counts: vec![0; graph.len()],
            has_north_south_ports: vec![false; graph.len()],
            n_ports: 0,
        }
    }

    fn counter(&mut self) -> &mut CrossingsCounter {
        self.crossing_counter
            .as_mut()
            .expect("AllCrossingsCounter: initialized")
    }

    /// `countAllCrossings(currentOrder)`.
    pub fn count_all_crossings(
        &mut self,
        g: &LGraphArena,
        current_order: &[Vec<NodeId>],
    ) -> Result<f64, ElkError> {
        if current_order.is_empty() {
            return Ok(0.0);
        }
        let mut crossings =
            self.counter()
                .count_in_layer_crossings_on_side(g, &current_order[0], PortSide::West);
        crossings += self.counter().count_in_layer_crossings_on_side(
            g,
            &current_order[current_order.len() - 1],
            PortSide::East,
        );
        for layer_index in 0..current_order.len() {
            crossings += self.count_crossings_at(g, layer_index, current_order)?;
        }
        Ok(crossings)
    }

    fn count_crossings_at(
        &mut self,
        g: &LGraphArena,
        layer_index: usize,
        current_order: &[Vec<NodeId>],
    ) -> Result<f64, ElkError> {
        let mut total_crossings = 0.0;
        let left_layer = &current_order[layer_index];
        if layer_index < current_order.len() - 1 {
            let right_layer = &current_order[layer_index + 1];
            if self.has_hyper_edges_east_of_index[layer_index] {
                return Err(ElkError::unsupported(
                    "HyperedgeCrossingsCounter (a port with several edges in crossing minimization)",
                ));
            } else {
                total_crossings =
                    self.counter()
                        .count_crossings_between_layers(g, left_layer, right_layer);
            }
        }

        if self.has_north_south_ports[layer_index] {
            total_crossings += self
                .counter()
                .count_north_south_port_crossings_in_layer(g, left_layer);
        }

        Ok(total_crossings)
    }

    /// `initAtNodeLevel(l, n, nodeOrder)`.
    pub fn init_at_node_level(&mut self, g: &LGraphArena, l: usize, node: NodeId) {
        self.has_north_south_ports[l] |= g[node].node_type == NodeType::NorthSouthPort;
    }

    /// `initAtPortLevel(l, n, p, nodeOrder)`.
    pub fn init_at_port_level(&mut self, g: &mut LGraphArena, l: usize, port: PortId) {
        g[port].id = self.n_ports;
        self.n_ports += 1;
        if g[port].outgoing_edges.len() + g[port].incoming_edges.len() > 1 {
            if g[port].side == PortSide::East {
                self.has_hyper_edges_east_of_index[l] = true;
            } else if g[port].side == PortSide::West && l > 0 {
                self.has_hyper_edges_east_of_index[l - 1] = true;
            }
        }
    }

    /// `initAtEdgeLevel(l, n, p, e, edge, nodeOrder)`.
    pub fn init_at_edge_level(&mut self, g: &LGraphArena, l: usize, port: PortId, edge: EdgeId) {
        let source = g[edge].source.expect("a source");
        let target = g[edge].target.expect("a target");
        if source == port
            && g[g[source].owner.expect("a node")].layer
                == g[g[target].owner.expect("a node")].layer
        {
            self.in_layer_edge_counts[l] += 1;
        }
    }

    /// `initAfterTraversal()`.
    pub fn init_after_traversal(&mut self) {
        let port_pos = new_int_array(self.n_ports as usize);
        self.crossing_counter = Some(CrossingsCounter::new(port_pos));
    }
}
