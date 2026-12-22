// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p4nodes/bk/
// NeighborhoodInformation.java. Changes: a neighbour Pair<LNode, LEdge> is a tuple of ids; the
// comparator is a closure over nodeIndex; the lists are sorted with GWT's merge sort.

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeId};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::java::util::sort;

/// `NeighborhoodInformation`: neighbourhood information for a layered graph that the node placer
/// needs several times and that does not change while it runs.
#[derive(Debug, Default)]
pub struct NeighborhoodInformation {
    /// `nodeCount`: the number of nodes in the graph.
    pub node_count: i32,
    /// `layerIndex`: for a layer `l`, `layer_index[l.id]` is its index.
    pub layer_index: Vec<i32>,
    /// `nodeIndex`: for a node `n`, `node_index[n.id]` is its index within its layer.
    pub node_index: Vec<i32>,
    /// `leftNeighbors`: for a node `n`, `left_neighbors[n.id]` lists its left neighbours with an
    /// edge that connects `n` to each.
    pub left_neighbors: Vec<Vec<(NodeId, EdgeId)>>,
    /// `rightNeighbors`: see `left_neighbors`.
    pub right_neighbors: Vec<Vec<(NodeId, EdgeId)>>,
}

impl NeighborhoodInformation {
    /// `cleanup()`.
    pub fn cleanup(&mut self) {
        self.layer_index.clear();
        self.node_index.clear();
        self.left_neighbors.clear();
        self.right_neighbors.clear();
    }

    /// `buildFor(graph)`: counts the nodes, gives every layer and node its `id`, records each
    /// node's index in its layer, and finds every node's left and right neighbours.
    pub fn build_for(g: &mut LGraphArena, graph: GraphId) -> NeighborhoodInformation {
        let mut ni = NeighborhoodInformation {
            node_count: 0,
            ..NeighborhoodInformation::default()
        };
        for &layer in &g[graph].layers {
            ni.node_count += g[layer].nodes.len() as i32;
        }

        // cache indexes of layers and of nodes
        let mut l_id = 0;
        let mut l_index = 0;
        ni.layer_index = vec![0; g[graph].layers.len()];
        let mut n_id = 0;
        let mut n_index;
        ni.node_index = vec![0; ni.node_count as usize];
        for layer in g[graph].layers.clone() {
            g[layer].id = l_id;
            l_id += 1;
            ni.layer_index[g[layer].id as usize] = l_index;
            l_index += 1;
            n_index = 0;
            for n in g[layer].nodes.clone() {
                g[n].id = n_id;
                n_id += 1;
                ni.node_index[g[n].id as usize] = n_index;
                n_index += 1;
            }
        }

        // determine all left and right neighbors of the graph's nodes
        ni.left_neighbors = Vec::with_capacity(ni.node_count as usize);
        determine_all_left_neighbors(&mut ni, g, graph);
        ni.right_neighbors = Vec::with_capacity(ni.node_count as usize);
        determine_all_right_neighbors(&mut ni, g, graph);

        ni
    }

    /// `NeighborComparator.compare(o1, o2)`: by the neighbours' indices in their layer
    /// (`(int) Math.signum(cmp)`).
    fn compare(&self, g: &LGraphArena, o1: &(NodeId, EdgeId), o2: &(NodeId, EdgeId)) -> i32 {
        let cmp = self.node_index[g[o1.0].id as usize] - self.node_index[g[o2.0].id as usize];
        cmp.signum()
    }
}

/// `determineAllRightNeighbors(ni, graph)`: a right (originally lower) neighbour is a node in a
/// following layer that has an edge coming from the given node.
fn determine_all_right_neighbors(
    ni: &mut NeighborhoodInformation,
    g: &LGraphArena,
    graph: GraphId,
) {
    for &l in &g[graph].layers {
        for &n in &g[l].nodes {
            let mut result: Vec<(NodeId, EdgeId)> = Vec::new();
            let mut max_priority = 0;

            for edge in g.node_outgoing_edges(n) {
                if g.edge_is_self_loop(edge) || g.edge_is_in_layer_edge(edge) {
                    continue;
                }
                let edge_prio = g[edge].props.get(LayeredOptions::PRIORITY_STRAIGHTNESS);
                if edge_prio > max_priority {
                    max_priority = edge_prio;
                    result.clear();
                }
                if edge_prio == max_priority {
                    let target = g[g[edge].target.expect("a target")].owner.expect("a node");
                    result.push((target, edge));
                }
            }

            sort(&mut result, |a, b| ni.compare(g, a, b));

            insert_at(&mut ni.right_neighbors, g[n].id, result);
        }
    }
}

/// `determineAllLeftNeighbors(ni, graph)`: a left (originally upper) neighbour is a node in a
/// previous layer that has an edge pointing to the given node.
fn determine_all_left_neighbors(ni: &mut NeighborhoodInformation, g: &LGraphArena, graph: GraphId) {
    for &l in &g[graph].layers {
        for &n in &g[l].nodes {
            let mut result: Vec<(NodeId, EdgeId)> = Vec::new();
            let mut max_priority = 0;

            for edge in g.node_incoming_edges(n) {
                if g.edge_is_self_loop(edge) || g.edge_is_in_layer_edge(edge) {
                    continue;
                }
                let edge_prio = g[edge].props.get(LayeredOptions::PRIORITY_STRAIGHTNESS);
                if edge_prio > max_priority {
                    max_priority = edge_prio;
                    result.clear();
                }
                if edge_prio == max_priority {
                    let source = g[g[edge].source.expect("a source")].owner.expect("a node");
                    result.push((source, edge));
                }
            }

            sort(&mut result, |a, b| ni.compare(g, a, b));

            insert_at(&mut ni.left_neighbors, g[n].id, result);
        }
    }
}

/// `List.add(index, element)`; the node ids run from 0 in the order the nodes are visited, so the
/// index is always the list's size.
fn insert_at(list: &mut Vec<Vec<(NodeId, EdgeId)>>, index: i32, element: Vec<(NodeId, EdgeId)>) {
    list.insert(index as usize, element);
}
