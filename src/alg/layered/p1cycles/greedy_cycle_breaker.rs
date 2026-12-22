// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p1cycles/
// GreedyCycleBreaker.java. Changes: functions on the arena; the sources and sinks LinkedLists
// are VecDeques; node ids index the arrays as in Java (a node can be queued, and marked, more
// than once, as in Java); the random generator is the graph's shared one.

use std::collections::VecDeque;

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId};
use crate::alg::layered::intermediate::intermediate_processor_strategy::IntermediateProcessorStrategy;
use crate::alg::layered::layered_phases::LayeredPhases;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::alg::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::error::ElkError;
use crate::graph::properties::RandomRef;

/// `getLayoutProcessorConfiguration(graph)`: `INTERMEDIATE_PROCESSING_CONFIGURATION`.
pub fn layout_processor_configuration() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_after(
        LayeredPhases::P5EdgeRouting,
        IntermediateProcessorStrategy::ReversedEdgeRestorer,
    );
    c
}

/// `GreedyCycleBreaker`: breaks cycles by the greedy heuristic of Eades, Lin and Smyth, choosing
/// among nodes of equal outflow at random.
#[derive(Debug, Default)]
pub struct GreedyCycleBreaker {
    /// indegree values for the nodes.
    indeg: Vec<i32>,
    /// outdegree values for the nodes.
    outdeg: Vec<i32>,
    /// mark for the nodes, inducing an ordering of the nodes.
    mark: Vec<i32>,
    /// list of source nodes.
    sources: VecDeque<NodeId>,
    /// list of sink nodes.
    sinks: VecDeque<NodeId>,
    random: Option<RandomRef>,
}

impl GreedyCycleBreaker {
    pub fn new() -> Self {
        Self::default()
    }

    /// `chooseNodeWithMaxOutflow(nodes)`: one of the nodes, at random.
    fn choose_node_with_max_outflow(&mut self, nodes: &[NodeId]) -> NodeId {
        let random = self.random.as_ref().expect("the graph's random generator");
        let index = random.borrow_mut().next_int_bounded(nodes.len() as i32);
        nodes[index as usize]
    }

    /// `dispose()`.
    fn dispose(&mut self) {
        self.indeg = Vec::new();
        self.outdeg = Vec::new();
        self.mark = Vec::new();
        self.sources.clear();
        self.sinks.clear();
    }

    /// `updateNeighbors(node)`: simulates removing the node, updating its neighbours' degrees and
    /// the source and sink lists.
    fn update_neighbors(&mut self, g: &LGraphArena, node: NodeId) {
        for &port in &g[node].ports {
            for edge in g.port_connected_edges(port) {
                let source = g[edge].source.expect("a source");
                let target = g[edge].target.expect("a target");
                let connected_port = if source == port { target } else { source };
                let endpoint = g[connected_port].owner.expect("a node");

                // exclude self-loops
                if node == endpoint {
                    continue;
                }

                let mut priority = g[edge].props.get(LayeredOptions::PRIORITY_DIRECTION);
                if priority < 0 {
                    priority = 0;
                }
                let index = g[endpoint].id as usize;
                if self.mark[index] == 0 {
                    if target == connected_port {
                        self.indeg[index] -= priority + 1;
                        if self.indeg[index] <= 0 && self.outdeg[index] > 0 {
                            self.sources.push_back(endpoint);
                        }
                    } else {
                        self.outdeg[index] -= priority + 1;
                        if self.outdeg[index] <= 0 && self.indeg[index] > 0 {
                            self.sinks.push_back(endpoint);
                        }
                    }
                }
            }
        }
    }
}

impl ILayoutProcessor for GreedyCycleBreaker {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let nodes = g[layered_graph].layerless_nodes.clone();

        // initialize values for the algorithm
        let mut unprocessed_node_count = nodes.len() as i32;
        self.indeg = vec![0; nodes.len()];
        self.outdeg = vec![0; nodes.len()];
        self.mark = vec![0; nodes.len()];

