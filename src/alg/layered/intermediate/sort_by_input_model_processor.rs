// Copyright (c) 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// SortByInputModelProcessor.java. Changes: the lists are sorted as copies and written back (the
// comparators read the graph, and GWT's Collections.sort leaves the list unchanged while it
// sorts its array); the progress monitor's log lines are left out; the map of target node model
// orders is shared by reference as the node's property.

use std::rc::Rc;

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeId, NodeType, PortId};
use crate::alg::layered::intermediate::preserveorder::model_order_node_comparator::ModelOrderNodeComparator;
use crate::alg::layered::intermediate::preserveorder::model_order_port_comparator::ModelOrderPortComparator;
use crate::alg::layered::options::internal_properties::{
    self as InternalProperties, TargetNodeModelOrder,
};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::port_constraints::PortConstraints;
use crate::error::ElkError;
use crate::java::lang::math;
use crate::java::util::{sort, HashMap};

/// `SortByInputModelProcessor`: sorts the nodes of each layer and their ports by model order.
#[derive(Debug, Default)]
pub struct SortByInputModelProcessor;

impl ILayoutProcessor for SortByInputModelProcessor {
    fn process(&mut self, g: &mut LGraphArena, graph: GraphId) -> Result<(), ElkError> {
        let strategy = g[graph]
            .props
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_STRATEGY);
        let long_edge_strategy = g[graph]
            .props
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_LONG_EDGE_STRATEGY);
        let group_order_strategy = g[graph]
            .props
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CM_GROUP_ORDER_STRATEGY);
        let port_model_order = g[graph]
            .props
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_PORT_MODEL_ORDER);

        let layers = g[graph].layers.clone();
        for (layer_index, &layer) in layers.iter().enumerate() {
            g[layer].id = layer_index as i32;
            let previous_layer_index = if layer_index == 0 { 0 } else { layer_index - 1 };
            let previous_layer = layers[previous_layer_index];
            let mut comparator = ModelOrderNodeComparator::new(
                graph,
                g[previous_layer].nodes.clone(),
                strategy,
                long_edge_strategy,
                group_order_strategy,
                true,
            );
            let mut nodes = g[layer].nodes.clone();
            insertion_sort(g, &mut nodes, &mut comparator);
            g[layer].nodes = nodes;

            for node in g[layer].nodes.clone() {
                let port_constraints = g[node].props.get(LayeredOptions::PORT_CONSTRAINTS);
                if port_constraints != PortConstraints::FixedOrder
                    && port_constraints != PortConstraints::FixedPos
                {
                    // Special case:
                    // If two edges (of the same node) have the same target node they should be
                    // next to each other. Therefore all ports that connect to the same node should
                    // have the same (lowest) model order. Get the target node of a port and the
                    // edge it belongs to.
                    let target_node_model_order = long_edge_target_node_preprocessing(g, node);
                    let mut port_comparator = ModelOrderPortComparator::new(
                        graph,
                        g[previous_layer].nodes.clone(),
                        strategy,
                        Some(target_node_model_order),
                        port_model_order,
                    );
                    let mut ports = g[node].ports.clone();
                    {
                        let g: &LGraphArena = g;
                        sort(&mut ports, |&p1, &p2| port_comparator.compare(g, p1, p2));
                    }
                    g[node].ports = ports;
                }
            }

            // Sort nodes after port sorting to also sort dummy feedback nodes from the current
            // layer correctly.
            let mut comparator = ModelOrderNodeComparator::new(
                graph,
                g[previous_layer].nodes.clone(),
                strategy,
                long_edge_strategy,
                group_order_strategy,
                false,
            );
            let mut nodes = g[layer].nodes.clone();
            insertion_sort(g, &mut nodes, &mut comparator);
            g[layer].nodes = nodes;
        }
        Ok(())
    }
}

/// `longEdgeTargetNodePreprocessing(node)`: for each node the outgoing edges of `node` lead to
/// (past long edge dummies), the smallest model order of those edges; sets each port's
/// `LONG_EDGE_TARGET_NODE` and caches the map as the node's `TARGET_NODE_MODEL_ORDER`.
pub fn long_edge_target_node_preprocessing(
    g: &mut LGraphArena,
    node: NodeId,
) -> TargetNodeModelOrder {
    let mut target_node_model_order: HashMap<crate::java::lang::object::IdentityKey<NodeId>, i32> =
        HashMap::new();
    if let Some(cached) = g[node]
        .props
        .get_opt(InternalProperties::TARGET_NODE_MODEL_ORDER)
    {
        return cached;
    }
    let ports: Vec<PortId> = g[node]
        .ports
        .iter()
        .copied()
        .filter(|&p| !g[p].outgoing_edges.is_empty())
        .collect();
    for p in ports {
        let target_node = get_target_node(g, p);
        g[p].props
            .set_opt(InternalProperties::LONG_EDGE_TARGET_NODE, target_node);
        if let Some(target_node) = target_node {
            let mut previous_order = i32::MAX;
            let key = g.node_key(target_node);
            if target_node_model_order.contains_key(&key) {
                previous_order = *target_node_model_order.get(&key).expect("present");
            }
            let edge: EdgeId = g[p].outgoing_edges[0];
            if !g[edge].props.get(InternalProperties::REVERSED) {
                let model_order = g[edge]
                    .props
                    .get_opt(InternalProperties::MODEL_ORDER)
                    .expect("an edge with a model order");
                target_node_model_order.insert(
                    g.node_key(target_node),
                    math::min_int(model_order, previous_order),
                );
            }
        }
    }
    let shared = Rc::new(target_node_model_order);
    g[node].props.set(
        InternalProperties::TARGET_NODE_MODEL_ORDER,
        Rc::clone(&shared),
    );
    shared
}

/// `getTargetNode(port)`: the node the port's first outgoing edge leads to, past dummy nodes;
/// `None` if it ends at a dummy without outgoing edges.
pub fn get_target_node(g: &LGraphArena, port: PortId) -> Option<NodeId> {
    let mut edge = g[port].outgoing_edges[0];
    loop {
        let node = g[g[edge].target.expect("a target")].owner.expect("a node");
        if let Some(target) = g[node].props.get_opt(InternalProperties::LONG_EDGE_TARGET) {
            return g[target].owner;
        }
        let outgoing = g.node_outgoing_edges(node);
        if g[node].node_type != NodeType::Normal && !outgoing.is_empty() {
            edge = outgoing[0];
        } else if g[node].node_type != NodeType::Normal {
            return None;
        }
        if g[node].node_type == NodeType::Normal {
            return Some(node);
        }
    }
}

/// `insertionSort(layer, comparator)`.
pub fn insertion_sort(
    g: &LGraphArena,
    layer: &mut [NodeId],
    comparator: &mut ModelOrderNodeComparator,
) {
    for i in 1..layer.len() {
        let temp = layer[i];
        let mut j = i;
        while j > 0 && comparator.compare(g, layer[j - 1], temp) > 0 {
            layer[j] = layer[j - 1];
            j -= 1;
        }
        layer[j] = temp;
    }
    comparator.clear_transitive_ordering();
}
