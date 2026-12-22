// Copyright (c) 2015, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/Layered.melk and
// the LayeredOptions.java and LayeredMetaDataProvider.java generated from it. Changes: only the
// options the ported code reads or writes. A constant LayeredOptions takes over from
// CoreOptions is re-exported; one it redefines with another default (PADDING, EDGE_ROUTING,
// RANDOM_SEED, ASPECT_RATIO, PRIORITY, PORT_BORDER_OFFSET, SEPARATE_CONNECTED_COMPONENTS,
// DIRECTION) is a constant of its own on the same slot, as in Java. Float defaults keep their
// single-precision value (rule 3 of the crate README).

#![allow(non_camel_case_types)]

use crate::alg::layered::components::component_ordering_strategy::ComponentOrderingStrategy;
use crate::alg::layered::options::center_edge_label_placement_strategy::CenterEdgeLabelPlacementStrategy;
use crate::alg::layered::options::crossing_minimization_strategy::CrossingMinimizationStrategy;
use crate::alg::layered::options::cycle_breaking_strategy::CycleBreakingStrategy;
use crate::alg::layered::options::direction_congruency::DirectionCongruency;
use crate::alg::layered::options::edge_label_side_selection::EdgeLabelSideSelection;
use crate::alg::layered::options::edge_straightening_strategy::EdgeStraighteningStrategy;
use crate::alg::layered::options::fixed_alignment::FixedAlignment;
use crate::alg::layered::options::graph_compaction_strategy::GraphCompactionStrategy;
use crate::alg::layered::options::greedy_switch_type::GreedySwitchType;
use crate::alg::layered::options::group_order_strategy::GroupOrderStrategy;
use crate::alg::layered::options::layer_constraint::LayerConstraint;
use crate::alg::layered::options::layer_unzipping_strategy::LayerUnzippingStrategy;
use crate::alg::layered::options::layering_strategy::LayeringStrategy;
use crate::alg::layered::options::long_edge_ordering_strategy::LongEdgeOrderingStrategy;
use crate::alg::layered::options::node_flexibility::NodeFlexibility;
use crate::alg::layered::options::node_placement_strategy::NodePlacementStrategy;
use crate::alg::layered::options::node_promotion_strategy::NodePromotionStrategy;
use crate::alg::layered::options::ordering_strategy::OrderingStrategy;
use crate::alg::layered::options::port_sorting_strategy::PortSortingStrategy;
use crate::alg::layered::options::self_loop_distribution_strategy::SelfLoopDistributionStrategy;
use crate::alg::layered::options::self_loop_ordering_strategy::SelfLoopOrderingStrategy;
use crate::alg::layered::options::wrapping_strategy::WrappingStrategy;
use crate::core::math::spacing::Spacing;
use crate::core::options::direction::Direction;
use crate::core::options::edge_routing::EdgeRouting;
use crate::properties;

pub use crate::core::options::core_options::{
    ALIGNMENT, COMMENT_BOX, CONTENT_ALIGNMENT, EDGE_LABELS_INLINE, EDGE_LABELS_PLACEMENT,
    EDGE_THICKNESS, HIERARCHY_HANDLING, HYPERNODE, INSIDE_SELF_LOOPS_ACTIVATE,
    INSIDE_SELF_LOOPS_YO, INTERACTIVE_LAYOUT, JUNCTION_POINTS, NODE_LABELS_PADDING,
    NODE_LABELS_PLACEMENT, NODE_SIZE_CONSTRAINTS, NODE_SIZE_FIXED_GRAPH_SIZE, NODE_SIZE_MINIMUM,
    NODE_SIZE_OPTIONS, NO_LAYOUT, PARTITIONING_ACTIVATE, PARTITIONING_PARTITION, PORT_ANCHOR,
    PORT_CONSTRAINTS, PORT_INDEX, PORT_LABELS_PLACEMENT, PORT_LABELS_TREAT_AS_GROUP, PORT_SIDE,
    POSITION, SPACING_COMMENT_COMMENT, SPACING_COMMENT_NODE, SPACING_COMPONENT_COMPONENT,
    SPACING_EDGE_EDGE, SPACING_EDGE_LABEL, SPACING_EDGE_NODE, SPACING_INDIVIDUAL,
    SPACING_LABEL_LABEL, SPACING_LABEL_NODE, SPACING_LABEL_PORT_HORIZONTAL,
    SPACING_LABEL_PORT_VERTICAL, SPACING_NODE_NODE, SPACING_NODE_SELF_LOOP, SPACING_PORT_PORT,
    TOPDOWN_LAYOUT,
};