        let mut index = 0usize;
        for &node in &nodes {
            // the node id is used as index for the indeg, outdeg, and mark arrays
            g[node].id = index as i32;

            for &port in &g[node].ports {
                // calculate the sum of edge priorities
                for &edge in &g[port].incoming_edges {
                    // ignore self-loops
                    if g[g[edge].source.expect("a source")].owner == Some(node) {
                        continue;
                    }
                    let priority = g[edge].props.get(LayeredOptions::PRIORITY_DIRECTION);
                    self.indeg[index] += if priority > 0 { priority + 1 } else { 1 };
                }

                for &edge in &g[port].outgoing_edges {
                    // ignore self-loops
                    if g[g[edge].target.expect("a target")].owner == Some(node) {
                        continue;
                    }
                    let priority = g[edge].props.get(LayeredOptions::PRIORITY_DIRECTION);
                    self.outdeg[index] += if priority > 0 { priority + 1 } else { 1 };
                }
            }

            // collect sources and sinks
            if self.outdeg[index] == 0 {
                self.sinks.push_back(node);
            } else if self.indeg[index] == 0 {
                self.sources.push_back(node);
            }
            index += 1;
        }

        // next rank values used for sinks and sources (from right and from left)
        let mut next_right = -1;
        let mut next_left = 1;

        // assign marks to all nodes
        let mut max_nodes: Vec<NodeId> = Vec::new();
        self.random = g[layered_graph].props.get_opt(InternalProperties::RANDOM);

        while unprocessed_node_count > 0 {
            // sinks are put to the right --> assign negative rank
            while let Some(sink) = self.sinks.pop_front() {
                self.mark[g[sink].id as usize] = next_right;
                next_right -= 1;
                self.update_neighbors(g, sink);
                unprocessed_node_count -= 1;
            }

            // sources are put to the left --> assign positive rank
            while let Some(source) = self.sources.pop_front() {
                self.mark[g[source].id as usize] = next_left;
                next_left += 1;
                self.update_neighbors(g, source);
                unprocessed_node_count -= 1;
            }

            // while there are unprocessed nodes left that are neither sinks nor sources...
            if unprocessed_node_count > 0 {
                let mut max_outflow = i32::MIN;

                // find the set of unprocessed node (=> mark == 0), with the largest out flow
                for &node in &nodes {
                    let id = g[node].id as usize;
                    if self.mark[id] == 0 {
                        let outflow = self.outdeg[id] - self.indeg[id];
                        if outflow >= max_outflow {
                            if outflow > max_outflow {
                                max_nodes.clear();
                                max_outflow = outflow;
                            }
                            max_nodes.push(node);
                        }
                    }
                }

                // randomly select a node from the ones with maximal outflow and put it left
                let max_node = self.choose_node_with_max_outflow(&max_nodes);
                self.mark[g[max_node].id as usize] = next_left;
                next_left += 1;
                self.update_neighbors(g, max_node);
                unprocessed_node_count -= 1;
            }
        }

        // shift negative ranks to positive; this applies to sinks of the graph
        let shift_base = nodes.len() as i32 + 1;
        for mark in self.mark.iter_mut() {
            if *mark < 0 {
                *mark += shift_base;
            }
        }

        // reverse edges that point left
        for &node in &nodes {
            let ports = g[node].ports.clone();
            for port in ports {
                let outgoing_edges = g[port].outgoing_edges.clone();

                // look at the node's outgoing edges
                for edge in outgoing_edges {
                    let target = g[edge].target.expect("a target");
                    let target_ix = g[g[target].owner.expect("a node")].id as usize;
                    if self.mark[g[node].id as usize] > self.mark[target_ix] {
                        g.edge_reverse(edge, layered_graph, true);
                        g[layered_graph].props.set(InternalProperties::CYCLIC, true);
                    }
                }
            }
        }

        self.dispose();
        Ok(())
    }
}
