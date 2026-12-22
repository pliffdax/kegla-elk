// Copyright (c) 2020, 2023 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// preserveorder/ModelOrderNodeComparator.java. Changes: `compare` takes the graph; the maps of
// transitive decisions are GWT hash containers keyed by the nodes' identity hashes, as in Java
// (their update is shared with ModelOrderPortComparator); assertions, which GWT drops, are left
// out, and the code after `assert (false)` runs, as in elkjs.

use super::cm_group_model_order_calculator::calculate_model_order_or_group_model_order;
use super::model_order_port_comparator::{update_associations, ModelOrderPortComparator};
use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, NodeType, PortId};
use crate::alg::layered::options::group_order_strategy::GroupOrderStrategy;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::long_edge_ordering_strategy::LongEdgeOrderingStrategy;
use crate::alg::layered::options::ordering_strategy::OrderingStrategy;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{HashMap, HashSet};

type NodeKey = IdentityKey<NodeId>;

/// `ModelOrderNodeComparator`: orders the nodes of a layer by model order and by the order of
/// the nodes they connect to in the previous layer, remembering its decisions transitively.
#[derive(Debug)]
pub struct ModelOrderNodeComparator {
    previous_layer: Vec<NodeId>,
    graph: GraphId,
    ordering_strategy: OrderingStrategy,
    #[allow(dead_code)]
    group_order_strategy: GroupOrderStrategy,
    bigger_than: HashMap<NodeKey, HashSet<NodeKey>>,
    smaller_than: HashMap<NodeKey, HashSet<NodeKey>>,
    long_edge_node_order: LongEdgeOrderingStrategy,
    before_ports: bool,
}

impl ModelOrderNodeComparator {
    /// `new ModelOrderNodeComparator(graph, previousLayer, orderingStrategy,
    /// longEdgeOrderingStrategy, groupOrderStrategy, beforePorts)`, with the previous layer's
    /// nodes (a copy of a `Layer`'s, or an `LNode[]`).
    pub fn new(
        graph: GraphId,
        previous_layer: Vec<NodeId>,
        ordering_strategy: OrderingStrategy,
        long_edge_ordering_strategy: LongEdgeOrderingStrategy,
        group_order_strategy: GroupOrderStrategy,
        before_ports: bool,
    ) -> Self {
        ModelOrderNodeComparator {
            previous_layer,
            graph,
            ordering_strategy,
            group_order_strategy,
            bigger_than: HashMap::new(),
            smaller_than: HashMap::new(),
            long_edge_node_order: long_edge_ordering_strategy,
            before_ports,
        }
    }

