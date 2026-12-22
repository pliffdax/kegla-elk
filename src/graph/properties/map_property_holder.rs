// Copyright (c) 2009, 2017 Kiel University and others.
// Copyright (c) 2009, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.graph/src/org/eclipse/elk/graph/properties/
// MapPropertyHolder.java and Property.java. Changes: a struct with one typed slot per property
// instead of a HashMap<IProperty, Object>; a property is a zero-sized marker type (the Java
// constant) that names its slot and, where Java gives one, its default. A slot is shared by every
// constant with the same id (CoreOptions.PADDING and LayeredOptions.PADDING), and each constant
// keeps its own default, as in Java. `get` of a property whose default is a mutable object
// returns a copy without storing it (Java stores it); `get_mut` stores it, for the sites that
// change the default in place. copyProperties copies values: no mutable value is shared between
// two holders, except the random generator, which is shared as in Java (see `RandomRef`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::alg::layered::components::component_ordering_strategy::ComponentOrderingStrategy;
use crate::alg::layered::graph::{EdgeId, GraphId, LabelId, NodeId, Origin, PortId};
use crate::alg::layered::intermediate::intermediate_processor_strategy::ProcessorKind;
use crate::alg::layered::intermediate::layer_constraint_preprocessor::HiddenNodeConnections;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolderRef;
use crate::alg::layered::options::center_edge_label_placement_strategy::CenterEdgeLabelPlacementStrategy;
use crate::alg::layered::options::crossing_minimization_strategy::CrossingMinimizationStrategy;
use crate::alg::layered::options::cycle_breaking_strategy::CycleBreakingStrategy;
use crate::alg::layered::options::direction_congruency::DirectionCongruency;
use crate::alg::layered::options::edge_constraint::EdgeConstraint;
use crate::alg::layered::options::edge_label_side_selection::EdgeLabelSideSelection;
use crate::alg::layered::options::edge_straightening_strategy::EdgeStraighteningStrategy;
use crate::alg::layered::options::fixed_alignment::FixedAlignment;
use crate::alg::layered::options::graph_compaction_strategy::GraphCompactionStrategy;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::greedy_switch_type::GreedySwitchType;
use crate::alg::layered::options::group_order_strategy::GroupOrderStrategy;
use crate::alg::layered::options::in_layer_constraint::InLayerConstraint;
use crate::alg::layered::options::internal_properties::{EndLabelCells, TargetNodeModelOrder};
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
use crate::alg::layered::options::spacings::Spacings;
use crate::alg::layered::options::wrapping_strategy::WrappingStrategy;
use crate::core::math::kvector::KVector;
use crate::core::math::kvector_chain::KVectorChain;
use crate::core::math::spacing::Spacing;
use crate::core::options::alignment::Alignment;
use crate::core::options::content_alignment::ContentAlignment;
use crate::core::options::direction::Direction;
use crate::core::options::edge_coords::EdgeCoords;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::core::options::edge_routing::EdgeRouting;
use crate::core::options::hierarchy_handling::HierarchyHandling;
use crate::core::options::label_side::LabelSide;
use crate::core::options::node_label_placement::NodeLabelPlacement;
use crate::core::options::port_alignment::PortAlignment;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::core::options::shape_coords::ShapeCoords;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::java::util::{EnumSet, Random};

/// The random generator of a layout (`InternalProperties.RANDOM`): one object, shared by the
/// graph and every component graph that copies its properties, as in Java.
pub type RandomRef = Rc<RefCell<Random>>;

/// The layout algorithm an element resolved to (`CoreOptions.RESOLVED_ALGORITHM`, a
/// `LayoutAlgorithmData` in Java): its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedAlgorithm(pub &'static str);

/// A property: the Java constant, naming a slot of [`Properties`].
pub trait Property: Copy {
    type Value: Clone;
    /// The property's id, as in Java (`org.eclipse.elk.direction`, `origin`).
    const ID: &'static str;
    fn slot(holder: &Properties) -> &Option<Self::Value>;
    fn slot_mut(holder: &mut Properties) -> &mut Option<Self::Value>;
}

/// A property whose Java constant has a default value.
pub trait Defaulted: Property {
    /// `getDefault()` (a fresh copy of a mutable default).
    fn default_value() -> Self::Value;
}

macro_rules! slots {
    ($($slot:ident : $ty:ty),* $(,)?) => {
        /// The properties of one element (`MapPropertyHolder`): one slot per property id.
        #[derive(Clone, Debug, Default)]
        pub struct Properties {
            $(pub(crate) $slot: Option<$ty>,)*
        }

        impl Properties {
            /// `copyProperties(other)`: every property `other` has is set here, others are kept.
            pub fn copy_properties(&mut self, other: &Properties) {
                $(
                    if let Some(v) = &other.$slot {
                        self.$slot = Some(v.clone());
                    }
                )*
            }
        }
    };
}

