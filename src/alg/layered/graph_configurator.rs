// Copyright (c) 2015, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/
// GraphConfigurator.java. Changes: functions on the arena; a random seed of 0 (a generator
// seeded from the clock, which FlowCraft never asks for) is unsupported; the static processing
// configurations are built by functions.

use std::cell::RefCell;
use std::rc::Rc;

use crate::alg::layered::graph::{l_graph_util, GraphId, LGraphArena, NodeId};
use crate::alg::layered::intermediate::intermediate_processor_strategy::IntermediateProcessorStrategy as S;
use crate::alg::layered::layered_phases::{self, LayeredPhases as P};
use crate::alg::layered::options::crossing_minimization_strategy::CrossingMinimizationStrategy;
use crate::alg::layered::options::graph_compaction_strategy::GraphCompactionStrategy;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::greedy_switch_type::GreedySwitchType;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layer_unzipping_strategy::LayerUnzippingStrategy;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::node_promotion_strategy::NodePromotionStrategy;
use crate::alg::layered::options::ordering_strategy::OrderingStrategy;
use crate::alg::layered::options::spacings::Spacings;
use crate::alg::layered::options::wrapping_strategy::WrappingStrategy;
use crate::core::alg::algorithm_assembler::AlgorithmAssembler;
use crate::core::alg::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::core::labels::label_management_options as LabelManagementOptions;
use crate::core::options::direction::Direction;
use crate::core::options::edge_routing::EdgeRouting;
use crate::core::options::hierarchy_handling::HierarchyHandling;
use crate::error::ElkError;
use crate::java::util::Random;

/// `BASELINE_PROCESSING_CONFIGURATION`.
fn baseline_processing_configuration() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P4NodePlacement, S::InnermostNodeMarginCalculator)
        .add_before(P::P4NodePlacement, S::LabelAndNodeSizeProcessor)
        .add_before(P::P5EdgeRouting, S::LayerSizeAndGraphHeightCalculator)
        .add_after(P::P5EdgeRouting, S::EndLabelSorter);
    c
}

/// `LABEL_MANAGEMENT_ADDITIONS`.
fn label_management_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P4NodePlacement, S::CenterLabelManagementProcessor)
        .add_before(P::P4NodePlacement, S::EndNodePortLabelManagementProcessor);
    c
}

/// `HIERARCHICAL_ADDITIONS`.
fn hierarchical_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_after(P::P5EdgeRouting, S::HierarchicalNodeResizer);
    c
}

/// `MIN_EDGE_SPACING`.
const MIN_EDGE_SPACING: f64 = 2.0;

/// `GraphConfigurator`: prepares a graph for ELK Layered and assembles its processors.
#[derive(Debug, Default)]
pub struct GraphConfigurator {
    algorithm_assembler: AlgorithmAssembler,
}

impl GraphConfigurator {
    pub fn new() -> Self {
        GraphConfigurator {
            algorithm_assembler: AlgorithmAssembler::create(),
        }
    }

    /// `configureGraphProperties(lgraph)`.
    fn configure_graph_properties(
        &mut self,
        g: &mut LGraphArena,
        lgraph: GraphId,
    ) -> Result<(), ElkError> {
        let props = &mut g[lgraph].props;
        let edge_spacing = props.get(LayeredOptions::SPACING_EDGE_EDGE);
        if edge_spacing < MIN_EDGE_SPACING {
            props.set(LayeredOptions::SPACING_EDGE_EDGE, MIN_EDGE_SPACING);
        }

        let direction = g[lgraph].props.get(LayeredOptions::DIRECTION);
        if direction == Direction::Undefined {
            let d = l_graph_util::get_direction(g, lgraph);
            g[lgraph].props.set(LayeredOptions::DIRECTION, d);
        }

        let random_seed = g[lgraph].props.get(LayeredOptions::RANDOM_SEED);
        if random_seed == 0 {
            return Err(ElkError::unsupported(
                "elk.randomSeed 0 (a generator seeded from the clock)",
            ));
        }
        g[lgraph].props.set(
            InternalProperties::RANDOM,
            Rc::new(RefCell::new(Random::new(i64::from(random_seed)))),
        );

        if g[lgraph]
            .props
            .get_opt(LayeredOptions::NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES)
            .is_none()
        {
            let orthogonal =
                g[lgraph].props.get(LayeredOptions::EDGE_ROUTING) == EdgeRouting::Orthogonal;
            g[lgraph].props.set(
                LayeredOptions::NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES,
                orthogonal,
            );
        }

        copy_port_constraints_of_graph(g, lgraph);

        let spacings = Spacings::new(lgraph);
        g[lgraph]
            .props
            .set(InternalProperties::SPACINGS, Rc::new(spacings));
        Ok(())
    }

