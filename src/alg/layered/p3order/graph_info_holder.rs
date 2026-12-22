// Copyright (c) 2016 Kiel University and others.
// Copyright (c) 2016, 2020 Kiel University and others.
// Copyright (c) 2010, 2015 Kiel University and others.
// Copyright (c) 2016 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/
// GraphInfoHolder.java, with p3order/counting/IInitializable.java, ICrossingMinimizationHeuristic
// .java and ISweepPortDistributor.java. Changes: the heuristics and port distributors are enums
// of the implementations the port has (the barycenter heuristic with the node-relative or
// layer-total distributor, the greedy switch heuristic with the greedy distributor); the
// initializables are called in the order of ELK's list (this holder, the crossings counter, the
// layer sweep type decider, the port distributor, the constraint resolver, the heuristic) at each
// level of `IInitializable.init`'s traversal; the node order is owned here and passed to the
// heuristics and counters, which Java give a reference to; only graphs without a parent node are
// handled (FlowCraft's graphs are flat), so there are no child graphs; the model order barycenter
// heuristic and the median heuristic, which no FlowCraft option selects, are unsupported errors.

use super::abstract_barycenter_port_distributor::{
    AbstractBarycenterPortDistributor, BarycenterPortDistributorKind,
};
use super::barycenter_heuristic::BarycenterHeuristic;
use super::counting::all_crossings_counter::AllCrossingsCounter;
use super::forster_constraint_resolver::ForsterConstraintResolver;
use super::greedy_port_distributor::GreedyPortDistributor;
use super::layer_sweep_crossing_minimizer::CrossMinType;
use super::layer_sweep_type_decider::LayerSweepTypeDecider;
use super::sweep_copy::SweepCopy;
use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId};
use crate::alg::layered::intermediate::greedyswitch::greedy_switch_heuristic::GreedySwitchHeuristic;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::error::ElkError;
use crate::java::lang::object::IdentityHash;

/// `ISweepPortDistributor`: the port distributors the port has.
#[derive(Debug)]
pub enum SweepPortDistributor {
    Barycenter(AbstractBarycenterPortDistributor),
    Greedy(GreedyPortDistributor),
}

impl SweepPortDistributor {
    /// `ISweepPortDistributor.create(cmt, r, currentOrder)`.
    pub fn create(
        cmt: CrossMinType,
        r: &crate::graph::properties::RandomRef,
        current_order: &[Vec<NodeId>],
    ) -> Self {
        if cmt == CrossMinType::TwoSidedGreedySwitch {
            SweepPortDistributor::Greedy(GreedyPortDistributor::new())
        } else if r.borrow_mut().next_boolean() {
            // Since both methods lead to different results, but neither is clearly better, we
            // choose randomly.
            SweepPortDistributor::Barycenter(AbstractBarycenterPortDistributor::new(
                BarycenterPortDistributorKind::NodeRelative,
                current_order.len(),
            ))
        } else {
            SweepPortDistributor::Barycenter(AbstractBarycenterPortDistributor::new(
                BarycenterPortDistributorKind::LayerTotal,
                current_order.len(),
            ))
        }
    }

    /// `distributePortsWhileSweeping(order, freeLayerIndex, isForwardSweep)`.
    pub fn distribute_ports_while_sweeping(
        &mut self,
        g: &mut LGraphArena,
        order: &[Vec<NodeId>],
        free_layer_index: usize,
        is_forward_sweep: bool,
    ) -> bool {
        match self {
            SweepPortDistributor::Barycenter(d) => {
                d.distribute_ports_while_sweeping(g, order, free_layer_index, is_forward_sweep)
            }
            SweepPortDistributor::Greedy(d) => {
                d.distribute_ports_while_sweeping(g, order, free_layer_index, is_forward_sweep)
            }
        }
    }
}

/// `ICrossingMinimizationHeuristic`: the heuristics the port has.
#[derive(Debug)]
pub enum CrossingMinimizationHeuristic {
    Barycenter(BarycenterHeuristic),
    GreedySwitch(GreedySwitchHeuristic),
}

impl CrossingMinimizationHeuristic {
    /// `alwaysImproves()`.
    pub fn always_improves(&self) -> bool {
        match self {
            CrossingMinimizationHeuristic::Barycenter(_) => false,
            CrossingMinimizationHeuristic::GreedySwitch(h) => h.always_improves(),
        }
    }