/// Declares property constants: `NAME: Type => slot` (no default, `getProperty` may return
/// null) or `NAME: Type => slot = default`.
#[macro_export]
macro_rules! properties {
    ($($(#[$meta:meta])* $name:ident : $ty:ty => $slot:ident $(= $default:expr)? ; $id:literal)*) => {
        $(
            $(#[$meta])*
            #[allow(non_camel_case_types)]
            #[derive(Clone, Copy, Debug)]
            pub struct $name;

            impl $crate::graph::properties::Property for $name {
                type Value = $ty;
                const ID: &'static str = $id;
                fn slot(holder: &$crate::graph::properties::Properties) -> &Option<$ty> {
                    &holder.$slot
                }
                fn slot_mut(holder: &mut $crate::graph::properties::Properties) -> &mut Option<$ty> {
                    &mut holder.$slot
                }
            }

            $(
                impl $crate::graph::properties::Defaulted for $name {
                    fn default_value() -> $ty {
                        $default
                    }
                }
            )?
        )*
    };
}

slots! {
    // CoreOptions
    algorithm: String,
    resolved_algorithm: ResolvedAlgorithm,
    alignment: Alignment,
    aspect_ratio: f64,
    content_alignment: EnumSet<ContentAlignment>,
    direction: Direction,
    edge_routing: EdgeRouting,
    hierarchy_handling: HierarchyHandling,
    padding: Spacing,
    interactive_layout: bool,
    port_constraints: PortConstraints,
    position: KVector,
    priority: i32,
    random_seed: i32,
    separate_connected_components: bool,
    junction_points: KVectorChain,
    comment_box: bool,
    hypernode: bool,
    no_layout: bool,
    scale_factor: f64,
    topdown_layout: bool,
    spacing_comment_comment: f64,
    spacing_comment_node: f64,
    spacing_component_component: f64,
    spacing_edge_edge: f64,
    spacing_edge_label: f64,
    spacing_edge_node: f64,
    spacing_label_label: f64,
    spacing_label_node: f64,
    spacing_label_port_horizontal: f64,
    spacing_label_port_vertical: f64,
    spacing_node_node: f64,
    spacing_node_self_loop: f64,
    spacing_port_port: f64,
    spacing_individual: Box<Properties>,
    spacing_ports_surrounding: Spacing,
    partitioning_partition: i32,
    partitioning_activate: bool,
    node_labels_padding: Spacing,
    node_labels_placement: EnumSet<NodeLabelPlacement>,
    node_size_constraints: EnumSet<SizeConstraint>,
    node_size_options: EnumSet<SizeOptions>,
    node_size_minimum: KVector,
    node_size_fixed_graph_size: bool,
    edge_labels_placement: EdgeLabelPlacement,
    edge_labels_inline: bool,
    port_anchor: KVector,
    port_index: i32,
    port_side: PortSide,
    port_border_offset: f64,
    port_labels_placement: EnumSet<PortLabelPlacement>,
    port_labels_treat_as_group: bool,
    port_alignment_default: PortAlignment,
    port_alignment_north: PortAlignment,
    port_alignment_south: PortAlignment,
    port_alignment_west: PortAlignment,
    port_alignment_east: PortAlignment,
    inside_self_loops_activate: bool,
    inside_self_loops_yo: bool,
    json_shape_coords: ShapeCoords,
    json_edge_coords: EdgeCoords,
    // LayeredOptions
    spacing_base_value: f64,
    spacing_edge_edge_between_layers: f64,
    spacing_edge_node_between_layers: f64,
    spacing_node_node_between_layers: f64,
    wrapping_strategy: WrappingStrategy,
    layer_unzipping_strategy: LayerUnzippingStrategy,
    node_placement_network_simplex_node_flexibility: NodeFlexibility,
    node_placement_network_simplex_node_flexibility_default: NodeFlexibility,
    layering_strategy: LayeringStrategy,
    layering_node_promotion_strategy: NodePromotionStrategy,
    layering_layer_constraint: LayerConstraint,
    layering_layer_id: i32,
    cycle_breaking_strategy: CycleBreakingStrategy,
    crossing_minimization_strategy: CrossingMinimizationStrategy,
    crossing_minimization_force_node_model_order: bool,
    crossing_minimization_greedy_switch_activation_threshold: i32,
    crossing_minimization_greedy_switch_type: GreedySwitchType,
    crossing_minimization_greedy_switch_hierarchical_type: GreedySwitchType,
    crossing_minimization_semi_interactive: bool,
    crossing_minimization_position_id: i32,
    merge_edges: bool,
    node_placement_strategy: NodePlacementStrategy,
    node_placement_bk_fixed_alignment: FixedAlignment,
    node_placement_favor_straight_edges: bool,
    feedback_edges: bool,
    compaction_post_compaction_strategy: GraphCompactionStrategy,
    compaction_connected_components: bool,
    high_degree_nodes_treatment: bool,
    edge_labels_side_selection: EdgeLabelSideSelection,
    direction_congruency: DirectionCongruency,
    consider_model_order_strategy: OrderingStrategy,
    consider_model_order_crossing_counter_node_influence: f64,
    consider_model_order_crossing_counter_port_influence: f64,
    consider_model_order_no_model_order: bool,
    consider_model_order_components: ComponentOrderingStrategy,
    consider_model_order_group_model_order_cycle_breaking_id: i32,
    consider_model_order_long_edge_strategy: LongEdgeOrderingStrategy,
    consider_model_order_port_model_order: bool,
    consider_model_order_group_model_order_crossing_minimization_id: i32,
    consider_model_order_group_model_order_cm_group_order_strategy: GroupOrderStrategy,
    consider_model_order_group_model_order_cm_enforced_group_orders: Vec<i32>,
    crossing_minimization_hierarchical_sweepiness: f64,
    generate_position_and_layer_ids: bool,
    edge_routing_self_loop_distribution: SelfLoopDistributionStrategy,
    edge_routing_self_loop_ordering: SelfLoopOrderingStrategy,
    edge_labels_center_label_placement_strategy: CenterEdgeLabelPlacementStrategy,
    priority_direction: i32,
    priority_shortness: i32,
    priority_straightness: i32,
    thoroughness: i32,
    unnecessary_bendpoints: bool,
    port_sorting_strategy: PortSortingStrategy,
    edge_thickness: f64,
    // LayeredOptions read by the Brandes and Koepf node placer
    node_placement_bk_edge_straightening: EdgeStraighteningStrategy,
    // LabelManagementOptions
    label_manager: (),
    // LabelDummySwitcher
    include_label: bool,
    // InternalProperties
    origin: Origin,
    coordinate_system_origin: GraphId,
    processors: Rc<Vec<ProcessorKind>>,
    compound_node: bool,
    inside_connections: bool,
    original_bendpoints: KVectorChain,
    reversed: bool,
    random: RandomRef,
    in_layer_constraint: InLayerConstraint,
    graph_properties: EnumSet<GraphProperties>,
    ext_port_side: PortSide,
    ext_port_connections: EnumSet<PortSide>,
    port_ratio_or_position: f64,
    input_collect: bool,
    output_collect: bool,
    target_offset: KVector,
    spacings: Rc<Spacings>,
    original_port_constraints: PortConstraints,
    model_order: i32,
    max_model_order_nodes: i32,
    cb_num_model_order_groups: i32,
    represented_labels: Vec<LabelId>,
    end_label_edge: EdgeId,
    long_edge_source: PortId,
    long_edge_target: PortId,
    long_edge_has_label_dummies: bool,
    edge_constraint: EdgeConstraint,
    cyclic: bool,
    partition_dummy: bool,
    self_loop_holder: SelfLoopHolderRef,
    hidden_nodes: Vec<NodeId>,
    original_opposite_port: PortId,
    port_dummy: NodeId,
    target_node_model_order: TargetNodeModelOrder,
    long_edge_target_node: NodeId,
    first_try_with_initial_order: bool,
    in_layer_successor_constraints: Vec<NodeId>,
    in_layer_successor_constraints_between_non_dummies: bool,
    in_layer_layout_unit: NodeId,
    top_comments: Vec<NodeId>,
    bottom_comments: Vec<NodeId>,
    barycenter_associates: Vec<NodeId>,
    label_side: LabelSide,
    end_labels: EndLabelCells,
    max_edge_thickness: f64,
    long_edge_before_label_dummy: bool,
    // LayerConstraintPreprocessor
    hidden_node_connections: HiddenNodeConnections,
}

impl Properties {
    /// `getProperty(property)` of a property with a default: the value, or the default.
    pub fn get<P: Defaulted>(&self, _property: P) -> P::Value {
        match P::slot(self) {
            Some(v) => v.clone(),
            None => P::default_value(),
        }
    }

    /// `getProperty(property)` of a property without a default: the value, or `None` (null).
    /// For a property with a default, the stored value only (`getAllProperties().get`).
    pub fn get_opt<P: Property>(&self, _property: P) -> Option<P::Value> {
        P::slot(self).clone()
    }

    /// `getProperty(property)` for changing the value in place: a missing value is set to the
    /// default first, as Java does for mutable defaults.
    pub fn get_mut<P: Defaulted>(&mut self, _property: P) -> &mut P::Value {
        P::slot_mut(self).get_or_insert_with(P::default_value)
    }

    /// The stored value, for changing it in place (`getProperty` of a property without a default,
    /// when it is set).
    pub fn get_present_mut<P: Property>(&mut self, _property: P) -> Option<&mut P::Value> {
        P::slot_mut(self).as_mut()
    }

    /// `setProperty(property, value)`.
    pub fn set<P: Property>(&mut self, _property: P, value: P::Value) {
        *P::slot_mut(self) = Some(value);
    }

    /// `setProperty(property, value)` with a value that may be null, which removes the property.
    pub fn set_opt<P: Property>(&mut self, _property: P, value: Option<P::Value>) {
        *P::slot_mut(self) = value;
    }

    /// `hasProperty(property)` / `getAllProperties().containsKey(property)`.
    pub fn has<P: Property>(&self, _property: P) -> bool {
        P::slot(self).is_some()
    }
}
