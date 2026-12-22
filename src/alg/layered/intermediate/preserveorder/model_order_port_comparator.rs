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
// preserveorder/ModelOrderPortComparator.java. Changes: `compare` takes the graph; the maps of
// transitive decisions are GWT hash containers keyed by the ports' identity hashes, as in Java;
// iterating a set while `updateBiggerAndSmallerAssociations` adds to others iterates a copy (the
// set iterated is never one of those changed); the inner PortSideComparator is inlined.

use crate::alg::layered::graph::{GraphId, LGraphArena, LayerId, NodeId, NodeType, PortId};
use crate::alg::layered::intermediate::preserveorder::cm_group_model_order_calculator::calculate_model_order_or_group_model_order;
use crate::alg::layered::options::internal_properties::{
    self as InternalProperties, TargetNodeModelOrder,
};
use crate::alg::layered::options::ordering_strategy::OrderingStrategy;
use crate::core::options::port_side::PortSide;
use crate::java::lang::double;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{HashMap, HashSet, JavaEnum};

type PortKey = IdentityKey<PortId>;

/// `ModelOrderPortComparator`: orders the ports of a node by the model order of the edges and
/// nodes they connect to, remembering its decisions transitively.
#[derive(Debug)]
pub struct ModelOrderPortComparator {
    target_node_model_order: Option<TargetNodeModelOrder>,
    port_model_order: bool,
    previous_layer: Vec<NodeId>,
    graph: GraphId,
    strategy: OrderingStrategy,
    bigger_than: HashMap<PortKey, HashSet<PortKey>>,
    smaller_than: HashMap<PortKey, HashSet<PortKey>>,
}

impl ModelOrderPortComparator {
    /// `new ModelOrderPortComparator(graph, previousLayer, strategy, targetNodeModelOrder,
    /// portModelOrder)`, with the previous layer's nodes (a `Layer` or an `LNode[]`).
    pub fn new(
        graph: GraphId,
        previous_layer: Vec<NodeId>,
        strategy: OrderingStrategy,
        target_node_model_order: Option<TargetNodeModelOrder>,
        port_model_order: bool,
    ) -> Self {
        ModelOrderPortComparator {
            target_node_model_order,
            port_model_order,
            previous_layer,
            graph,
            strategy,
            bigger_than: HashMap::new(),
            smaller_than: HashMap::new(),
        }
    }

