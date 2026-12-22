// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// IntermediateProcessorStrategy.java. Changes: create() returns a ProcessorKind, which names the
// processor class and its constructor argument; ElkLayered makes the processor from it. The
// ordinal order, which sorts the processors of a slot, is kept.

use crate::alg::layered::layered_phases::PhaseKind;
use crate::java_enum;

java_enum! {
    /// `IntermediateProcessorStrategy`: the intermediate processors ELK Layered can run between
    /// its phases, in the order they run when they share a slot.
    pub enum IntermediateProcessorStrategy {
        DirectionPreprocessor = "DIRECTION_PREPROCESSOR",
        CommentPreprocessor = "COMMENT_PREPROCESSOR",
        EdgeAndLayerConstraintEdgeReverser = "EDGE_AND_LAYER_CONSTRAINT_EDGE_REVERSER",
        InteractiveExternalPortPositioner = "INTERACTIVE_EXTERNAL_PORT_POSITIONER",
        PartitionPreprocessor = "PARTITION_PREPROCESSOR",
        LabelDummyInserter = "LABEL_DUMMY_INSERTER",
        SelfLoopPreprocessor = "SELF_LOOP_PREPROCESSOR",
        LayerConstraintPreprocessor = "LAYER_CONSTRAINT_PREPROCESSOR",
        PartitionMidprocessor = "PARTITION_MIDPROCESSOR",
        HighDegreeNodeLayerProcessor = "HIGH_DEGREE_NODE_LAYER_PROCESSOR",
        NodePromotion = "NODE_PROMOTION",
        LayerConstraintPostprocessor = "LAYER_CONSTRAINT_POSTPROCESSOR",
        PartitionPostprocessor = "PARTITION_POSTPROCESSOR",
        HierarchicalPortConstraintProcessor = "HIERARCHICAL_PORT_CONSTRAINT_PROCESSOR",
        SemiInteractiveCrossminProcessor = "SEMI_INTERACTIVE_CROSSMIN_PROCESSOR",
        BreakingPointInserter = "BREAKING_POINT_INSERTER",
        LongEdgeSplitter = "LONG_EDGE_SPLITTER",
        PortSideProcessor = "PORT_SIDE_PROCESSOR",
        InvertedPortProcessor = "INVERTED_PORT_PROCESSOR",
        PortListSorter = "PORT_LIST_SORTER",
        SortByInputOrderOfModel = "SORT_BY_INPUT_ORDER_OF_MODEL",
        NorthSouthPortPreprocessor = "NORTH_SOUTH_PORT_PREPROCESSOR",
        BreakingPointProcessor = "BREAKING_POINT_PROCESSOR",
        OneSidedGreedySwitch = "ONE_SIDED_GREEDY_SWITCH",
        TwoSidedGreedySwitch = "TWO_SIDED_GREEDY_SWITCH",
        SelfLoopPortRestorer = "SELF_LOOP_PORT_RESTORER",
        AlternatingLayerUnzipper = "ALTERNATING_LAYER_UNZIPPER",
        SingleEdgeGraphWrapper = "SINGLE_EDGE_GRAPH_WRAPPER",
        InLayerConstraintProcessor = "IN_LAYER_CONSTRAINT_PROCESSOR",
        EndNodePortLabelManagementProcessor = "END_NODE_PORT_LABEL_MANAGEMENT_PROCESSOR",
        LabelAndNodeSizeProcessor = "LABEL_AND_NODE_SIZE_PROCESSOR",
        InnermostNodeMarginCalculator = "INNERMOST_NODE_MARGIN_CALCULATOR",
        SelfLoopRouter = "SELF_LOOP_ROUTER",
        CommentNodeMarginCalculator = "COMMENT_NODE_MARGIN_CALCULATOR",
        EndLabelPreprocessor = "END_LABEL_PREPROCESSOR",
        LabelDummySwitcher = "LABEL_DUMMY_SWITCHER",
        CenterLabelManagementProcessor = "CENTER_LABEL_MANAGEMENT_PROCESSOR",
        LabelSideSelector = "LABEL_SIDE_SELECTOR",
        HyperedgeDummyMerger = "HYPEREDGE_DUMMY_MERGER",
        HierarchicalPortDummySizeProcessor = "HIERARCHICAL_PORT_DUMMY_SIZE_PROCESSOR",
        LayerSizeAndGraphHeightCalculator = "LAYER_SIZE_AND_GRAPH_HEIGHT_CALCULATOR",
        HierarchicalPortPositionProcessor = "HIERARCHICAL_PORT_POSITION_PROCESSOR",
        ConstraintsPostprocessor = "CONSTRAINTS_POSTPROCESSOR",
        CommentPostprocessor = "COMMENT_POSTPROCESSOR",
        HypernodeProcessor = "HYPERNODE_PROCESSOR",
        HierarchicalPortOrthogonalEdgeRouter = "HIERARCHICAL_PORT_ORTHOGONAL_EDGE_ROUTER",
        LongEdgeJoiner = "LONG_EDGE_JOINER",
        SelfLoopPostprocessor = "SELF_LOOP_POSTPROCESSOR",
        BreakingPointRemover = "BREAKING_POINT_REMOVER",
        NorthSouthPortPostprocessor = "NORTH_SOUTH_PORT_POSTPROCESSOR",
        HorizontalCompactor = "HORIZONTAL_COMPACTOR",
        LabelDummyRemover = "LABEL_DUMMY_REMOVER",
        FinalSplineBendpointsCalculator = "FINAL_SPLINE_BENDPOINTS_CALCULATOR",
        EndLabelSorter = "END_LABEL_SORTER",
        ReversedEdgeRestorer = "REVERSED_EDGE_RESTORER",
        EndLabelPostprocessor = "END_LABEL_POSTPROCESSOR",
        HierarchicalNodeResizer = "HIERARCHICAL_NODE_RESIZER",
        DirectionPostprocessor = "DIRECTION_POSTPROCESSOR",
    }
}

