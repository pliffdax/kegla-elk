// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/
// InternalProperties.java. Changes: only the properties the ported code reads or writes; an
// object reference (an LGraph, an ElkNode, a processor list) is an index or a shared value.

#![allow(non_camel_case_types)]

use std::cell::RefCell;
use std::rc::Rc;

use crate::alg::common::nodespacing::cellsystem::cell::{CellId, CellSystem};
use crate::alg::layered::graph::{EdgeId, GraphId, LabelId, NodeId, Origin, PortId};
use crate::alg::layered::intermediate::intermediate_processor_strategy::ProcessorKind;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolderRef;
use crate::alg::layered::options::edge_constraint::EdgeConstraint;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::in_layer_constraint::InLayerConstraint;
use crate::alg::layered::options::spacings::Spacings;
use crate::core::math::kvector::KVector;
use crate::core::math::kvector_chain::KVectorChain;
use crate::core::options::label_side::LabelSide;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::graph::properties::RandomRef;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{EnumSet, HashMap};
use crate::properties;

properties! {
    /// The element of the input graph (or of the layered graph) an element was made from.
    ORIGIN: Origin => origin; "origin"
    COORDINATE_SYSTEM_ORIGIN: GraphId => coordinate_system_origin; "coordinateOrigin"
    /// The processors ELK Layered runs on a graph, in order.
    PROCESSORS: Rc<Vec<ProcessorKind>> => processors; "processors"
    COMPOUND_NODE: bool => compound_node = false; "compoundNode"
    INSIDE_CONNECTIONS: bool => inside_connections = false; "insideConnections"
    /// The comment boxes placed above a node (`TOP_COMMENTS`); no FlowCraft graph has any.
    TOP_COMMENTS: Vec<NodeId> => top_comments; "topComments"
    /// The comment boxes placed below a node (`BOTTOM_COMMENTS`).
    BOTTOM_COMMENTS: Vec<NodeId> => bottom_comments; "bottomComments"
    ORIGINAL_BENDPOINTS: KVectorChain => original_bendpoints; "originalBendpoints"
    REVERSED: bool => reversed = false; "reversed"
    RANDOM: RandomRef => random; "random"
    IN_LAYER_CONSTRAINT: InLayerConstraint => in_layer_constraint = InLayerConstraint::None; "inLayerConstraint"
    GRAPH_PROPERTIES: EnumSet<GraphProperties> => graph_properties = EnumSet::none_of(); "graphProperties"
    EXT_PORT_SIDE: PortSide => ext_port_side = PortSide::Undefined; "externalPortSide"
    EXT_PORT_CONNECTIONS: EnumSet<PortSide> => ext_port_connections = EnumSet::none_of(); "externalPortConnections"
    PORT_RATIO_OR_POSITION: f64 => port_ratio_or_position = 0.0; "portRatioOrPosition"
    INPUT_COLLECT: bool => input_collect = false; "inputCollect"
    OUTPUT_COLLECT: bool => output_collect = false; "outputCollect"
    TARGET_OFFSET: KVector => target_offset; "targetOffset"
    SPACINGS: Rc<Spacings> => spacings; "spacings"
    ORIGINAL_PORT_CONSTRAINTS: PortConstraints => original_port_constraints; "originalPortConstraints"
    MODEL_ORDER: i32 => model_order; "modelOrder"
    MAX_MODEL_ORDER_NODES: i32 => max_model_order_nodes; "modelOrder.maximum"
    CB_NUM_MODEL_ORDER_GROUPS: i32 => cb_num_model_order_groups; "modelOrderGroups.cb.number"
    /// The labels a label dummy node stands for.
    REPRESENTED_LABELS: Vec<LabelId> => represented_labels; "representedLabels"
    /// The edge an end label belonged to before it was moved to a dummy edge.
    END_LABEL_EDGE: EdgeId => end_label_edge; "endLabel.origin"
    LONG_EDGE_SOURCE: PortId => long_edge_source; "longEdgeSource"
    LONG_EDGE_TARGET: PortId => long_edge_target; "longEdgeTarget"
    LONG_EDGE_HAS_LABEL_DUMMIES: bool => long_edge_has_label_dummies = false; "longEdgeHasLabelDummies"
    EDGE_CONSTRAINT: EdgeConstraint => edge_constraint = EdgeConstraint::None; "edgeConstraint"
    CYCLIC: bool => cyclic = false; "cyclic"
    PARTITION_DUMMY: bool => partition_dummy = false; "partitionConstraint"
    /// The self loops of a node, taken out of the graph (`SelfLoopHolder`, shared as in Java).
    SELF_LOOP_HOLDER: SelfLoopHolderRef => self_loop_holder; "selfLoopHolder"
    HIDDEN_NODES: Vec<NodeId> => hidden_nodes; "layerConstraints.hiddenNodes"
    ORIGINAL_OPPOSITE_PORT: PortId => original_opposite_port; "layerConstraints.opposidePort"
    /// The external port dummy node a port of a hierarchical node stands for.
    PORT_DUMMY: NodeId => port_dummy; "portDummy"
    /// Per node, the smallest model order of its outgoing edges to each target node
    /// (`SortByInputModelProcessor.longEdgeTargetNodePreprocessing`).
    TARGET_NODE_MODEL_ORDER: TargetNodeModelOrder => target_node_model_order; "targetNode.modelOrder"
    /// The normal node a port's long edge ends at.
    LONG_EDGE_TARGET_NODE: NodeId => long_edge_target_node; "longEdgeTargetNode"
    FIRST_TRY_WITH_INITIAL_ORDER: bool => first_try_with_initial_order = false; "firstTryWithInitialOrder"
    /// The same id as `FIRST_TRY_WITH_INITIAL_ORDER` in ELK, so the same property (one slot).
    SECOND_TRY_WITH_INITIAL_ORDER: bool => first_try_with_initial_order = false; "firstTryWithInitialOrder"
    IN_LAYER_SUCCESSOR_CONSTRAINTS: Vec<NodeId> => in_layer_successor_constraints = Vec::new(); "inLayerSuccessorConstraint"
    IN_LAYER_SUCCESSOR_CONSTRAINTS_BETWEEN_NON_DUMMIES: bool => in_layer_successor_constraints_between_non_dummies = false; "inLayerSuccessorConstraintBetweenNonDummies"
    IN_LAYER_LAYOUT_UNIT: NodeId => in_layer_layout_unit; "inLayerLayoutUnit"
    BARYCENTER_ASSOCIATES: Vec<NodeId> => barycenter_associates; "barycenterAssociates"
    /// The side of its edge a label is placed on.
    LABEL_SIDE: LabelSide => label_side = LabelSide::Unknown; "labelSide"
    /// The end labels of a node's ports, in label cells (`Map<LPort, LabelCell>`).
    END_LABELS: EndLabelCells => end_labels; "endLabels"
    /// The maximum thickness of any edge connected to a port.
    MAX_EDGE_THICKNESS: f64 => max_edge_thickness = 0.0; "maxEdgeThickness"
    /// Whether a long edge dummy comes before a label dummy on its long edge.
    LONG_EDGE_BEFORE_LABEL_DUMMY: bool => long_edge_before_label_dummy = false; "longEdgeBeforeLabelDummy"
}

/// The value of `TARGET_NODE_MODEL_ORDER`: a `HashMap<LNode, Integer>`, shared by reference.
pub type TargetNodeModelOrder = Rc<HashMap<IdentityKey<NodeId>, i32>>;

/// The value of `END_LABELS`: the `HashMap<LPort, LabelCell>` `EndLabelPreprocessor` makes for a
/// node, shared by reference as Java shares the map (`EndLabelSorter` reorders the cells' labels,
/// `EndLabelPostprocessor` moves the cells).
pub type EndLabelCells = Rc<RefCell<EndLabels>>;

/// The map of `END_LABELS`: the cells live in their own cell system and the map holds their ids.
#[derive(Debug, Default)]
pub struct EndLabels {
    /// The label cells.
    pub cells: CellSystem,
    /// Each port with end labels, to its cell, keyed by the port's identity hash.
    pub map: HashMap<IdentityKey<PortId>, CellId>,
}