    /// `compare(originalP1, originalP2)`.
    pub fn compare(&mut self, g: &LGraphArena, original_p1: PortId, original_p2: PortId) -> i32 {
        let p1 = original_p1;
        let p2 = original_p2;
        let k1 = g.port_key(p1);
        let k2 = g.port_key(p2);

        if !self.bigger_than.contains_key(&k1) {
            self.bigger_than.insert(k1, HashSet::new());
        } else if self
            .bigger_than
            .get(&k1)
            .expect("present")
            .contains(&g.port_key(p2))
        {
            return 1;
        }
        if !self.bigger_than.contains_key(&g.port_key(p2)) {
            self.bigger_than.insert(k2, HashSet::new());
        } else if self
            .bigger_than
            .get(&k2)
            .expect("present")
            .contains(&g.port_key(p1))
        {
            return -1;
        }
        if !self.smaller_than.contains_key(&g.port_key(p1)) {
            self.smaller_than.insert(k1, HashSet::new());
        } else if self
            .smaller_than
            .get(&k1)
            .expect("present")
            .contains(&g.port_key(p2))
        {
            return -1;
        }
        if !self.smaller_than.contains_key(&g.port_key(p2)) {
            self.smaller_than.insert(k2, HashSet::new());
        } else if self
            .bigger_than
            .get(&k2)
            .expect("present")
            .contains(&g.port_key(p1))
        {
            return 1;
        }

        // Sort nodes by their ports sides NORTH < EAST < SOUTH < WEST.
        if g[p1].side != g[p2].side {
            let result =
                double::compare_int(g[p1].side.ordinal() as i32, g[p2].side.ordinal() as i32);
            if result > 0 {
                self.update_bigger_and_smaller_associations(g, p1, p2, 1);
            } else {
                self.update_bigger_and_smaller_associations(g, p2, p1, 1);
            }
            return result;
        }

        // Sort incoming edges by sorting their ports by the order of the nodes they connect to.
        let mut reverse_order = 1;
        if !g[p1].incoming_edges.is_empty() && !g[p2].incoming_edges.is_empty() {
            if g[p1].side == PortSide::West && g[p2].side == PortSide::West
                || g[p1].side == PortSide::North && g[p2].side == PortSide::North
                || g[p1].side == PortSide::South && g[p2].side == PortSide::South
            {
                // Some ports are ordered in the opposite direction.
                reverse_order = -reverse_order;
            }
            let p1_source_port = g[g[p1].incoming_edges[0]].source.expect("a source");
            let p2_source_port = g[g[p2].incoming_edges[0]].source.expect("a source");
            let p1_node = g[p1_source_port].owner.expect("a node");
            let p2_node = g[p2_source_port].owner.expect("a node");
            // If both ports are connected to the same node, sort them by the order of the ports
            // of that node.
            if p1_node == p2_node {
                for &port in &g[p1_node].ports {
                    if p1_source_port == port {
                        self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                        return -reverse_order;
                    } else if p2_source_port == port {
                        self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                        return reverse_order;
                    }
                }
            }

            // Check whether the dummy nodes of a feedback edge are in the same layer as the node.
            if g[p1_node].node_type == NodeType::LongEdge
                && g[p2_node].node_type == NodeType::LongEdge
                && layer_id(g, p1_node) == layer_id(g, p2_node)
                && layer_id(g, p1_node) == layer_id(g, g[p1].owner.expect("a node"))
            {
                let previous_layer: LayerId = g[p1_node].layer.expect("a node in a layer");
                let in_previous_layer =
                    check_reference_layer(&g[previous_layer].nodes, p1_node, p2_node);
                if in_previous_layer != 0 {
                    if g[p1].side == PortSide::East && g[p2].side == PortSide::East {
                        reverse_order = -reverse_order;
                    }
                    if in_previous_layer > 0 {
                        self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                        return reverse_order;
                    } else {
                        self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                        return -reverse_order;
                    }
                }
            }

            // Else sort them by the order of the nodes in the previous layer.
            let in_previous_layer = check_reference_layer(&self.previous_layer, p1_node, p2_node);
            if in_previous_layer != 0 {
                if in_previous_layer > 0 {
                    self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                    return reverse_order;
                } else {
                    self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                    return -reverse_order;
                }
            }

            // If the nodes are not in the previous layer, sort them by model order.
            if self.port_model_order {
                let result = self.check_port_model_order(g, p1, p2);
                if result != 0 {
                    if result > 0 {
                        self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                        return reverse_order;
                    } else {
                        self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                        return -reverse_order;
                    }
                }
            }
        }

        // Sort outgoing edges by sorting their ports based on the model order of their edges.
        if !g[p1].outgoing_edges.is_empty() && !g[p2].outgoing_edges.is_empty() {
            if g[p1].side == PortSide::West && g[p2].side == PortSide::West
                || g[p1].side == PortSide::South && g[p2].side == PortSide::South
            {
                // Some ports are ordered in the opposite direction.
                reverse_order = -reverse_order;
            }
            let p1_target_node = g[p1]
                .props
                .get_opt(InternalProperties::LONG_EDGE_TARGET_NODE);
            let p2_target_node = g[p2]
                .props
                .get_opt(InternalProperties::LONG_EDGE_TARGET_NODE);

            if self.strategy == OrderingStrategy::PreferNodes {
                if let (Some(t1), Some(t2)) = (p1_target_node, p2_target_node) {
                    if g[t1].props.has(InternalProperties::MODEL_ORDER)
                        && g[t2].props.has(InternalProperties::MODEL_ORDER)
                    {
                        let offset = g[self.graph]
                            .props
                            .get_opt(InternalProperties::MAX_MODEL_ORDER_NODES)
                            .expect("the maximal model order of nodes");
                        let p1_mo = calculate_model_order_or_group_model_order(
                            &g[t1].props,
                            &g[t2].props,
                            g,
                            self.graph,
                            offset,
                        );
                        let p2_mo = calculate_model_order_or_group_model_order(
                            &g[t2].props,
                            &g[t1].props,
                            g,
                            self.graph,
                            offset,
                        );
                        // If the target nodes have a model order, use it.
                        if p1_mo > p2_mo {
                            self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                            return reverse_order;
                        } else {
                            self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                            return -reverse_order;
                        }
                    }
                }
            }

            if self.port_model_order {
                let result = self.check_port_model_order(g, p1, p2);
                if result != 0 {
                    if result > 0 {
                        self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                        return reverse_order;
                    } else {
                        self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                        return -reverse_order;
                    }
                }
            }

            let mut p1_order = 0;
            let mut p2_order = 0;
            let e1 = g[p1].outgoing_edges[0];
            let e2 = g[p2].outgoing_edges[0];
            if g[e1].props.has(InternalProperties::MODEL_ORDER) {
                p1_order = calculate_model_order_or_group_model_order(
                    &g[e1].props,
                    &g[e2].props,
                    g,
                    self.graph,
                    (g[p1].outgoing_edges.len() + g[p1].incoming_edges.len()) as i32,
                );
            }
            if g[e2].props.has(InternalProperties::MODEL_ORDER) {
                p2_order = calculate_model_order_or_group_model_order(
                    &g[e2].props,
                    &g[e1].props,
                    g,
                    self.graph,
                    (g[p2].outgoing_edges.len() + g[p2].incoming_edges.len()) as i32,
                );
            }

            // Same target node
            if p1_target_node.is_some() && p1_target_node == p2_target_node {
                if p1_order > p2_order {
                    self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                    return reverse_order;
                } else {
                    self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                    return -reverse_order;
                }
            }

            // If the target nodes have a model order, use it.
            if let Some(order) = &self.target_node_model_order {
                if let Some(t1) = p1_target_node {
                    if let Some(&o) = order.get(&g.node_key(t1)) {
                        p1_order = o;
                    }
                }
                if let Some(t2) = p2_target_node {
                    if let Some(&o) = order.get(&g.node_key(t2)) {
                        p2_order = o;
                    }
                }
            }
            if p1_order > p2_order {
                self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                return reverse_order;
            } else {
                self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                return -reverse_order;
            }
        }

        // Sort outgoing ports before incoming ports.
        if !g[p1].incoming_edges.is_empty() && !g[p2].outgoing_edges.is_empty() {
            self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
            1
        } else if !g[p1].outgoing_edges.is_empty() && !g[p2].incoming_edges.is_empty() {
            self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
            -1
        } else if g[p1].props.has(InternalProperties::MODEL_ORDER)
            && g[p2].props.has(InternalProperties::MODEL_ORDER)
        {
            let number_of_ports = g[g[p1].owner.expect("a node")].ports.len() as i32;
            let p1_mo = calculate_model_order_or_group_model_order(
                &g[p1].props,
                &g[p2].props,
                g,
                self.graph,
                number_of_ports,
            );
            let p2_mo = calculate_model_order_or_group_model_order(
                &g[p2].props,
                &g[p1].props,
                g,
                self.graph,
                number_of_ports,
            );
            if g[p1].side == PortSide::West && g[p2].side == PortSide::West
                || g[p1].side == PortSide::South && g[p2].side == PortSide::South
            {
                // Some ports are ordered in the opposite direction.
                reverse_order = -reverse_order;
            }
            if p1_mo > p2_mo {
                self.update_bigger_and_smaller_associations(g, p1, p2, reverse_order);
                reverse_order
            } else {
                self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
                -reverse_order
            }
        } else {
            self.update_bigger_and_smaller_associations(g, p2, p1, reverse_order);
            -reverse_order
        }
    }