    /// `compare(n1, n2)`.
    pub fn compare(&mut self, g: &LGraphArena, n1: NodeId, n2: NodeId) -> i32 {
        let k1 = g.node_key(n1);
        let k2 = g.node_key(n2);
        if !self.bigger_than.contains_key(&k1) {
            self.bigger_than.insert(k1, HashSet::new());
        } else if self
            .bigger_than
            .get(&k1)
            .expect("present")
            .contains(&g.node_key(n2))
        {
            return 1;
        }
        if !self.bigger_than.contains_key(&g.node_key(n2)) {
            self.bigger_than.insert(k2, HashSet::new());
        } else if self
            .bigger_than
            .get(&k2)
            .expect("present")
            .contains(&g.node_key(n1))
        {
            return -1;
        }
        if !self.smaller_than.contains_key(&g.node_key(n1)) {
            self.smaller_than.insert(k1, HashSet::new());
        } else if self
            .smaller_than
            .get(&k1)
            .expect("present")
            .contains(&g.node_key(n2))
        {
            return -1;
        }
        if !self.smaller_than.contains_key(&g.node_key(n2)) {
            self.smaller_than.insert(k2, HashSet::new());
        } else if self
            .bigger_than
            .get(&k2)
            .expect("present")
            .contains(&g.node_key(n1))
        {
            return 1;
        }

        // If no model order is set, the one node is a dummy node and the nodes should be ordered
        // by the connected edges.
        if self.ordering_strategy == OrderingStrategy::PreferEdges
            || !g[n1].props.has(InternalProperties::MODEL_ORDER)
            || !g[n2].props.has(InternalProperties::MODEL_ORDER)
        {
            // In this case the order of the connected nodes in the previous layer should be
            // respected
            let p1_source_port = first_source_port_from_previous_layer(g, n1);
            let p2_source_port = first_source_port_from_previous_layer(g, n2);
            // Case both nodes are connected to the previous layer.
            if let (Some(p1_source_port), Some(p2_source_port)) = (p1_source_port, p2_source_port) {
                // Get the corresponding nodes
                let p1_node = g[p1_source_port].owner.expect("a node");
                let p2_node = g[p2_source_port].owner.expect("a node");
                // Case both connected to the same node.
                if p1_node == p2_node {
                    // Find the first port of the source node.
                    for &port in &g[p1_node].ports {
                        if port == p1_source_port {
                            self.update_bigger_and_smaller_associations(g, n2, n1);
                            return -1;
                        } else if port == p2_source_port {
                            self.update_bigger_and_smaller_associations(g, n1, n2);
                            return 1;
                        }
                    }
                    // Unreachable (assert false in ELK, which GWT drops)
                    let n1_edge_order = self.model_order_from_connected_edges(g, n1);
                    let n2_edge_order = self.model_order_from_connected_edges(g, n2);
                    if n1_edge_order > n2_edge_order {
                        self.update_bigger_and_smaller_associations(g, n1, n2);
                        return 1;
                    } else {
                        self.update_bigger_and_smaller_associations(g, n2, n1);
                        return -1;
                    }
                }

                // Else the nodes are ordered by the position of the connected nodes in the
                // previous layer.
                for &previous_node in &self.previous_layer.clone() {
                    if previous_node == p1_node {
                        self.update_bigger_and_smaller_associations(g, n2, n1);
                        return -1;
                    } else if previous_node == p2_node {
                        self.update_bigger_and_smaller_associations(g, n1, n2);
                        return 1;
                    }
                }
            }

            // One node has no source port
            if p1_source_port.is_some() && p2_source_port.is_none()
                || p1_source_port.is_none() && p2_source_port.is_some()
            {
                let compared_with_long_edge_feedback = self.handle_helper_dummy_nodes(g, n1, n2);
                if compared_with_long_edge_feedback != 0 {
                    if compared_with_long_edge_feedback > 0 {
                        self.update_bigger_and_smaller_associations(g, n1, n2);
                    } else {
                        self.update_bigger_and_smaller_associations(g, n2, n1);
                    }
                    return compared_with_long_edge_feedback;
                }
                // check which of the nodes has no model order
                if !g[n1].props.has(InternalProperties::MODEL_ORDER)
                    || !g[n2].props.has(InternalProperties::MODEL_ORDER)
                {
                    // Return the node with the model order first
                    let n1_model_order = self.model_order_from_connected_edges(g, n1);
                    let n2_model_order = self.model_order_from_connected_edges(g, n2);
                    if n1_model_order > n2_model_order {
                        self.update_bigger_and_smaller_associations(g, n1, n2);
                        return 1;
                    } else {
                        self.update_bigger_and_smaller_associations(g, n2, n1);
                        return -1;
                    }
                }
            }

            // Both nodes have no source port
            if p1_source_port.is_none() && p2_source_port.is_none() {
                let compared_with_long_edge_feedback = self.handle_helper_dummy_nodes(g, n1, n2);
                if compared_with_long_edge_feedback != 0 {
                    if compared_with_long_edge_feedback > 0 {
                        self.update_bigger_and_smaller_associations(g, n1, n2);
                    } else {
                        self.update_bigger_and_smaller_associations(g, n2, n1);
                    }
                    return compared_with_long_edge_feedback;
                }
            }
        }

        // Order nodes by their order in the model.
        if g[n1].props.has(InternalProperties::MODEL_ORDER)
            && g[n2].props.has(InternalProperties::MODEL_ORDER)
        {
            let offset = g[self.graph]
                .props
                .get_opt(InternalProperties::MAX_MODEL_ORDER_NODES)
                .expect("the maximal model order of nodes");
            let n1_model_order = calculate_model_order_or_group_model_order(
                &g[n1].props,
                &g[n2].props,
                g,
                self.graph,
                offset,
            );
            let n2_model_order = calculate_model_order_or_group_model_order(
                &g[n2].props,
                &g[n1].props,
                g,
                self.graph,
                offset,
            );
            if n1_model_order > n2_model_order {
                self.update_bigger_and_smaller_associations(g, n1, n2);
                1
            } else {
                self.update_bigger_and_smaller_associations(g, n2, n1);
                -1
            }
        } else {
            self.update_bigger_and_smaller_associations(g, n2, n1);
            -1
        }
    }