    /// `isDeterministic()`.
    pub fn is_deterministic(&self) -> bool {
        match self {
            CrossingMinimizationHeuristic::Barycenter(_) => false,
            CrossingMinimizationHeuristic::GreedySwitch(_) => true,
        }
    }
}

/// `GraphInfoHolder`: what crossing minimization keeps about one graph.
#[derive(Debug)]
pub struct GraphInfoHolder {
    l_graph: GraphId,
    /// `currentNodeOrder`.
    pub current_node_order: Vec<Vec<NodeId>>,
    currently_best_node_and_port_order: Option<SweepCopy>,
    best_node_and_port_order: Option<SweepCopy>,
    use_bottom_up: bool,
    has_external_ports: bool,
    has_parent: bool,
    pub cross_minimizer: CrossingMinimizationHeuristic,
    pub port_distributor: SweepPortDistributor,
    pub crossings_counter: AllCrossingsCounter,
    n_ports: usize,
    /// `$H`, for the minimizer's set of graphs whose order changed.
    pub(crate) hash: IdentityHash,
}

impl GraphInfoHolder {
    /// `new GraphInfoHolder(graph, crossMinType, graphs)`.
    pub fn new(
        g: &mut LGraphArena,
        graph: GraphId,
        cross_min_type: CrossMinType,
    ) -> Result<Self, ElkError> {
        let current_node_order: Vec<Vec<NodeId>> = g[graph]
            .layers
            .iter()
            .map(|&l| g[l].nodes.clone())
            .collect();

        // Hierarchy information.
        let parent = g[graph].parent_node;
        let has_parent = parent.is_some();
        if has_parent {
            return Err(ElkError::unsupported(
                "crossing minimization of a nested graph",
            ));
        }
        let graph_properties = g[graph].props.get(InternalProperties::GRAPH_PROPERTIES);
        let has_external_ports = graph_properties.contains(GraphProperties::ExternalPorts);

        // Init all objects needing initialization by graph traversal.
        let crossings_counter = AllCrossingsCounter::new(&current_node_order);
        let random = g[graph]
            .props
            .get_opt(InternalProperties::RANDOM)
            .expect("a random generator");
        let port_distributor =
            SweepPortDistributor::create(cross_min_type, &random, &current_node_order);
        let layer_sweep_type_decider = LayerSweepTypeDecider::new(graph, has_parent);

        let cross_minimizer = if cross_min_type == CrossMinType::Barycenter
            && !g[graph]
                .props
                .get(LayeredOptions::CROSSING_MINIMIZATION_FORCE_NODE_MODEL_ORDER)
        {
            let constraint_resolver = ForsterConstraintResolver::new(g, &current_node_order);
            CrossingMinimizationHeuristic::Barycenter(BarycenterHeuristic::new(
                constraint_resolver,
                random,
            ))
        } else if cross_min_type == CrossMinType::Barycenter {
            return Err(ElkError::unsupported(
                "ModelOrderBarycenterHeuristic (crossingMinimization.forceNodeModelOrder)",
            ));
        } else if cross_min_type == CrossMinType::Median {
            return Err(ElkError::unsupported("MedianHeuristic"));
        } else {
            CrossingMinimizationHeuristic::GreedySwitch(GreedySwitchHeuristic::new(
                cross_min_type,
                has_parent,
            ))
        };

        let mut holder = GraphInfoHolder {
            l_graph: graph,
            current_node_order,
            currently_best_node_and_port_order: None,
            best_node_and_port_order: None,
            use_bottom_up: false,
            has_external_ports,
            has_parent,
            cross_minimizer,
            port_distributor,
            crossings_counter,
            n_ports: 0,
            hash: IdentityHash::default(),
        };

        // Apply Initializer.
        holder.init(g);

        // calculate whether we need to use bottom up or sweep into this graph.
        holder.use_bottom_up = layer_sweep_type_decider.use_bottom_up(g);
        if let CrossingMinimizationHeuristic::GreedySwitch(h) = &mut holder.cross_minimizer {
            h.set_dont_sweep_into(holder.use_bottom_up);
        }
        Ok(holder)
    }