    /// `checkPortModelOrder(p1, p2)`.
    pub fn check_port_model_order(&self, g: &LGraphArena, p1: PortId, p2: PortId) -> i32 {
        let number_of_ports = g[g[p1].owner.expect("a node")].ports.len() as i32;
        if g[p1].props.has(InternalProperties::MODEL_ORDER)
            && g[p2].props.has(InternalProperties::MODEL_ORDER)
        {
            let p1_order = calculate_model_order_or_group_model_order(
                &g[p1].props,
                &g[p2].props,
                g,
                self.graph,
                number_of_ports,
            );
            let p2_order = calculate_model_order_or_group_model_order(
                &g[p2].props,
                &g[p1].props,
                g,
                self.graph,
                number_of_ports,
            );
            return double::compare_int(p1_order, p2_order);
        }
        0
    }

    fn update_bigger_and_smaller_associations(
        &mut self,
        g: &LGraphArena,
        bigger_ori: PortId,
        smaller_ori: PortId,
        reverse_order: i32,
    ) {
        let (bigger, smaller) = if reverse_order < 0 {
            (smaller_ori, bigger_ori)
        } else {
            (bigger_ori, smaller_ori)
        };
        update_associations(
            &mut self.bigger_than,
            &mut self.smaller_than,
            g.port_key(bigger),
            g.port_key(smaller),
        );
    }