    /// `getModelOrderFromConnectedEdges(n)`.
    fn model_order_from_connected_edges(&self, g: &LGraphArena, n: NodeId) -> i32 {
        let source_port = g[n]
            .ports
            .iter()
            .copied()
            .find(|&p| !g[p].incoming_edges.is_empty());
        if let Some(source_port) = source_port {
            let edge = g[source_port].incoming_edges[0];
            return g[edge]
                .props
                .get_opt(InternalProperties::MODEL_ORDER)
                .expect("an edge with a model order");
        }
        // Set to -1 to sort nodes without a connection first
        self.long_edge_node_order.return_value()
    }

    fn update_bigger_and_smaller_associations(
        &mut self,
        g: &LGraphArena,
        bigger: NodeId,
        smaller: NodeId,
    ) {
        update_associations(
            &mut self.bigger_than,
            &mut self.smaller_than,
            g.node_key(bigger),
            g.node_key(smaller),
        );
    }

    /// `handleHelperDummyNodes(n1, n2)`.
    fn handle_helper_dummy_nodes(&mut self, g: &LGraphArena, n1: NodeId, n2: NodeId) -> i32 {
        let t1 = g[n1].node_type;
        let t2 = g[n2].node_type;
        if t1 == NodeType::LongEdge && t2 == NodeType::Normal {
            let dummy_node_source_node = node_of(g, first_incoming_source_port_of_node(g, n1));
            let dummy_node_target_node = node_of(g, first_outgoing_target_port_of_node(g, n1));
            let dummy_layer_id = layer_id(g, n1);
            if layer_id(g, dummy_node_source_node) != dummy_layer_id
                && layer_id(g, dummy_node_target_node) != dummy_layer_id
            {
                return 0;
            }
            if dummy_node_source_node == n2 {
                self.update_bigger_and_smaller_associations(g, n1, n2);
                1
            } else {
                if dummy_node_target_node == n2 {
                    self.update_bigger_and_smaller_associations(g, n1, n2);
                    return 1;
                }
                self.compare(g, dummy_node_source_node, n2)
            }
        } else if t1 == NodeType::Normal && t2 == NodeType::LongEdge {
            let dummy_node_source_node = node_of(g, first_incoming_source_port_of_node(g, n2));
            let dummy_node_target_node = node_of(g, first_outgoing_target_port_of_node(g, n2));
            let dummy_layer_id = layer_id(g, n1);
            if layer_id(g, dummy_node_source_node) != dummy_layer_id
                && layer_id(g, dummy_node_target_node) != dummy_layer_id
            {
                return 0;
            }
            if dummy_node_source_node == n1 {
                self.update_bigger_and_smaller_associations(g, n2, n1);
                -1
            } else {
                if dummy_node_target_node == n1 {
                    self.update_bigger_and_smaller_associations(g, n2, n1);
                    return -1;
                }
                self.compare(g, n1, dummy_node_source_node)
            }
        } else if t1 == NodeType::LongEdge && t2 == NodeType::LongEdge {
            let n1_dummy_node_source_port = first_incoming_source_port_of_node(g, n1);
            let n1_dummy_node_target_port = first_outgoing_target_port_of_node(g, n1);
            let n1_dummy_source_node = node_of(g, n1_dummy_node_source_port);
            let n1_dummy_target_node = node_of(g, n1_dummy_node_target_port);
            let n1_layer_id = layer_id(g, n1);
            let mut n1_source_feedback_node = false;
            let mut n1_target_feedback_node = false;

            let n2_dummy_node_source_port = first_incoming_source_port_of_node(g, n2);
            let n2_dummy_node_target_port = first_outgoing_target_port_of_node(g, n2);
            let n2_dummy_source_node = node_of(g, n2_dummy_node_source_port);
            let n2_dummy_target_node = node_of(g, n2_dummy_node_target_port);
            let n2_layer_id = layer_id(g, n2);
            let mut n2_source_feedback_node = false;
            let mut n2_target_feedback_node = false;

            let mut n1_reference_node = n1;
            let mut n2_reference_node = n2;

            if layer_id(g, n1_dummy_source_node) == n1_layer_id {
                n1_source_feedback_node = true;
                n1_reference_node = n1_dummy_source_node;
            } else if layer_id(g, n1_dummy_target_node) == n1_layer_id {
                n1_target_feedback_node = true;
                n1_reference_node = n1_dummy_target_node;
            }

            if layer_id(g, n2_dummy_source_node) == n2_layer_id {
                n2_source_feedback_node = true;
                n2_reference_node = n2_dummy_source_node;
            } else if layer_id(g, n2_dummy_target_node) == n2_layer_id {
                n2_target_feedback_node = true;
                n2_reference_node = n2_dummy_target_node;
            }

            if n1_reference_node == n2_reference_node {
                if self.before_ports {
                    if n1_source_feedback_node && n2_source_feedback_node {
                        let return_value = ModelOrderPortComparator::new(
                            self.graph,
                            self.previous_layer.clone(),
                            self.ordering_strategy,
                            None,
                            n2_target_feedback_node,
                        )
                        .compare(
                            g,
                            n1_dummy_node_source_port,
                            n2_dummy_node_source_port,
                        );
                        if return_value > 0 {
                            self.update_bigger_and_smaller_associations(g, n2, n1);
                            return 1;
                        } else {
                            self.update_bigger_and_smaller_associations(g, n1, n2);
                            return -1;
                        }
                    } else if n1_source_feedback_node && n2_target_feedback_node {
                        self.update_bigger_and_smaller_associations(g, n2, n1);
                        return 1;
                    } else if n1_target_feedback_node && n2_source_feedback_node {
                        self.update_bigger_and_smaller_associations(g, n1, n2);
                        return -1;
                    } else if n1_target_feedback_node && n2_target_feedback_node {
                        return 0;
                    }
                } else {
                    for &port in &g[n1_reference_node].ports {
                        if n1_dummy_node_source_port == port {
                            self.update_bigger_and_smaller_associations(g, n2, n1);
                            return -1;
                        } else if n2_dummy_node_source_port == port {
                            self.update_bigger_and_smaller_associations(g, n1, n2);
                            return 1;
                        }
                    }
                }
            }
            self.compare(g, n1_reference_node, n2_reference_node)
        } else {
            0
        }
    }

