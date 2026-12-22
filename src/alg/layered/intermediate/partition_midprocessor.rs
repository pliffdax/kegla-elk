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
// PartitionMidprocessor.java. Changes: functions on the arena; Guava's HashMultimap is GWT's
// HashMap of GWT HashSets (what guava-gwt builds), keyed by the partition and by each node's
// identity hash, drawn where Java hashes the node; the streams are loops in encounter order and
// the sorted stream is GWT's sort.

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::double::compare_int;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{sort, HashMap, HashSet};

/// `PartitionMidprocessor`: adds constraint edges between the nodes of consecutive partitions,
/// which make the layering respect the partitions.
#[derive(Debug, Default)]
pub struct PartitionMidprocessor;

impl ILayoutProcessor for PartitionMidprocessor {
    fn process(&mut self, g: &mut LGraphArena, l_graph: GraphId) -> Result<(), ElkError> {
        // Collect nodes which have a partition set
        let mut partition_to_nodes_map: HashMap<i32, HashSet<IdentityKey<NodeId>>> = HashMap::new();
        let mut total_size = 0usize;

        // Go through all layerless nodes and collect all partition IDs in use
        for &node in &g[l_graph].layerless_nodes {
            let Some(partition) = g[node]
                .props
                .get_opt(LayeredOptions::PARTITIONING_PARTITION)
            else {
                continue;
            };
            // HashMultimap.put: the key's collection, made if missing, then the value added
            let collection = partition_to_nodes_map.get_or_insert_with(partition, HashSet::new);
            if collection.insert(g.node_key(node)) {
                total_size += 1;
            }
        }

        if total_size == 0 {
            // This shouldn't happen, but if it does, there's nothing to do
            return Ok(());
        }

        // Collect a sorted list of partition IDs
        let mut sorted_partition_ids: Vec<i32> = partition_to_nodes_map.keys().copied().collect();
        sort(&mut sorted_partition_ids, |a, b| compare_int(*a, *b));

        // For each pair of consecutive partition IDs (a, b), connect all nodes from partition a
        // to partition b
        let mut id_iterator = sorted_partition_ids.into_iter();
        let mut first_id = id_iterator.next().expect("a partition");
        for second_id in id_iterator {
            let first: Vec<NodeId> = partition_to_nodes_map
                .get(&first_id)
                .expect("a partition's nodes")
                .iter()
                .map(|k| k.object)
                .collect();
            let second: Vec<NodeId> = partition_to_nodes_map
                .get(&second_id)
                .expect("a partition's nodes")
                .iter()
                .map(|k| k.object)
                .collect();
            connect_nodes(g, &first, &second);
            first_id = second_id;
        }
        Ok(())
    }
}

/// `connectNodes(firstPartition, secondPartition)`: an edge from every node of the first
/// collection to every node of the second, through a new port per edge end (one source port per
/// node of the first).
fn connect_nodes(g: &mut LGraphArena, first_partition: &[NodeId], second_partition: &[NodeId]) {
    for &node in first_partition {
        let source_port = g.new_port();
        g.port_set_node(source_port, Some(node));
        g.port_set_side(source_port, PortSide::East);
        g[source_port]
            .props
            .set(InternalProperties::PARTITION_DUMMY, true);

        for &other_node in second_partition {
            let target_port = g.new_port();
            g.port_set_node(target_port, Some(other_node));
            g.port_set_side(target_port, PortSide::West);
            g[target_port]
                .props
                .set(InternalProperties::PARTITION_DUMMY, true);

            let edge = g.new_edge();
            g[edge].props.set(InternalProperties::PARTITION_DUMMY, true);
            g.edge_set_source(edge, Some(source_port));
            g.edge_set_target(edge, Some(target_port));
        }
    }
}