/// A layout processor as the algorithm assembler lists it: a phase, or an intermediate
/// processor made by its strategy. The Java list holds processor objects; this names the class
/// (and constructor argument) of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessorKind {
    Phase(PhaseKind),
    Intermediate(IntermediateProcessorStrategy),
}

impl ProcessorKind {
    /// The Java class of the processor (`processor.getClass().getName()`), as the trace names it.
    pub fn class_name(self) -> &'static str {
        match self {
            ProcessorKind::Phase(phase) => phase.class_name(),
            ProcessorKind::Intermediate(strategy) => strategy.class_name(),
        }
    }
}

impl IntermediateProcessorStrategy {
    /// `create()`: the processor this strategy makes.
    pub fn create(self) -> ProcessorKind {
        ProcessorKind::Intermediate(self)
    }

    /// The class of the processor `create()` makes.
    pub fn class_name(self) -> &'static str {
        match self {
            IntermediateProcessorStrategy::DirectionPreprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.GraphTransformer"
            } // GraphTransformer.Mode.TO_INPUT_DIRECTION
            IntermediateProcessorStrategy::CommentPreprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.CommentPreprocessor"
            }
            IntermediateProcessorStrategy::EdgeAndLayerConstraintEdgeReverser => {
                "org.eclipse.elk.alg.layered.intermediate.EdgeAndLayerConstraintEdgeReverser"
            }
            IntermediateProcessorStrategy::InteractiveExternalPortPositioner => {
                "org.eclipse.elk.alg.layered.intermediate.InteractiveExternalPortPositioner"
            }
            IntermediateProcessorStrategy::PartitionPreprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.PartitionPreprocessor"
            }
            IntermediateProcessorStrategy::LabelDummyInserter => {
                "org.eclipse.elk.alg.layered.intermediate.LabelDummyInserter"
            }
            IntermediateProcessorStrategy::SelfLoopPreprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.SelfLoopPreProcessor"
            }
            IntermediateProcessorStrategy::LayerConstraintPreprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.LayerConstraintPreprocessor"
            }
            IntermediateProcessorStrategy::PartitionMidprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.PartitionMidprocessor"
            }
            IntermediateProcessorStrategy::HighDegreeNodeLayerProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.HighDegreeNodeLayeringProcessor"
            }
            IntermediateProcessorStrategy::NodePromotion => {
                "org.eclipse.elk.alg.layered.intermediate.NodePromotion"
            }
            IntermediateProcessorStrategy::LayerConstraintPostprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.LayerConstraintPostprocessor"
            }
            IntermediateProcessorStrategy::PartitionPostprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.PartitionPostprocessor"
            }
            IntermediateProcessorStrategy::HierarchicalPortConstraintProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.HierarchicalPortConstraintProcessor"
            }
            IntermediateProcessorStrategy::SemiInteractiveCrossminProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.SemiInteractiveCrossMinProcessor"
            }
            IntermediateProcessorStrategy::BreakingPointInserter => {
                "org.eclipse.elk.alg.layered.intermediate.wrapping.BreakingPointInserter"
            }
            IntermediateProcessorStrategy::LongEdgeSplitter => {
                "org.eclipse.elk.alg.layered.intermediate.LongEdgeSplitter"
            }
            IntermediateProcessorStrategy::PortSideProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.PortSideProcessor"
            }
            IntermediateProcessorStrategy::InvertedPortProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.InvertedPortProcessor"
            }
            IntermediateProcessorStrategy::PortListSorter => {
                "org.eclipse.elk.alg.layered.intermediate.PortListSorter"
            }
            IntermediateProcessorStrategy::SortByInputOrderOfModel => {
                "org.eclipse.elk.alg.layered.intermediate.SortByInputModelProcessor"
            }
            IntermediateProcessorStrategy::NorthSouthPortPreprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.NorthSouthPortPreprocessor"
            }
            IntermediateProcessorStrategy::BreakingPointProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.wrapping.BreakingPointProcessor"
            }
            IntermediateProcessorStrategy::OneSidedGreedySwitch => {
                "org.eclipse.elk.alg.layered.p3order.LayerSweepCrossingMinimizer"
            } // CrossMinType.ONE_SIDED_GREEDY_SWITCH
            IntermediateProcessorStrategy::TwoSidedGreedySwitch => {
                "org.eclipse.elk.alg.layered.p3order.LayerSweepCrossingMinimizer"
            } // CrossMinType.TWO_SIDED_GREEDY_SWITCH
            IntermediateProcessorStrategy::SelfLoopPortRestorer => {
                "org.eclipse.elk.alg.layered.intermediate.SelfLoopPortRestorer"
            }
            IntermediateProcessorStrategy::AlternatingLayerUnzipper => {
                "org.eclipse.elk.alg.layered.intermediate.unzipping.AlternatingLayerUnzipper"
            }
            IntermediateProcessorStrategy::SingleEdgeGraphWrapper => {
                "org.eclipse.elk.alg.layered.intermediate.wrapping.SingleEdgeGraphWrapper"
            }
            IntermediateProcessorStrategy::InLayerConstraintProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.InLayerConstraintProcessor"
            }
            IntermediateProcessorStrategy::EndNodePortLabelManagementProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.LabelManagementProcessor"
            } // false
            IntermediateProcessorStrategy::LabelAndNodeSizeProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.LabelAndNodeSizeProcessor"
            }
            IntermediateProcessorStrategy::InnermostNodeMarginCalculator => {
                "org.eclipse.elk.alg.layered.intermediate.InnermostNodeMarginCalculator"
            }
            IntermediateProcessorStrategy::SelfLoopRouter => {
                "org.eclipse.elk.alg.layered.intermediate.SelfLoopRouter"
            }
            IntermediateProcessorStrategy::CommentNodeMarginCalculator => {
                "org.eclipse.elk.alg.layered.intermediate.CommentNodeMarginCalculator"
            }
            IntermediateProcessorStrategy::EndLabelPreprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.EndLabelPreprocessor"
            }
            IntermediateProcessorStrategy::LabelDummySwitcher => {
                "org.eclipse.elk.alg.layered.intermediate.LabelDummySwitcher"
            }
            IntermediateProcessorStrategy::CenterLabelManagementProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.LabelManagementProcessor"
            } // true
            IntermediateProcessorStrategy::LabelSideSelector => {
                "org.eclipse.elk.alg.layered.intermediate.LabelSideSelector"
            }
            IntermediateProcessorStrategy::HyperedgeDummyMerger => {
                "org.eclipse.elk.alg.layered.intermediate.HyperedgeDummyMerger"
            }
            IntermediateProcessorStrategy::HierarchicalPortDummySizeProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.HierarchicalPortDummySizeProcessor"
            }
            IntermediateProcessorStrategy::LayerSizeAndGraphHeightCalculator => {
                "org.eclipse.elk.alg.layered.intermediate.LayerSizeAndGraphHeightCalculator"
            }
            IntermediateProcessorStrategy::HierarchicalPortPositionProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.HierarchicalPortPositionProcessor"
            }
            IntermediateProcessorStrategy::ConstraintsPostprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.ConstraintsPostprocessor"
            }
            IntermediateProcessorStrategy::CommentPostprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.CommentPostprocessor"
            }
            IntermediateProcessorStrategy::HypernodeProcessor => {
                "org.eclipse.elk.alg.layered.intermediate.HypernodesProcessor"
            }
            IntermediateProcessorStrategy::HierarchicalPortOrthogonalEdgeRouter => {
                "org.eclipse.elk.alg.layered.intermediate.HierarchicalPortOrthogonalEdgeRouter"
            }
            IntermediateProcessorStrategy::LongEdgeJoiner => {
                "org.eclipse.elk.alg.layered.intermediate.LongEdgeJoiner"
            }
            IntermediateProcessorStrategy::SelfLoopPostprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.SelfLoopPostProcessor"
            }
            IntermediateProcessorStrategy::BreakingPointRemover => {
                "org.eclipse.elk.alg.layered.intermediate.wrapping.BreakingPointRemover"
            }
            IntermediateProcessorStrategy::NorthSouthPortPostprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.NorthSouthPortPostprocessor"
            }
            IntermediateProcessorStrategy::HorizontalCompactor => {
                "org.eclipse.elk.alg.layered.intermediate.compaction.HorizontalGraphCompactor"
            }
            IntermediateProcessorStrategy::LabelDummyRemover => {
                "org.eclipse.elk.alg.layered.intermediate.LabelDummyRemover"
            }
            IntermediateProcessorStrategy::FinalSplineBendpointsCalculator => {
                "org.eclipse.elk.alg.layered.intermediate.FinalSplineBendpointsCalculator"
            }
            IntermediateProcessorStrategy::EndLabelSorter => {
                "org.eclipse.elk.alg.layered.intermediate.EndLabelSorter"
            }
            IntermediateProcessorStrategy::ReversedEdgeRestorer => {
                "org.eclipse.elk.alg.layered.intermediate.ReversedEdgeRestorer"
            }
            IntermediateProcessorStrategy::EndLabelPostprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.EndLabelPostprocessor"
            }
            IntermediateProcessorStrategy::HierarchicalNodeResizer => {
                "org.eclipse.elk.alg.layered.intermediate.HierarchicalNodeResizingProcessor"
            }
            IntermediateProcessorStrategy::DirectionPostprocessor => {
                "org.eclipse.elk.alg.layered.intermediate.GraphTransformer"
            } // GraphTransformer.Mode.TO_INTERNAL_LTR
        }
    }
}
