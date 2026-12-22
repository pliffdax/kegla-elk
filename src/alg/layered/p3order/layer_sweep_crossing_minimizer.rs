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
// LayerSweepCrossingMinimizer.java. Changes: crossing counts are `f64` and the comparisons are
// written as in Java, so that a NaN count (from reads past a binary indexed tree, see
// counting/binary_indexed_tree.rs) answers every comparison with false, as in elkjs
// (docs/evidence/flow/elk-oob, section 5, S2 and S3); only graphs without nested graphs are
// handled (FlowCraft's graphs are flat), so the hierarchical sweep into child graphs and the port
// orders of parent nodes are not ported; the crossing counter that weighs model order
// (`crossingCounterNodeInfluence`/`PortInfluence`, which FlowCraft never sets) is an unsupported
// error; the set of graphs whose order changed (one graph here) is a GWT hash set as in Java;
// errors of the counters (elkjs's TypeError in the greedy switch) are returned.

use super::graph_info_holder::{
    CrossingMinimizationHeuristic, GraphInfoHolder, SweepPortDistributor,
};
use super::sweep_copy::SweepCopy;
use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::alg::layered::intermediate::intermediate_processor_strategy::IntermediateProcessorStrategy;
use crate::alg::layered::layered_phases::LayeredPhases;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::ordering_strategy::OrderingStrategy;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::alg::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::core::options::hierarchy_handling::HierarchyHandling;
use crate::error::ElkError;
use crate::graph::properties::RandomRef;
use crate::java::lang::object::IdentityKey;
use crate::java::util::HashSet;
use crate::java_enum;

java_enum! {
    /// `LayerSweepCrossingMinimizer.CrossMinType`.
    pub enum CrossMinType {
        Barycenter = "BARYCENTER",
        OneSidedGreedySwitch = "ONE_SIDED_GREEDY_SWITCH",
        TwoSidedGreedySwitch = "TWO_SIDED_GREEDY_SWITCH",
        Median = "MEDIAN",
    }
}

/// The minimizing method `chooseMinimizingMethod` picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MinimizingMethod {
    CompareDifferentRandomizedLayouts,
    MinimizeCrossingsNoCounter,
    MinimizeCrossingsWithCounter,
}

/// `LayerSweepCrossingMinimizer`.
#[derive(Debug)]
pub struct LayerSweepCrossingMinimizer {
    graph_info_holders: Vec<GraphInfoHolder>,
    graphs_whose_node_order_changed: HashSet<IdentityKey<usize>>,
    random: Option<RandomRef>,
    random_seed: i64,
    cross_min_type: CrossMinType,
}

impl LayerSweepCrossingMinimizer {
    /// `new LayerSweepCrossingMinimizer(cT)`.
    pub fn new(c_t: CrossMinType) -> Self {
        LayerSweepCrossingMinimizer {
            graph_info_holders: Vec::new(),
            graphs_whose_node_order_changed: HashSet::new(),
            random: None,
            random_seed: 0,
            cross_min_type: c_t,
        }
    }

    fn random(&self) -> &RandomRef {
        self.random.as_ref().expect("initialized")
    }

    fn choose_minimizing_method(&self, graphs_to_sweep_on: &[usize]) -> MinimizingMethod {
        let parent = &self.graph_info_holders[graphs_to_sweep_on[0]];
        if !parent.cross_min_deterministic() {
            MinimizingMethod::CompareDifferentRandomizedLayouts
        } else if parent.cross_min_always_improves() {
            MinimizingMethod::MinimizeCrossingsNoCounter
        } else {
            MinimizingMethod::MinimizeCrossingsWithCounter
        }
    }

    fn minimize_crossings(
        &mut self,
        g: &mut LGraphArena,
        graphs_to_sweep_on: &[usize],
        minimizing_method: MinimizingMethod,
    ) -> Result<(), ElkError> {
        for &g_data in graphs_to_sweep_on {
            if !self.graph_info_holders[g_data]
                .current_node_order
                .is_empty()
            {
                match minimizing_method {
                    MinimizingMethod::CompareDifferentRandomizedLayouts => {
                        self.compare_different_randomized_layouts(g, g_data)?
                    }
                    MinimizingMethod::MinimizeCrossingsNoCounter => {
                        self.minimize_crossings_no_counter(g, g_data)?
                    }
                    MinimizingMethod::MinimizeCrossingsWithCounter => {
                        self.minimize_crossings_with_counter(g, g_data)?;
                    }
                }
                // gData.hasParent() is false: FlowCraft's graphs are flat
            }
        }
        Ok(())
    }