    /// `clearTransitiveOrdering()`.
    pub fn clear_transitive_ordering(&mut self) {
        self.bigger_than = HashMap::new();
        self.smaller_than = HashMap::new();
    }
}

/// The source port of the first incoming edge of a port of `n` whose source lies in the layer
/// before `n`'s (by layer id).
fn first_source_port_from_previous_layer(g: &LGraphArena, n: NodeId) -> Option<PortId> {
    for &p in &g[n].ports {
        if !g[p].incoming_edges.is_empty() {
            let source = g[g[p].incoming_edges[0]].source.expect("a source");
            if layer_id(g, node_of(g, source)) == layer_id(g, n) - 1 {
                return Some(source);
            }
        }
    }
    None
}

fn node_of(g: &LGraphArena, port: PortId) -> NodeId {
    g[port].owner.expect("a port of a node")
}

fn layer_id(g: &LGraphArena, node: NodeId) -> i32 {
    g[g[node].layer.expect("a node in a layer")].id
}

/// `getFirstIncomingSourcePortOfNode(node)`.
fn first_incoming_source_port_of_node(g: &LGraphArena, node: NodeId) -> PortId {
    let port = g[node]
        .ports
        .iter()
        .copied()
        .find(|&p| !g[p].incoming_edges.is_empty())
        .expect("a port with an incoming edge");
    g[g[port].incoming_edges[0]].source.expect("a source")
}

/// `getFirstOutgoingTargetPortOfNode(node)`.
fn first_outgoing_target_port_of_node(g: &LGraphArena, node: NodeId) -> PortId {
    let port = g[node]
        .ports
        .iter()
        .copied()
        .find(|&p| !g[p].outgoing_edges.is_empty())
        .expect("a port with an outgoing edge");
    g[g[port].outgoing_edges[0]].target.expect("a target")
}
