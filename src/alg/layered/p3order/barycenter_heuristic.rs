// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/
// BarycenterHeuristic.java. Changes: the heuristic owns the constraint resolver, which owns the
// barycenter states (`BarycenterState` is in forster_constraint_resolver.rs); the port
// distributor, whose port ranks Java shares by reference, is passed to the methods that read
// them; `float` is `f64` and `RANDOM_AMOUNT` keeps the single-precision value of `0.07f`, as GWT
// folds it; the sort with model order (`ModelOrderBarycenterHeuristic.insertionSort`, for
// `crossingMinimization.forceNodeModelOrder`, which FlowCraft never sets) is an unsupported
// error.

use super::abstract_barycenter_port_distributor::AbstractBarycenterPortDistributor;
use super::forster_constraint_resolver::ForsterConstraintResolver;
use crate::alg::layered::graph::{LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::port_type::PortType;
use crate::error::ElkError;
use crate::graph::properties::RandomRef;
use crate::java::lang::{double, math};
use crate::java::util::sort;

/// `RANDOM_AMOUNT = 0.07f`.
const RANDOM_AMOUNT: f64 = 0.070_000_000_298_023_22 /* 0.07f */;

/// `BarycenterHeuristic`: orders a layer by the barycenters of the nodes' neighbours.
#[derive(Debug)]
pub struct BarycenterHeuristic {
    random: RandomRef,
    pub(crate) constraint_resolver: ForsterConstraintResolver,
}

impl BarycenterHeuristic {
    /// `new BarycenterHeuristic(constraintResolver, random, portDistributor, graph)`.
    pub fn new(constraint_resolver: ForsterConstraintResolver, random: RandomRef) -> Self {
        BarycenterHeuristic {
            random,
            constraint_resolver,
        }
    }

    /// `minimizeCrossings(layer, preOrdered, randomize, forward)`.
    fn minimize_crossings_of(
        &mut self,
        g: &LGraphArena,
        port_ranks: &[f64],
        layer: &mut Vec<NodeId>,
        pre_ordered: bool,
        randomize: bool,
        forward: bool,
    ) -> Result<(), ElkError> {
        if randomize {
            // Randomize barycenters (we don't need to update the edge count in this case;
            // there are no incident edges to fixed nodes)
            self.randomize_barycenters(g, layer);
        } else {
            // Calculate barycenters and assign barycenters to barycenterless node groups
            self.calculate_barycenters(g, port_ranks, layer, forward);
            self.fill_in_unknown_barycenters(g, layer, pre_ordered);
        }

        if layer.len() > 1 {
            // Sort the vertices according to their barycenters
            let graph = g.node_graph(layer[0]).expect("a node in a graph");
            if g[graph]
                .props
                .get(LayeredOptions::CROSSING_MINIMIZATION_FORCE_NODE_MODEL_ORDER)
            {
                return Err(ElkError::unsupported(
                    "ModelOrderBarycenterHeuristic (crossingMinimization.forceNodeModelOrder)",
                ));
            }
            let resolver = &self.constraint_resolver;
            sort(layer, |&n1, &n2| {
                let s1 = resolver.state_of(g, n1).barycenter;
                let s2 = resolver.state_of(g, n2).barycenter;
                match (s1, s2) {
                    (Some(b1), Some(b2)) => double::compare(b1, b2),
                    (Some(_), None) => -1,
                    (None, Some(_)) => 1,
                    (None, None) => 0,
                }
            });

            // Resolve ordering constraints
            self.constraint_resolver.process_constraints(g, layer);
        }
        Ok(())
    }

    /// `randomizeBarycenters(nodes)`.
    fn randomize_barycenters(&mut self, g: &LGraphArena, nodes: &[NodeId]) {
        for &node in nodes {
            let value = self.random.borrow_mut().next_double();
            let state = self.constraint_resolver.state_of_mut(g, node);
            state.barycenter = Some(value);
            state.summed_weight = value;
            state.degree = 1;
        }
    }

    /// `fillInUnknownBarycenters(nodes, preOrdered)`.
    fn fill_in_unknown_barycenters(
        &mut self,
        g: &LGraphArena,
        nodes: &[NodeId],
        pre_ordered: bool,
    ) {
        // Determine placements for nodes with undefined barycenter value
        if pre_ordered {
            let mut last_value = -1.0;
            for (k, &node) in nodes.iter().enumerate() {
                let mut value = self.constraint_resolver.state_of(g, node).barycenter;

                if value.is_none() {
                    // The node has no barycenter and thus no incident edges, so give it the
                    // mean of its neighbours
                    let mut next_value = last_value + 1.0;
                    for &next in &nodes[k + 1..] {
                        if let Some(x) = self.constraint_resolver.state_of(g, next).barycenter {
                            next_value = x;
                            break;
                        }
                    }
                    let v = (last_value + next_value) / 2.0;
                    let state = self.constraint_resolver.state_of_mut(g, node);
                    state.barycenter = Some(v);
                    state.summed_weight = v;
                    state.degree = 1;
                    value = Some(v);
                }

                last_value = value.expect("a barycenter");
            }
        } else {
            // No previous ordering - determine random placement for new nodes
            let mut max_bary: f64 = 0.0;
            for &node in nodes {
                if let Some(b) = self.constraint_resolver.state_of(g, node).barycenter {
                    max_bary = math::max(max_bary, b);
                }
            }

            max_bary += 2.0;
            for &node in nodes {
                if self
                    .constraint_resolver
                    .state_of(g, node)
                    .barycenter
                    .is_none()
                {
                    let value = self.random.borrow_mut().next_float() * max_bary - 1.0;
                    let state = self.constraint_resolver.state_of_mut(g, node);
                    state.barycenter = Some(value);
                    state.summed_weight = value;
                    state.degree = 1;
                }
            }
        }
    }

    /// `calculateBarycenters(nodes, forward)`.
    fn calculate_barycenters(
        &mut self,
        g: &LGraphArena,
        port_ranks: &[f64],
        nodes: &[NodeId],
        forward: bool,
    ) {
        // Set all visited flags to false
        for &node in nodes {
            self.constraint_resolver.state_of_mut(g, node).visited = false;
        }

        for &node in nodes {
            // Calculate the node groups's new barycenter (may be null)
            self.calculate_barycenter(g, port_ranks, node, forward);
        }
    }

    /// `calculateBarycenter(node, forward)`.
    fn calculate_barycenter(
        &mut self,
        g: &LGraphArena,
        port_ranks: &[f64],
        node: NodeId,
        forward: bool,
    ) {
        // Check if the node group's barycenter was already computed
        if self.constraint_resolver.state_of(g, node).visited {
            return;
        } else {
            self.constraint_resolver.state_of_mut(g, node).visited = true;
        }

        {
            let state = self.constraint_resolver.state_of_mut(g, node);
            state.degree = 0;
            state.summed_weight = 0.0;
            state.barycenter = None;
        }

        for &free_port in &g[node].ports {
            let port_iterable = if forward {
                g.port_predecessor_ports(free_port)
            } else {
                g.port_successor_ports(free_port)
            };

            for fixed_port in port_iterable {
                // If the node the fixed port belongs to is part of the free layer (thus, if
                // this is an in-layer edge), that node's barycenter calculation needs to be
                // done first
                let fixed_node = g[fixed_port].owner.expect("a node");
                if g[fixed_node].layer == g[node].layer {
                    // self-loops are ignored
                    if fixed_node != node {
                        // Find the fixed node's node group and calculate its barycenter
                        self.calculate_barycenter(g, port_ranks, fixed_node, forward);

                        // Update this node group's values
                        let (fixed_degree, fixed_weight) = {
                            let s = self.constraint_resolver.state_of(g, fixed_node);
                            (s.degree, s.summed_weight)
                        };
                        let state = self.constraint_resolver.state_of_mut(g, node);
                        state.degree += fixed_degree;
                        state.summed_weight += fixed_weight;
                    }
                } else {
                    let state = self.constraint_resolver.state_of_mut(g, node);
                    state.summed_weight += port_ranks[g[fixed_port].id as usize];
                    state.degree += 1;
                }
            }
        }

        // Iterate over the node's barycenter associates
        if let Some(barycenter_associates) = g[node]
            .props
            .get_opt(InternalProperties::BARYCENTER_ASSOCIATES)
        {
            for associate in barycenter_associates {
                // Make sure the associate is in the same layer as this node
                if g[node].layer == g[associate].layer {
                    // Find the associate's node group and calculate its barycenter
                    self.calculate_barycenter(g, port_ranks, associate, forward);

                    // Update this vertex's values
                    let (a_degree, a_weight) = {
                        let s = self.constraint_resolver.state_of(g, associate);
                        (s.degree, s.summed_weight)
                    };
                    let state = self.constraint_resolver.state_of_mut(g, node);
                    state.degree += a_degree;
                    state.summed_weight += a_weight;
                }
            }
        }

        // Finally create the barycenter value
        if self.constraint_resolver.state_of(g, node).degree > 0 {
            // add a small random perturbation in order to increase diversity of solutions
            let perturbation =
                self.random.borrow_mut().next_float() * RANDOM_AMOUNT - RANDOM_AMOUNT / 2.0;
            let state = self.constraint_resolver.state_of_mut(g, node);
            state.summed_weight += perturbation;
            state.barycenter = Some(state.summed_weight / state.degree as f64);
        }
    }

    /// `minimizeCrossings(order, freeLayerIndex, forwardSweep, isFirstSweep)`.
    pub fn minimize_crossings(
        &mut self,
        g: &LGraphArena,
        port_distributor: &mut AbstractBarycenterPortDistributor,
        order: &mut [Vec<NodeId>],
        free_layer_index: usize,
        forward_sweep: bool,
        is_first_sweep: bool,
    ) -> Result<bool, ElkError> {
        if !is_first_layer(order, free_layer_index, forward_sweep) {
            let fixed_layer = if forward_sweep {
                &order[free_layer_index - 1]
            } else {
                &order[free_layer_index + 1]
            };
            port_distributor.calculate_port_ranks(g, fixed_layer, port_type_for(forward_sweep));
        }

        let first_node_in_layer = order[free_layer_index][0];
        let pre_ordered = !is_first_sweep || is_external_port_dummy(g, first_node_in_layer);

        let mut nodes = order[free_layer_index].clone();
        self.minimize_crossings_of(
            g,
            port_distributor.port_ranks(),
            &mut nodes,
            pre_ordered,
            false,
            forward_sweep,
        )?;

        // apply the new ordering
        for (index, node_group) in nodes.into_iter().enumerate() {
            order[free_layer_index][index] = node_group;
        }

        Ok(false) // Does not always improve.
    }

    /// `setFirstLayerOrder(order, isForwardSweep)`.
    pub fn set_first_layer_order(
        &mut self,
        g: &LGraphArena,
        port_distributor: &AbstractBarycenterPortDistributor,
        order: &mut [Vec<NodeId>],
        is_forward_sweep: bool,
    ) -> Result<bool, ElkError> {
        let start_index = start_index(is_forward_sweep, order.len());
        let mut nodes = order[start_index].clone();
        self.minimize_crossings_of(
            g,
            port_distributor.port_ranks(),
            &mut nodes,
            false,
            true,
            is_forward_sweep,
        )?;

        for (index, node_group) in nodes.into_iter().enumerate() {
            order[start_index][index] = node_group;
        }

        Ok(false) // Does not always improve
    }

    /// `initAtLayerLevel(l, nodeOrder)`.
    pub fn init_at_layer_level(g: &mut LGraphArena, l: usize, node_order: &[Vec<NodeId>]) {
        let layer = g[node_order[l][0]].layer.expect("a node in a layer");
        g[layer].id = l as i32;
    }
}

fn is_external_port_dummy(g: &LGraphArena, first_node: NodeId) -> bool {
    g[first_node].node_type == NodeType::ExternalPort
}

fn port_type_for(direction: bool) -> PortType {
    if direction {
        PortType::Output
    } else {
        PortType::Input
    }
}

fn start_index(dir: bool, length: usize) -> usize {
    if dir {
        0
    } else {
        math::max_int(0, length as i32 - 1) as usize
    }
}

fn is_first_layer(node_order: &[Vec<NodeId>], current_index: usize, forward_sweep: bool) -> bool {
    current_index == start_index(forward_sweep, node_order.len())
}