    /// `clearTransitiveOrdering()`.
    pub fn clear_transitive_ordering(&mut self) {
        self.bigger_than = HashMap::new();
        self.smaller_than = HashMap::new();
    }
}

/// `updateBiggerAndSmallerAssociations(bigger, smaller)` on the two maps, shared by both
/// comparators.
pub(crate) fn update_associations<T: Copy + PartialEq>(
    bigger_than: &mut HashMap<IdentityKey<T>, HashSet<IdentityKey<T>>>,
    smaller_than: &mut HashMap<IdentityKey<T>, HashSet<IdentityKey<T>>>,
    bigger: IdentityKey<T>,
    smaller: IdentityKey<T>,
) {
    bigger_than
        .get_mut(&bigger)
        .expect("a set of smaller elements")
        .insert(smaller);
    smaller_than
        .get_mut(&smaller)
        .expect("a set of bigger elements")
        .insert(bigger);

    // `biggerThan.get(smaller)`, which the first loop iterates and never changes (it changes
    // `biggerThan.get(bigger)` and sets of `smallerThan`).
    let smaller_bigger_than: Vec<IdentityKey<T>> = bigger_than
        .get(&smaller)
        .expect("a set of smaller elements")
        .iter()
        .copied()
        .collect();

    for very_small in smaller_bigger_than {
        bigger_than
            .get_mut(&bigger)
            .expect("a set of smaller elements")
            .insert(very_small);
        let bigger_smaller_than: Vec<IdentityKey<T>> = smaller_than
            .get(&bigger)
            .expect("a set of bigger elements")
            .iter()
            .copied()
            .collect();
        let set = smaller_than
            .get_mut(&very_small)
            .expect("a set of bigger elements");
        set.insert(bigger);
        for k in bigger_smaller_than {
            set.insert(k);
        }
    }

    let bigger_smaller_than: Vec<IdentityKey<T>> = smaller_than
        .get(&bigger)
        .expect("a set of bigger elements")
        .iter()
        .copied()
        .collect();
    for very_big in bigger_smaller_than {
        smaller_than
            .get_mut(&smaller)
            .expect("a set of bigger elements")
            .insert(very_big);
        let smaller_bigger_than: Vec<IdentityKey<T>> = bigger_than
            .get(&smaller)
            .expect("a set of smaller elements")
            .iter()
            .copied()
            .collect();
        let set = bigger_than
            .get_mut(&very_big)
            .expect("a set of smaller elements");
        set.insert(smaller);
        for k in smaller_bigger_than {
            set.insert(k);
        }
    }
}

fn layer_id(g: &LGraphArena, node: NodeId) -> i32 {
    g[g[node].layer.expect("a node in a layer")].id
}

/// `checkReferenceLayer(layer, p1Node, p2Node, p1, p2)`.
fn check_reference_layer(layer: &[NodeId], p1_node: NodeId, p2_node: NodeId) -> i32 {
    for &node in layer {
        if node == p1_node {
            return -1;
        } else if node == p2_node {
            return 1;
        }
    }
    0 // Should never happen, the previous layer needs these nodes in it.
}