    /// `prepareGraphForLayout(lgraph)`: configures the graph and sets its processors
    /// (`InternalProperties.PROCESSORS`).
    pub fn prepare_graph_for_layout(
        &mut self,
        g: &mut LGraphArena,
        lgraph: GraphId,
    ) -> Result<(), ElkError> {
        self.configure_graph_properties(g, lgraph)?;

        let props = &g[lgraph].props;
        self.algorithm_assembler.reset();
        self.algorithm_assembler.set_phase(
            P::P1CycleBreaking,
            layered_phases::cycle_breaker(props.get(LayeredOptions::CYCLE_BREAKING_STRATEGY))?,
        );
        self.algorithm_assembler.set_phase(
            P::P2Layering,
            layered_phases::layerer(props.get(LayeredOptions::LAYERING_STRATEGY))?,
        );
        self.algorithm_assembler.set_phase(
            P::P3NodeOrdering,
            layered_phases::crossing_minimizer(
                props.get(LayeredOptions::CROSSING_MINIMIZATION_STRATEGY),
            )?,
        );
        self.algorithm_assembler.set_phase(
            P::P4NodePlacement,
            layered_phases::node_placer(props.get(LayeredOptions::NODE_PLACEMENT_STRATEGY))?,
        );
        self.algorithm_assembler.set_phase(
            P::P5EdgeRouting,
            layered_phases::edge_router(props.get(LayeredOptions::EDGE_ROUTING))?,
        );

        let configuration = phase_independent_layout_processor_configuration(g, lgraph);
        self.algorithm_assembler
            .add_processor_configuration(&configuration);

        let processors = self.algorithm_assembler.build(g, lgraph)?;
        g[lgraph]
            .props
            .set(InternalProperties::PROCESSORS, Rc::new(processors));
        Ok(())
    }
}

/// `copyPortContraints(lgraph)`: for every node, layerless or in a layer.
fn copy_port_constraints_of_graph(g: &mut LGraphArena, lgraph: GraphId) {
    for node in g[lgraph].layerless_nodes.clone() {
        copy_port_constraints(g, node);
    }
    for node in g.layered_nodes(lgraph) {
        copy_port_constraints(g, node);
    }
}

/// `copyPortConstraints(node)`.
fn copy_port_constraints(g: &mut LGraphArena, node: NodeId) {
    let original = g[node].props.get(LayeredOptions::PORT_CONSTRAINTS);
    g[node]
        .props
        .set(InternalProperties::ORIGINAL_PORT_CONSTRAINTS, original);
    if let Some(nested) = g[node].nested_graph {
        copy_port_constraints_of_graph(g, nested);
    }
}