properties! {
    PRIORITY: i32 => priority = 0; "org.eclipse.elk.priority"
    PADDING: Spacing => padding = Spacing::uniform(12.0); "org.eclipse.elk.padding"
    EDGE_ROUTING: EdgeRouting => edge_routing = EdgeRouting::Orthogonal; "org.eclipse.elk.edgeRouting"
    PORT_BORDER_OFFSET: f64 => port_border_offset = 0.0; "org.eclipse.elk.port.borderOffset"
    RANDOM_SEED: i32 => random_seed = 1; "org.eclipse.elk.randomSeed"
    ASPECT_RATIO: f64 => aspect_ratio = 1.600_000_023_841_858 /* 1.6f */; "org.eclipse.elk.aspectRatio"
    SEPARATE_CONNECTED_COMPONENTS: bool => separate_connected_components = true; "org.eclipse.elk.separateConnectedComponents"
    DIRECTION: Direction => direction = Direction::Undefined; "org.eclipse.elk.direction"

    SPACING_BASE_VALUE: f64 => spacing_base_value; "org.eclipse.elk.layered.spacing.baseValue"
    SPACING_EDGE_EDGE_BETWEEN_LAYERS: f64 => spacing_edge_edge_between_layers = 10.0; "org.eclipse.elk.layered.spacing.edgeEdgeBetweenLayers"
    SPACING_EDGE_NODE_BETWEEN_LAYERS: f64 => spacing_edge_node_between_layers = 10.0; "org.eclipse.elk.layered.spacing.edgeNodeBetweenLayers"
    SPACING_NODE_NODE_BETWEEN_LAYERS: f64 => spacing_node_node_between_layers = 20.0; "org.eclipse.elk.layered.spacing.nodeNodeBetweenLayers"
    WRAPPING_STRATEGY: WrappingStrategy => wrapping_strategy = WrappingStrategy::Off; "org.eclipse.elk.layered.wrapping.strategy"
    LAYER_UNZIPPING_STRATEGY: LayerUnzippingStrategy => layer_unzipping_strategy = LayerUnzippingStrategy::None; "org.eclipse.elk.layered.layerUnzipping.strategy"
    NODE_PLACEMENT_NETWORK_SIMPLEX_NODE_FLEXIBILITY: NodeFlexibility => node_placement_network_simplex_node_flexibility; "org.eclipse.elk.layered.nodePlacement.networkSimplex.nodeFlexibility"
    NODE_PLACEMENT_NETWORK_SIMPLEX_NODE_FLEXIBILITY_DEFAULT: NodeFlexibility => node_placement_network_simplex_node_flexibility_default = NodeFlexibility::None; "org.eclipse.elk.layered.nodePlacement.networkSimplex.nodeFlexibility.default"
    LAYERING_STRATEGY: LayeringStrategy => layering_strategy = LayeringStrategy::NetworkSimplex; "org.eclipse.elk.layered.layering.strategy"
    LAYERING_NODE_PROMOTION_STRATEGY: NodePromotionStrategy => layering_node_promotion_strategy = NodePromotionStrategy::None; "org.eclipse.elk.layered.layering.nodePromotion.strategy"
    LAYERING_LAYER_CONSTRAINT: LayerConstraint => layering_layer_constraint = LayerConstraint::None; "org.eclipse.elk.layered.layering.layerConstraint"
    LAYERING_LAYER_ID: i32 => layering_layer_id = -1; "org.eclipse.elk.layered.layering.layerId"
    PRIORITY_DIRECTION: i32 => priority_direction = 0; "org.eclipse.elk.layered.priority.direction"
    PRIORITY_SHORTNESS: i32 => priority_shortness = 0; "org.eclipse.elk.layered.priority.shortness"
    PRIORITY_STRAIGHTNESS: i32 => priority_straightness = 0; "org.eclipse.elk.layered.priority.straightness"
    THOROUGHNESS: i32 => thoroughness = 7; "org.eclipse.elk.layered.thoroughness"
    UNNECESSARY_BENDPOINTS: bool => unnecessary_bendpoints = false; "org.eclipse.elk.layered.unnecessaryBendpoints"
    PORT_SORTING_STRATEGY: PortSortingStrategy => port_sorting_strategy = PortSortingStrategy::InputOrder; "org.eclipse.elk.layered.portSortingStrategy"
    CYCLE_BREAKING_STRATEGY: CycleBreakingStrategy => cycle_breaking_strategy = CycleBreakingStrategy::Greedy; "org.eclipse.elk.layered.cycleBreaking.strategy"
    CROSSING_MINIMIZATION_STRATEGY: CrossingMinimizationStrategy => crossing_minimization_strategy = CrossingMinimizationStrategy::LayerSweep; "org.eclipse.elk.layered.crossingMinimization.strategy"
    CROSSING_MINIMIZATION_FORCE_NODE_MODEL_ORDER: bool => crossing_minimization_force_node_model_order = false; "org.eclipse.elk.layered.crossingMinimization.forceNodeModelOrder"
    CROSSING_MINIMIZATION_GREEDY_SWITCH_ACTIVATION_THRESHOLD: i32 => crossing_minimization_greedy_switch_activation_threshold = 40; "org.eclipse.elk.layered.crossingMinimization.greedySwitch.activationThreshold"
    CROSSING_MINIMIZATION_GREEDY_SWITCH_TYPE: GreedySwitchType => crossing_minimization_greedy_switch_type = GreedySwitchType::TwoSided; "org.eclipse.elk.layered.crossingMinimization.greedySwitch.type"
    CROSSING_MINIMIZATION_GREEDY_SWITCH_HIERARCHICAL_TYPE: GreedySwitchType => crossing_minimization_greedy_switch_hierarchical_type = GreedySwitchType::Off; "org.eclipse.elk.layered.crossingMinimization.greedySwitchHierarchical.type"
    CROSSING_MINIMIZATION_SEMI_INTERACTIVE: bool => crossing_minimization_semi_interactive = false; "org.eclipse.elk.layered.crossingMinimization.semiInteractive"
    CROSSING_MINIMIZATION_POSITION_ID: i32 => crossing_minimization_position_id = -1; "org.eclipse.elk.layered.crossingMinimization.positionId"
    MERGE_EDGES: bool => merge_edges = false; "org.eclipse.elk.layered.mergeEdges"
    NODE_PLACEMENT_STRATEGY: NodePlacementStrategy => node_placement_strategy = NodePlacementStrategy::BrandesKoepf; "org.eclipse.elk.layered.nodePlacement.strategy"
    NODE_PLACEMENT_BK_FIXED_ALIGNMENT: FixedAlignment => node_placement_bk_fixed_alignment = FixedAlignment::None; "org.eclipse.elk.layered.nodePlacement.bk.fixedAlignment"
    NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES: bool => node_placement_favor_straight_edges; "org.eclipse.elk.layered.nodePlacement.favorStraightEdges"
    FEEDBACK_EDGES: bool => feedback_edges = false; "org.eclipse.elk.layered.feedbackEdges"
    COMPACTION_POST_COMPACTION_STRATEGY: GraphCompactionStrategy => compaction_post_compaction_strategy = GraphCompactionStrategy::None; "org.eclipse.elk.layered.compaction.postCompaction.strategy"
    COMPACTION_CONNECTED_COMPONENTS: bool => compaction_connected_components = false; "org.eclipse.elk.layered.compaction.connectedComponents"
    HIGH_DEGREE_NODES_TREATMENT: bool => high_degree_nodes_treatment = false; "org.eclipse.elk.layered.highDegreeNodes.treatment"
    EDGE_LABELS_SIDE_SELECTION: EdgeLabelSideSelection => edge_labels_side_selection = EdgeLabelSideSelection::SmartDown; "org.eclipse.elk.layered.edgeLabels.sideSelection"
    DIRECTION_CONGRUENCY: DirectionCongruency => direction_congruency = DirectionCongruency::ReadingDirection; "org.eclipse.elk.layered.directionCongruency"
    CONSIDER_MODEL_ORDER_STRATEGY: OrderingStrategy => consider_model_order_strategy = OrderingStrategy::None; "org.eclipse.elk.layered.considerModelOrder.strategy"
    CONSIDER_MODEL_ORDER_CROSSING_COUNTER_NODE_INFLUENCE: f64 => consider_model_order_crossing_counter_node_influence = 0.0; "org.eclipse.elk.layered.considerModelOrder.crossingCounterNodeInfluence"
    CONSIDER_MODEL_ORDER_CROSSING_COUNTER_PORT_INFLUENCE: f64 => consider_model_order_crossing_counter_port_influence = 0.0; "org.eclipse.elk.layered.considerModelOrder.crossingCounterPortInfluence"
    CONSIDER_MODEL_ORDER_NO_MODEL_ORDER: bool => consider_model_order_no_model_order = false; "org.eclipse.elk.layered.considerModelOrder.noModelOrder"
    CONSIDER_MODEL_ORDER_COMPONENTS: ComponentOrderingStrategy => consider_model_order_components = ComponentOrderingStrategy::None; "org.eclipse.elk.layered.considerModelOrder.components"
    CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CYCLE_BREAKING_ID: i32 => consider_model_order_group_model_order_cycle_breaking_id = 0; "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cycleBreakingId"
    CONSIDER_MODEL_ORDER_LONG_EDGE_STRATEGY: LongEdgeOrderingStrategy => consider_model_order_long_edge_strategy = LongEdgeOrderingStrategy::DummyNodeOver; "org.eclipse.elk.layered.considerModelOrder.longEdgeStrategy"
    CONSIDER_MODEL_ORDER_PORT_MODEL_ORDER: bool => consider_model_order_port_model_order = false; "org.eclipse.elk.layered.considerModelOrder.portModelOrder"
    CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CROSSING_MINIMIZATION_ID: i32 => consider_model_order_group_model_order_crossing_minimization_id = 0; "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.crossingMinimizationId"
    CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CM_GROUP_ORDER_STRATEGY: GroupOrderStrategy => consider_model_order_group_model_order_cm_group_order_strategy = GroupOrderStrategy::OnlyWithinGroup; "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cmGroupOrderStrategy"
    CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CM_ENFORCED_GROUP_ORDERS: Vec<i32> => consider_model_order_group_model_order_cm_enforced_group_orders = vec![1, 2, 6, 7, 10, 11]; "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cmEnforcedGroupOrders"
    CROSSING_MINIMIZATION_HIERARCHICAL_SWEEPINESS: f64 => crossing_minimization_hierarchical_sweepiness = 0.1; "org.eclipse.elk.layered.crossingMinimization.hierarchicalSweepiness"
    GENERATE_POSITION_AND_LAYER_IDS: bool => generate_position_and_layer_ids = false; "org.eclipse.elk.layered.generatePositionAndLayerIds"
    EDGE_ROUTING_SELF_LOOP_DISTRIBUTION: SelfLoopDistributionStrategy => edge_routing_self_loop_distribution = SelfLoopDistributionStrategy::North; "org.eclipse.elk.layered.edgeRouting.selfLoopDistribution"
    EDGE_ROUTING_SELF_LOOP_ORDERING: SelfLoopOrderingStrategy => edge_routing_self_loop_ordering = SelfLoopOrderingStrategy::Stacked; "org.eclipse.elk.layered.edgeRouting.selfLoopOrdering"
    EDGE_LABELS_CENTER_LABEL_PLACEMENT_STRATEGY: CenterEdgeLabelPlacementStrategy => edge_labels_center_label_placement_strategy = CenterEdgeLabelPlacementStrategy::MedianLayer; "org.eclipse.elk.layered.edgeLabels.centerLabelPlacementStrategy"

    // Read by the Brandes and Koepf node placer (slice S7a).
    NODE_PLACEMENT_BK_EDGE_STRAIGHTENING: EdgeStraighteningStrategy => node_placement_bk_edge_straightening = EdgeStraighteningStrategy::ImproveStraightness; "org.eclipse.elk.layered.nodePlacement.bk.edgeStraightening"
}