    /// `IInitializable.init(initializables, order)` with ELK's list: this holder, the crossings
    /// counter, the layer sweep type decider, the port distributor, the constraint resolver (for
    /// the barycenter heuristic), the heuristic.
    fn init(&mut self, g: &mut LGraphArena) {
        let order = self.current_node_order.clone();
        for l in 0..order.len() {
            // initAtLayerLevel
            LayerSweepTypeDecider::init_at_layer_level(g, l, &order);
            if let SweepPortDistributor::Barycenter(d) = &mut self.port_distributor {
                d.init_at_layer_level(l, order[l].len());
            }
            match &mut self.cross_minimizer {
                CrossingMinimizationHeuristic::Barycenter(h) => {
                    h.constraint_resolver.init_at_layer_level(l, order[l].len());
                    BarycenterHeuristic::init_at_layer_level(g, l, &order);
                }
                CrossingMinimizationHeuristic::GreedySwitch(_) => {
                    // GreedySwitchHeuristic.initAtLayerLevel
                    LayerSweepTypeDecider::init_at_layer_level(g, l, &order);
                }
            }

            for (n, &node) in order[l].iter().enumerate() {
                // initAtNodeLevel (this holder's adds nested graphs: none)
                self.crossings_counter.init_at_node_level(g, l, node);
                LayerSweepTypeDecider::init_at_node_level(g, n, node);
                match &mut self.port_distributor {
                    SweepPortDistributor::Barycenter(d) => d.init_at_node_level(g, l, n, node),
                    SweepPortDistributor::Greedy(d) => d.init_at_node_level(g, node),
                }
                if let CrossingMinimizationHeuristic::Barycenter(h) = &mut self.cross_minimizer {
                    h.constraint_resolver.init_at_node_level(g, node);
                }

                let ports = g[node].ports.clone();
                for &port in &ports {
                    // initAtPortLevel
                    self.n_ports += 1;
                    self.crossings_counter.init_at_port_level(g, l, port);
                    if let SweepPortDistributor::Barycenter(d) = &mut self.port_distributor {
                        d.init_at_port_level(g, port);
                    }
                    if let CrossingMinimizationHeuristic::GreedySwitch(h) =
                        &mut self.cross_minimizer
                    {
                        h.init_at_port_level();
                    }

                    // initAtEdgeLevel
                    for edge in g.port_connected_edges(port) {
                        self.crossings_counter.init_at_edge_level(g, l, port, edge);
                    }
                }
            }
        }

        // initAfterTraversal (this holder's makes its port positions array, which only child
        // graphs read)
        self.crossings_counter.init_after_traversal();
        match &mut self.port_distributor {
            SweepPortDistributor::Barycenter(d) => d.init_after_traversal(),
            SweepPortDistributor::Greedy(d) => d.init_after_traversal(),
        }
        if let CrossingMinimizationHeuristic::GreedySwitch(h) = &mut self.cross_minimizer {
            h.init_after_traversal();
        }
    }

    /// `dontSweepInto()`.
    pub fn dont_sweep_into(&self) -> bool {
        self.use_bottom_up
    }

    /// `lGraph()`.
    pub fn l_graph(&self) -> GraphId {
        self.l_graph
    }

    /// `currentlyBestNodeAndPortOrder()`.
    pub fn currently_best_node_and_port_order(&self) -> Option<&SweepCopy> {
        self.currently_best_node_and_port_order.as_ref()
    }

    /// `setCurrentlyBestNodeAndPortOrder(..)`.
    pub fn set_currently_best_node_and_port_order(&mut self, order: SweepCopy) {
        self.currently_best_node_and_port_order = Some(order);
    }

    /// `setBestNodeNPortOrder(..)`.
    pub fn set_best_node_n_port_order(&mut self, order: SweepCopy) {
        self.best_node_and_port_order = Some(order);
    }

    /// `hasParent()`.
    pub fn has_parent(&self) -> bool {
        self.has_parent
    }

    /// `hasExternalPorts()`.
    pub fn has_external_ports(&self) -> bool {
        self.has_external_ports
    }

    /// `getBestSweep()`.
    pub fn best_sweep(&self) -> Option<&SweepCopy> {
        if self.cross_minimizer.is_deterministic() {
            self.currently_best_node_and_port_order.as_ref()
        } else {
            self.best_node_and_port_order.as_ref()
        }
    }

    /// `crossMinDeterministic()`.
    pub fn cross_min_deterministic(&self) -> bool {
        self.cross_minimizer.is_deterministic()
    }

    /// `crossMinAlwaysImproves()`.
    pub fn cross_min_always_improves(&self) -> bool {
        self.cross_minimizer.always_improves()
    }

    /// The number of ports this holder counted (`nPorts`).
    pub fn n_ports(&self) -> usize {
        self.n_ports
    }
}