    /// For use with any two-layer crossing minimizer which always improves crossings (e.g.
    /// two-sided greedy switch).
    fn minimize_crossings_no_counter(
        &mut self,
        g: &mut LGraphArena,
        g_data: usize,
    ) -> Result<(), ElkError> {
        let mut is_forward_sweep = self.random().borrow_mut().next_boolean();
        let mut improved = true;
        while improved {
            improved = self.set_first_layer_order(g, g_data, is_forward_sweep)?;
            improved |= self.sweep_reducing_crossings(g, g_data, is_forward_sweep, false)?;
            is_forward_sweep = !is_forward_sweep;
        }
        self.set_currently_best_node_orders(g);
        Ok(())
    }

    #[allow(clippy::eq_op, clippy::nonminimal_bool)] // ELK tests the node influence twice
    fn compare_different_randomized_layouts(
        &mut self,
        g: &mut LGraphArena,
        g_data: usize,
    ) -> Result<(), ElkError> {
        // Reset the seed, otherwise copies of hierarchical graphs in different parent nodes are
        // layouted differently.
        let seed = self.random_seed;
        self.random().borrow_mut().set_seed(seed);

        // In order to only copy graphs whose node order has changed, save them in a set.
        self.graphs_whose_node_order_changed.clear();

        let l_graph = self.graph_info_holders[g_data].l_graph();
        let node_influence = g[l_graph]
            .props
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_CROSSING_COUNTER_NODE_INFLUENCE);
        if node_influence != 0.0 || node_influence != 0.0 {
            return Err(ElkError::unsupported(
                "crossing counter weighing model order (considerModelOrder.crossingCounterNodeInfluence)",
            ));
        } else {
            let mut best_crossings = 2147483647.0;
            if g[l_graph]
                .props
                .get(LayeredOptions::CONSIDER_MODEL_ORDER_STRATEGY)
                != OrderingStrategy::None
            {
                // The first run should begin with a forward sweep.
                // If the order causes no additional crossings this preserves the current order.
                g[l_graph]
                    .props
                    .set(InternalProperties::FIRST_TRY_WITH_INITIAL_ORDER, true);
            }
            let thouroughness = g[l_graph].props.get(LayeredOptions::THOROUGHNESS);
            for _ in 0..thouroughness {
                let crossings = self.minimize_crossings_with_counter(g, g_data)?;
                if crossings < best_crossings {
                    best_crossings = crossings;
                    self.save_all_node_orders_of_changed_graphs();
                    if best_crossings == 0.0 {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    fn minimize_crossings_with_counter(
        &mut self,
        g: &mut LGraphArena,
        g_data: usize,
    ) -> Result<f64, ElkError> {
        let mut is_forward_sweep = self.random().borrow_mut().next_boolean();
        let l_graph = self.graph_info_holders[g_data].l_graph();

        // If the first, initial ordering is already optimal, do not change anything.
        // If the initial order should be tried, model order should be active.
        // So if the initial ordering has no crossings, just do not change anything in the graph.
        // Normally a first sweep should change the order of not connected ports, which is bad.
        let initial_crossings = self.count_current_number_of_crossings(g, g_data)?;
        if initial_crossings == 0.0
            && g[l_graph]
                .props
                .get(InternalProperties::FIRST_TRY_WITH_INITIAL_ORDER)
        {
            // E.g. model order is already correct.
            return Ok(0.0);
        }

        if (!g[l_graph]
            .props
            .get(InternalProperties::FIRST_TRY_WITH_INITIAL_ORDER)
            && !g[l_graph]
                .props
                .get(InternalProperties::SECOND_TRY_WITH_INITIAL_ORDER))
            || g[l_graph]
                .props
                .get(LayeredOptions::CONSIDER_MODEL_ORDER_STRATEGY)
                == OrderingStrategy::None
        {
            self.set_first_layer_order(g, g_data, is_forward_sweep)?;
        } else {
            is_forward_sweep = g[l_graph]
                .props
                .get(InternalProperties::FIRST_TRY_WITH_INITIAL_ORDER);
        }
        self.sweep_reducing_crossings(g, g_data, is_forward_sweep, true)?;
        if g[l_graph]
            .props
            .get(InternalProperties::SECOND_TRY_WITH_INITIAL_ORDER)
        {
            g[l_graph]
                .props
                .set(InternalProperties::SECOND_TRY_WITH_INITIAL_ORDER, false);
        }
        if g[l_graph]
            .props
            .get(InternalProperties::FIRST_TRY_WITH_INITIAL_ORDER)
        {
            g[l_graph]
                .props
                .set(InternalProperties::FIRST_TRY_WITH_INITIAL_ORDER, false);
            g[l_graph]
                .props
                .set(InternalProperties::SECOND_TRY_WITH_INITIAL_ORDER, true);
        }
        let mut crossings_in_graph = self.count_current_number_of_crossings(g, g_data)?;
        let mut old_number_of_crossings;
        loop {
            self.set_currently_best_node_orders(g);

            if crossings_in_graph == 0.0 {
                return Ok(0.0);
            }

            is_forward_sweep = !is_forward_sweep;
            old_number_of_crossings = crossings_in_graph;
            self.sweep_reducing_crossings(g, g_data, is_forward_sweep, false)?;
            crossings_in_graph = self.count_current_number_of_crossings(g, g_data)?;
            if !(old_number_of_crossings > crossings_in_graph) {
                break;
            }
        }

        Ok(old_number_of_crossings)
    }

    /// We only need to count crossings below the current graph and also only if they are marked
    /// as to be processed hierarchically (there are no child graphs here).
    fn count_current_number_of_crossings(
        &mut self,
        g: &LGraphArena,
        current_graph: usize,
    ) -> Result<f64, ElkError> {
        let mut total_crossings = 0.0;
        let g_d = &mut self.graph_info_holders[current_graph];
        total_crossings += g_d
            .crossings_counter
            .count_all_crossings(g, &g_d.current_node_order)?;
        Ok(total_crossings)
    }

    fn set_first_layer_order(
        &mut self,
        g: &mut LGraphArena,
        g_data: usize,
        is_forward_sweep: bool,
    ) -> Result<bool, ElkError> {
        let holder = &mut self.graph_info_holders[g_data];
        match (&mut holder.cross_minimizer, &holder.port_distributor) {
            (CrossingMinimizationHeuristic::Barycenter(h), SweepPortDistributor::Barycenter(d)) => {
                h.set_first_layer_order(g, d, &mut holder.current_node_order, is_forward_sweep)
            }
            (CrossingMinimizationHeuristic::GreedySwitch(h), _) => {
                h.set_first_layer_order(g, &mut holder.current_node_order, is_forward_sweep)
            }
            _ => unreachable!("the barycenter heuristic has a barycenter port distributor"),
        }
    }

    fn sweep_reducing_crossings(
        &mut self,
        g: &mut LGraphArena,
        graph: usize,
        forward: bool,
        first_sweep: bool,
    ) -> Result<bool, ElkError> {
        let holder = &mut self.graph_info_holders[graph];
        let l_graph = holder.l_graph();
        let length = holder.current_node_order.len() as i32;

        let mut improved = holder.port_distributor.distribute_ports_while_sweeping(
            g,
            &holder.current_node_order,
            first_index(forward, length) as usize,
            forward,
        );
        // sweepInHierarchicalNodes(firstLayer, ..): no node has a nested graph
        let mut i = first_free(forward, length);
        while is_not_end(length, i, forward) {
            let is_first = first_sweep
                && !g[l_graph]
                    .props
                    .get(InternalProperties::FIRST_TRY_WITH_INITIAL_ORDER)
                && !g[l_graph]
                    .props
                    .get(InternalProperties::SECOND_TRY_WITH_INITIAL_ORDER);
            improved |= match (&mut holder.cross_minimizer, &mut holder.port_distributor) {
                (
                    CrossingMinimizationHeuristic::Barycenter(h),
                    SweepPortDistributor::Barycenter(d),
                ) => h.minimize_crossings(
                    g,
                    d,
                    &mut holder.current_node_order,
                    i as usize,
                    forward,
                    is_first,
                )?,
                (CrossingMinimizationHeuristic::GreedySwitch(h), _) => h.minimize_crossings(
                    g,
                    &mut holder.current_node_order,
                    i as usize,
                    forward,
                    is_first,
                )?,
                _ => unreachable!("the barycenter heuristic has a barycenter port distributor"),
            };
            improved |= holder.port_distributor.distribute_ports_while_sweeping(
                g,
                &holder.current_node_order,
                i as usize,
                forward,
            );
            // sweepInHierarchicalNodes(nodes[i], ..): no node has a nested graph
            i += next(forward);
        }

        let key = IdentityKey::new(holder.hash.get(&g.hashes), graph);
        self.graphs_whose_node_order_changed.insert(key);
        Ok(improved)
    }

    fn save_all_node_orders_of_changed_graphs(&mut self) {
        let graphs: Vec<usize> = self
            .graphs_whose_node_order_changed
            .iter()
            .map(|k| k.object)
            .collect();
        for graph in graphs {
            let holder = &mut self.graph_info_holders[graph];
            let copy = SweepCopy::copy_of(
                holder
                    .currently_best_node_and_port_order()
                    .expect("a currently best order"),
            );
            holder.set_best_node_n_port_order(copy);
        }
    }

    fn set_currently_best_node_orders(&mut self, g: &LGraphArena) {
        let graphs: Vec<usize> = self
            .graphs_whose_node_order_changed
            .iter()
            .map(|k| k.object)
            .collect();
        for graph in graphs {
            let holder = &mut self.graph_info_holders[graph];
            let copy = SweepCopy::new(g, &holder.current_node_order);
            holder.set_currently_best_node_and_port_order(copy);
        }
    }

    /// Traverses inclusion breadth-first and initializes each Graph (one graph here).
    fn initialize(
        &mut self,
        g: &mut LGraphArena,
        root_graph: GraphId,
    ) -> Result<Vec<usize>, ElkError> {
        self.graph_info_holders = Vec::new();
        let random = g[root_graph]
            .props
            .get_opt(InternalProperties::RANDOM)
            .expect("a random generator");
        self.random_seed = random.borrow_mut().next_long();
        self.random = Some(random);
        let mut graphs_to_sweep_on: Vec<usize> = Vec::new();
        g[root_graph].id = 0;
        let g_data = GraphInfoHolder::new(g, root_graph, self.cross_min_type)?;
        // graphs.addAll(gData.childGraphs()): none
        let dont_sweep_into = g_data.dont_sweep_into();
        self.graph_info_holders.push(g_data);
        if dont_sweep_into {
            graphs_to_sweep_on.insert(0, 0);
        }

        self.graphs_whose_node_order_changed = HashSet::new();

        Ok(graphs_to_sweep_on)
    }

    fn transfer_node_and_port_orders_to_graph(
        &mut self,
        g: &mut LGraphArena,
    ) -> Result<(), ElkError> {
        for g_d in &self.graph_info_holders {
            if let Some(best_sweep) = g_d.best_sweep() {
                best_sweep.transfer_node_and_port_orders_to_graph(g, g_d.l_graph(), true)?;
            }
        }
        Ok(())
    }
}

impl ILayoutProcessor for LayerSweepCrossingMinimizer {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // Short-circuit cases in which no crossings can be minimized.
        let layers = &g[layered_graph].layers;
        let empty_graph = layers.is_empty() || layers.iter().all(|&l| g[l].nodes.is_empty());
        let single_node = layers.len() == 1 && g[layers[0]].nodes.len() == 1;
        let hierarchical_layout = g[layered_graph]
            .props
            .get(LayeredOptions::HIERARCHY_HANDLING)
            == HierarchyHandling::IncludeChildren;

        if empty_graph || (single_node && !hierarchical_layout) {
            return Ok(());
        }

        let graphs_to_sweep_on = self.initialize(g, layered_graph)?;

        let minimizing_method = self.choose_minimizing_method(&graphs_to_sweep_on);

        self.minimize_crossings(g, &graphs_to_sweep_on, minimizing_method)?;

        self.transfer_node_and_port_orders_to_graph(g)
    }
}

fn first_index(is_forward_sweep: bool, length: i32) -> i32 {
    if is_forward_sweep {
        0
    } else {
        length - 1
    }
}

fn first_free(is_forward_sweep: bool, length: i32) -> i32 {
    if is_forward_sweep {
        1
    } else {
        length - 2
    }
}

fn next(is_forward_sweep: bool) -> i32 {
    if is_forward_sweep {
        1
    } else {
        -1
    }
}

fn is_not_end(length: i32, free_layer_index: i32, is_forward_sweep: bool) -> bool {
    if is_forward_sweep {
        free_layer_index < length
    } else {
        free_layer_index >= 0
    }
}

/// `getLayoutProcessorConfiguration(graph)`: `INTERMEDIATE_PROCESSING_CONFIGURATION` plus the
/// port list sorter.
pub fn layout_processor_configuration() -> LayoutProcessorConfiguration {
    let mut intermediate = LayoutProcessorConfiguration::create();
    intermediate
        .add_before(
            LayeredPhases::P3NodeOrdering,
            IntermediateProcessorStrategy::LongEdgeSplitter,
        )
        .add_before(
            LayeredPhases::P4NodePlacement,
            IntermediateProcessorStrategy::InLayerConstraintProcessor,
        )
        .after(LayeredPhases::P5EdgeRouting)
        .add(IntermediateProcessorStrategy::LongEdgeJoiner);
    let mut configuration = LayoutProcessorConfiguration::create_from(&intermediate);
    configuration.add_before(
        LayeredPhases::P3NodeOrdering,
        IntermediateProcessorStrategy::PortListSorter,
    );
    configuration
}
