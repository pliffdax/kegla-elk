// Copyright (c) 2015, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/Core.melk and the
// CoreOptions.java generated from it. Changes: only the options the ported code reads or
// writes, as property constants with the ids and defaults of CoreOptions; float defaults keep
// their single-precision value (rule 3 of the crate README).

#![allow(non_camel_case_types)]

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
use crate::core::options::node_label_placement::NodeLabelPlacement;
use crate::core::options::port_alignment::PortAlignment;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::core::options::shape_coords::ShapeCoords;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::graph::properties::{Properties, ResolvedAlgorithm};
use crate::java::util::EnumSet;
use crate::properties;

properties! {
    ALGORITHM: String => algorithm; "org.eclipse.elk.algorithm"
    RESOLVED_ALGORITHM: ResolvedAlgorithm => resolved_algorithm; "org.eclipse.elk.resolvedAlgorithm"
    ALIGNMENT: Alignment => alignment = Alignment::Automatic; "org.eclipse.elk.alignment"
    ASPECT_RATIO: f64 => aspect_ratio; "org.eclipse.elk.aspectRatio"
    CONTENT_ALIGNMENT: EnumSet<ContentAlignment> => content_alignment = ContentAlignment::top_left(); "org.eclipse.elk.contentAlignment"
    DIRECTION: Direction => direction = Direction::Undefined; "org.eclipse.elk.direction"
    EDGE_ROUTING: EdgeRouting => edge_routing = EdgeRouting::Undefined; "org.eclipse.elk.edgeRouting"
    HIERARCHY_HANDLING: HierarchyHandling => hierarchy_handling = HierarchyHandling::Inherit; "org.eclipse.elk.hierarchyHandling"
    PADDING: Spacing => padding = Spacing::uniform(12.0); "org.eclipse.elk.padding"
    INTERACTIVE_LAYOUT: bool => interactive_layout = false; "org.eclipse.elk.interactiveLayout"
    PORT_CONSTRAINTS: PortConstraints => port_constraints = PortConstraints::Undefined; "org.eclipse.elk.portConstraints"
    POSITION: KVector => position; "org.eclipse.elk.position"
    PRIORITY: i32 => priority; "org.eclipse.elk.priority"
    RANDOM_SEED: i32 => random_seed; "org.eclipse.elk.randomSeed"
    SEPARATE_CONNECTED_COMPONENTS: bool => separate_connected_components; "org.eclipse.elk.separateConnectedComponents"
    JUNCTION_POINTS: KVectorChain => junction_points = KVectorChain::new(); "org.eclipse.elk.junctionPoints"
    COMMENT_BOX: bool => comment_box = false; "org.eclipse.elk.commentBox"
    HYPERNODE: bool => hypernode = false; "org.eclipse.elk.hypernode"
    NO_LAYOUT: bool => no_layout = false; "org.eclipse.elk.noLayout"
    SCALE_FACTOR: f64 => scale_factor = 1.0; "org.eclipse.elk.scaleFactor"
    TOPDOWN_LAYOUT: bool => topdown_layout = false; "org.eclipse.elk.topdownLayout"
    SPACING_COMMENT_COMMENT: f64 => spacing_comment_comment = 10.0; "org.eclipse.elk.spacing.commentComment"
    SPACING_COMMENT_NODE: f64 => spacing_comment_node = 10.0; "org.eclipse.elk.spacing.commentNode"
    SPACING_COMPONENT_COMPONENT: f64 => spacing_component_component = 20.0 /* 20f */; "org.eclipse.elk.spacing.componentComponent"
    SPACING_EDGE_EDGE: f64 => spacing_edge_edge = 10.0; "org.eclipse.elk.spacing.edgeEdge"
    SPACING_EDGE_LABEL: f64 => spacing_edge_label = 2.0; "org.eclipse.elk.spacing.edgeLabel"
    SPACING_EDGE_NODE: f64 => spacing_edge_node = 10.0; "org.eclipse.elk.spacing.edgeNode"
    SPACING_LABEL_LABEL: f64 => spacing_label_label = 0.0; "org.eclipse.elk.spacing.labelLabel"
    SPACING_LABEL_NODE: f64 => spacing_label_node = 5.0; "org.eclipse.elk.spacing.labelNode"
    SPACING_LABEL_PORT_HORIZONTAL: f64 => spacing_label_port_horizontal = 1.0; "org.eclipse.elk.spacing.labelPortHorizontal"
    SPACING_LABEL_PORT_VERTICAL: f64 => spacing_label_port_vertical = 1.0; "org.eclipse.elk.spacing.labelPortVertical"
    SPACING_NODE_NODE: f64 => spacing_node_node = 20.0; "org.eclipse.elk.spacing.nodeNode"
    SPACING_NODE_SELF_LOOP: f64 => spacing_node_self_loop = 10.0; "org.eclipse.elk.spacing.nodeSelfLoop"
    SPACING_PORT_PORT: f64 => spacing_port_port = 10.0; "org.eclipse.elk.spacing.portPort"
    /// `IndividualSpacings`: a holder of spacing options for one node.
    SPACING_INDIVIDUAL: Box<Properties> => spacing_individual; "org.eclipse.elk.spacing.individual"
    SPACING_PORTS_SURROUNDING: Spacing => spacing_ports_surrounding = Spacing::uniform(0.0); "org.eclipse.elk.spacing.portsSurrounding"
    PARTITIONING_PARTITION: i32 => partitioning_partition; "org.eclipse.elk.partitioning.partition"
    PARTITIONING_ACTIVATE: bool => partitioning_activate = false; "org.eclipse.elk.partitioning.activate"
    NODE_LABELS_PADDING: Spacing => node_labels_padding = Spacing::uniform(5.0); "org.eclipse.elk.nodeLabels.padding"
    NODE_LABELS_PLACEMENT: EnumSet<NodeLabelPlacement> => node_labels_placement = NodeLabelPlacement::fixed(); "org.eclipse.elk.nodeLabels.placement"
    NODE_SIZE_CONSTRAINTS: EnumSet<SizeConstraint> => node_size_constraints = EnumSet::none_of(); "org.eclipse.elk.nodeSize.constraints"
    NODE_SIZE_OPTIONS: EnumSet<SizeOptions> => node_size_options = EnumSet::of(&[SizeOptions::DefaultMinimumSize]); "org.eclipse.elk.nodeSize.options"
    NODE_SIZE_MINIMUM: KVector => node_size_minimum = KVector::new(0.0, 0.0); "org.eclipse.elk.nodeSize.minimum"
    NODE_SIZE_FIXED_GRAPH_SIZE: bool => node_size_fixed_graph_size = false; "org.eclipse.elk.nodeSize.fixedGraphSize"
    EDGE_LABELS_PLACEMENT: EdgeLabelPlacement => edge_labels_placement = EdgeLabelPlacement::Center; "org.eclipse.elk.edgeLabels.placement"
    EDGE_LABELS_INLINE: bool => edge_labels_inline = false; "org.eclipse.elk.edgeLabels.inline"
    EDGE_THICKNESS: f64 => edge_thickness = 1.0; "org.eclipse.elk.edge.thickness"
    PORT_ANCHOR: KVector => port_anchor; "org.eclipse.elk.port.anchor"
    PORT_INDEX: i32 => port_index; "org.eclipse.elk.port.index"
    PORT_SIDE: PortSide => port_side = PortSide::Undefined; "org.eclipse.elk.port.side"
    PORT_BORDER_OFFSET: f64 => port_border_offset; "org.eclipse.elk.port.borderOffset"
    PORT_LABELS_PLACEMENT: EnumSet<PortLabelPlacement> => port_labels_placement = PortLabelPlacement::outside(); "org.eclipse.elk.portLabels.placement"
    PORT_LABELS_TREAT_AS_GROUP: bool => port_labels_treat_as_group = true; "org.eclipse.elk.portLabels.treatAsGroup"
    PORT_ALIGNMENT_DEFAULT: PortAlignment => port_alignment_default = PortAlignment::Distributed; "org.eclipse.elk.portAlignment.default"
    PORT_ALIGNMENT_NORTH: PortAlignment => port_alignment_north; "org.eclipse.elk.portAlignment.north"
    PORT_ALIGNMENT_SOUTH: PortAlignment => port_alignment_south; "org.eclipse.elk.portAlignment.south"
    PORT_ALIGNMENT_WEST: PortAlignment => port_alignment_west; "org.eclipse.elk.portAlignment.west"
    PORT_ALIGNMENT_EAST: PortAlignment => port_alignment_east; "org.eclipse.elk.portAlignment.east"
    INSIDE_SELF_LOOPS_ACTIVATE: bool => inside_self_loops_activate = false; "org.eclipse.elk.insideSelfLoops.activate"
    INSIDE_SELF_LOOPS_YO: bool => inside_self_loops_yo = false; "org.eclipse.elk.insideSelfLoops.yo"
    JSON_SHAPE_COORDS: ShapeCoords => json_shape_coords = ShapeCoords::Inherit; "org.eclipse.elk.json.shapeCoords"
    JSON_EDGE_COORDS: EdgeCoords => json_edge_coords = EdgeCoords::Inherit; "org.eclipse.elk.json.edgeCoords"
}