/// `getPhaseIndependentLayoutProcessorConfiguration(lgraph)`.
fn phase_independent_layout_processor_configuration(
    g: &LGraphArena,
    lgraph: GraphId,
) -> LayoutProcessorConfiguration {
    let props = &g[lgraph].props;
    let graph_properties = props.get(InternalProperties::GRAPH_PROPERTIES);

    let mut configuration =
        LayoutProcessorConfiguration::create_from(&baseline_processing_configuration());

    if props.get(LayeredOptions::HIERARCHY_HANDLING) == HierarchyHandling::IncludeChildren {
        configuration.add_all(&hierarchical_additions());
    }

    if props.get(LayeredOptions::FEEDBACK_EDGES) {
        configuration.add_before(P::P1CycleBreaking, S::PortSideProcessor);
    } else {
        configuration.add_before(P::P3NodeOrdering, S::PortSideProcessor);
    }

    if props
        .get_opt(LabelManagementOptions::LABEL_MANAGER)
        .is_some()
    {
        configuration.add_all(&label_management_additions());
    }

    if props.get(LayeredOptions::INTERACTIVE_LAYOUT)
        || props.get(LayeredOptions::GENERATE_POSITION_AND_LAYER_IDS)
    {
        configuration.add_after(P::P5EdgeRouting, S::ConstraintsPostprocessor);
    }

    match props.get(LayeredOptions::DIRECTION) {
        Direction::Left | Direction::Down | Direction::Up => {
            configuration
                .add_before(P::P1CycleBreaking, S::DirectionPreprocessor)
                .add_after(P::P5EdgeRouting, S::DirectionPostprocessor);
        }
        _ => {}
    }

    if graph_properties.contains(GraphProperties::Comments) {
        configuration
            .add_before(P::P1CycleBreaking, S::CommentPreprocessor)
            .add_before(P::P4NodePlacement, S::CommentNodeMarginCalculator)
            .add_after(P::P5EdgeRouting, S::CommentPostprocessor);
    }

    if props.get(LayeredOptions::LAYERING_NODE_PROMOTION_STRATEGY) != NodePromotionStrategy::None {
        configuration.add_before(P::P3NodeOrdering, S::NodePromotion);
    }

    if graph_properties.contains(GraphProperties::Partitions) {
        configuration.add_before(P::P1CycleBreaking, S::PartitionPreprocessor);
        configuration.add_before(P::P2Layering, S::PartitionMidprocessor);
        configuration.add_before(P::P3NodeOrdering, S::PartitionPostprocessor);
    }

    if props.get(LayeredOptions::COMPACTION_POST_COMPACTION_STRATEGY)
        != GraphCompactionStrategy::None
        && props.get(LayeredOptions::EDGE_ROUTING) != EdgeRouting::Polyline
    {
        configuration.add_after(P::P5EdgeRouting, S::HorizontalCompactor);
    }

    if props.get(LayeredOptions::HIGH_DEGREE_NODES_TREATMENT) {
        configuration.add_before(P::P3NodeOrdering, S::HighDegreeNodeLayerProcessor);
    }

    if props.get(LayeredOptions::CROSSING_MINIMIZATION_SEMI_INTERACTIVE) {
        configuration.add_before(P::P3NodeOrdering, S::SemiInteractiveCrossminProcessor);
    }

    if activate_greedy_switch_for(g, lgraph) {
        let greedy_switch_type = if is_hierarchical_layout(g, lgraph) {
            props.get(LayeredOptions::CROSSING_MINIMIZATION_GREEDY_SWITCH_HIERARCHICAL_TYPE)
        } else {
            props.get(LayeredOptions::CROSSING_MINIMIZATION_GREEDY_SWITCH_TYPE)
        };
        let internal_greedy_type = if greedy_switch_type == GreedySwitchType::OneSided {
            S::OneSidedGreedySwitch
        } else {
            S::TwoSidedGreedySwitch
        };
        configuration.add_before(P::P4NodePlacement, internal_greedy_type);
    }

    if props.get(LayeredOptions::LAYER_UNZIPPING_STRATEGY) == LayerUnzippingStrategy::Alternating {
        configuration.add_before(P::P4NodePlacement, S::AlternatingLayerUnzipper);
    }

    match props.get(LayeredOptions::WRAPPING_STRATEGY) {
        WrappingStrategy::SingleEdge => {
            configuration.add_before(P::P4NodePlacement, S::SingleEdgeGraphWrapper);
        }
        WrappingStrategy::MultiEdge => {
            configuration
                .add_before(P::P3NodeOrdering, S::BreakingPointInserter)
                .add_before(P::P4NodePlacement, S::BreakingPointProcessor)
                .add_after(P::P5EdgeRouting, S::BreakingPointRemover);
        }
        WrappingStrategy::Off => {}
    }

    if props.get(LayeredOptions::CONSIDER_MODEL_ORDER_STRATEGY) != OrderingStrategy::None {
        configuration.add_before(P::P3NodeOrdering, S::SortByInputOrderOfModel);
    }

    configuration
}

/// `activateGreedySwitchFor(lgraph)`: whether the greedy switch runs, given the options and the
/// number of nodes (layerless when this is called, before the graph is split).
pub fn activate_greedy_switch_for(g: &LGraphArena, lgraph: GraphId) -> bool {
    let props = &g[lgraph].props;
    if is_hierarchical_layout(g, lgraph) {
        return g[lgraph].parent_node.is_none()
            && props.get(LayeredOptions::CROSSING_MINIMIZATION_GREEDY_SWITCH_HIERARCHICAL_TYPE)
                != GreedySwitchType::Off;
    }

    let greedy_switch_type = props.get(LayeredOptions::CROSSING_MINIMIZATION_GREEDY_SWITCH_TYPE);
    let interactive_cross_min = props.get(LayeredOptions::CROSSING_MINIMIZATION_SEMI_INTERACTIVE)
        || props.get(LayeredOptions::CROSSING_MINIMIZATION_STRATEGY)
            == CrossingMinimizationStrategy::Interactive;
    let activation_threshold =
        props.get(LayeredOptions::CROSSING_MINIMIZATION_GREEDY_SWITCH_ACTIVATION_THRESHOLD);
    let graph_size = g[lgraph].layerless_nodes.len() as i32;

    !interactive_cross_min
        && greedy_switch_type != GreedySwitchType::Off
        && (activation_threshold == 0 || activation_threshold > graph_size)
}

/// `isHierarchicalLayout(lgraph)`.
fn is_hierarchical_layout(g: &LGraphArena, lgraph: GraphId) -> bool {
    g[lgraph].props.get(LayeredOptions::HIERARCHY_HANDLING) == HierarchyHandling::IncludeChildren
}
