// Copyright (c) 2016, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// PartitionPreprocessor.java. Changes: functions on the arena; the streams are loops in their
// encounter order (the edges to reverse are all collected before the first is reversed, as the
// Java collects them); the assertion of mustBeReversed is left out; the BFS's HashSet is GWT's,
// keyed by each node's identity hash, drawn where Java hashes the node.

use std::collections::VecDeque;

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeId};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;
use crate::java::util::HashSet;

/// The priority to set on added constraint edges (arbitrary, large value).
const PARTITION_CONSTRAINT_EDGE_PRIORITY: i32 = 1_000;

/// `PartitionPreprocessor`: reverses edges that connect higher-index to lower-index partitions.
#[derive(Debug, Default)]
pub struct PartitionPreprocessor;

impl ILayoutProcessor for PartitionPreprocessor {
    fn process(&mut self, g: &mut LGraphArena, l_graph: GraphId) -> Result<(), ElkError> {
        // Find all edges that must be reversed, and then reverse them
        let partitioned_nodes: Vec<NodeId> = g[l_graph]
            .layerless_nodes
            .iter()
            .copied()
            .filter(|&n| g[n].props.has(LayeredOptions::PARTITIONING_PARTITION))
            .collect();
        let mut edges_to_be_reversed: Vec<EdgeId> = Vec::new();
        for &l_node in &g[l_graph].layerless_nodes {
            if !g[l_node].props.has(LayeredOptions::PARTITIONING_PARTITION) {
                continue;
            }
            for l_edge in g.node_outgoing_edges(l_node) {
                if must_be_reversed(g, l_edge, &partitioned_nodes) {
                    edges_to_be_reversed.push(l_edge);
                }
            }
        }

        for l_edge in edges_to_be_reversed {
            reverse(g, l_edge, l_graph);
        }
        Ok(())
    }
}

fn source_node(g: &LGraphArena, edge: EdgeId) -> NodeId {
    g[g[edge].source.expect("a source")].owner.expect("a node")
}

fn target_node(g: &LGraphArena, edge: EdgeId) -> NodeId {
    g[g[edge].target.expect("a target")].owner.expect("a node")
}

fn partition(g: &LGraphArena, node: NodeId) -> i32 {
    g[node]
        .props
        .get_opt(LayeredOptions::PARTITIONING_PARTITION)
        .expect("a node with a partition")
}

/// `mustBeReversed(lEdge, partitionedNodes)`.
fn must_be_reversed(g: &LGraphArena, l_edge: EdgeId, partitioned_nodes: &[NodeId]) -> bool {
    let source = source_node(g, l_edge);
    let target = target_node(g, l_edge);
    if g[target].props.has(LayeredOptions::PARTITIONING_PARTITION) {
        // This is the easy mode, the partitions are connected directly.
        let source_partition = partition(g, source);
        let target_partition = partition(g, target);

        // We need to reverse an edge if sourcePartition > targetPartition
        source_partition.cmp(&target_partition) == std::cmp::Ordering::Greater
    } else {
        // Traverse the graph breadth first and check whether a partitioned node with a lower
        // partition can be reached.
        let source_partition = partition(g, source);
        // Remove all partitioned nodes with a higher partition ID than the source partition.
        let partitioned_nodes_with_lower_partition: Vec<NodeId> = partitioned_nodes
            .iter()
            .copied()
            .filter(|&n| partition(g, n) < source_partition)
            .collect();

        // Find the paths between the source node and all partitioned nodes with a lower
        // partition ID.
        let mut queue: VecDeque<NodeId> = VecDeque::new();
        let mut visited = HashSet::new();
        queue.push_back(source);
        visited.insert(g.node_key(source));
        while let Some(current_node) = queue.pop_front() {
            if partitioned_nodes_with_lower_partition.contains(&current_node) {
                // We found a partitioned node with a lower partition ID, so we need to reverse
                // the edge connecting it to the source node.
                return true;
            }
            // Doing bfs to find all partitioned nodes with a lower partition ID if they can be
            // reached.
            for outgoing_edge in g.node_outgoing_edges(current_node) {
                let target_node = target_node(g, outgoing_edge);
                let key = g.node_key(target_node);
                if !visited.contains(&key) {
                    visited.insert(key);
                    queue.push_back(target_node);
                }
            }
        }
        // No node with a lower partition ID was found, so we do not need to reverse any edges.
        false
    }
}

/// `reverse(lEdge, lGraph)`: reverses the edge and raises its direction priority.
fn reverse(g: &mut LGraphArena, l_edge: EdgeId, l_graph: GraphId) {
    g.edge_reverse(l_edge, l_graph, true);

    // If the user has set a priority, add that to our base priority
    let mut priority = PARTITION_CONSTRAINT_EDGE_PRIORITY;

    if g[l_edge].props.has(LayeredOptions::PRIORITY_DIRECTION) {
        priority += g[l_edge].props.get(LayeredOptions::PRIORITY_DIRECTION);
    }

    g[l_edge]
        .props
        .set(LayeredOptions::PRIORITY_DIRECTION, priority);
}
