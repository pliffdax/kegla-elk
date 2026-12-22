// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/ElkLayered.java.
// Changes: doLayout and its helpers only (compound layout and the test-run methods are left
// out); the progress monitor is left out; the test controller's notifications and elkjs's
// trace hook ($keglaTrace, docs/evidence/flow/elk-port/trace/elkjs-trace.patch) are one
// observer interface (LayoutObserver), which may also run something in place of a processor;
// processor objects are made from the assembled list, one per entry, shared by the
// components; a processor not ported (none FlowCraft selects) is an unsupported error; the elements a processor makes
// are named for the trace after its slot ($keglaBegin, $keglaEnd).

use crate::alg::layered::components::components_processor::ComponentsProcessor;
use crate::alg::layered::graph::{GraphId, LGraphArena, NodeType};
use crate::alg::layered::graph_configurator::GraphConfigurator;
use crate::alg::layered::intermediate::edge_and_layer_constraint_edge_reverser::EdgeAndLayerConstraintEdgeReverser;
use crate::alg::layered::intermediate::end_label_postprocessor::EndLabelPostprocessor;
use crate::alg::layered::intermediate::end_label_preprocessor::EndLabelPreprocessor;
use crate::alg::layered::intermediate::end_label_sorter::EndLabelSorter;
use crate::alg::layered::intermediate::graph_transformer::{GraphTransformer, Mode};
use crate::alg::layered::intermediate::in_layer_constraint_processor::InLayerConstraintProcessor;
use crate::alg::layered::intermediate::innermost_node_margin_calculator::InnermostNodeMarginCalculator;
use crate::alg::layered::intermediate::intermediate_processor_strategy::{
    IntermediateProcessorStrategy, ProcessorKind,
};
use crate::alg::layered::intermediate::label_and_node_size_processor::LabelAndNodeSizeProcessor;
use crate::alg::layered::intermediate::label_dummy_inserter::LabelDummyInserter;
use crate::alg::layered::intermediate::label_dummy_remover::LabelDummyRemover;
use crate::alg::layered::intermediate::label_dummy_switcher::LabelDummySwitcher;
use crate::alg::layered::intermediate::label_side_selector::LabelSideSelector;
use crate::alg::layered::intermediate::layer_constraint_postprocessor::LayerConstraintPostprocessor;
use crate::alg::layered::intermediate::layer_constraint_preprocessor::LayerConstraintPreprocessor;
use crate::alg::layered::intermediate::layer_size_and_graph_height_calculator::LayerSizeAndGraphHeightCalculator;
use crate::alg::layered::intermediate::long_edge_joiner::LongEdgeJoiner;
use crate::alg::layered::intermediate::long_edge_splitter::LongEdgeSplitter;
use crate::alg::layered::intermediate::partition_midprocessor::PartitionMidprocessor;
use crate::alg::layered::intermediate::partition_postprocessor::PartitionPostprocessor;
use crate::alg::layered::intermediate::partition_preprocessor::PartitionPreprocessor;
use crate::alg::layered::intermediate::port_list_sorter::PortListSorter;
use crate::alg::layered::intermediate::port_side_processor::PortSideProcessor;
use crate::alg::layered::intermediate::reversed_edge_restorer::ReversedEdgeRestorer;
use crate::alg::layered::intermediate::self_loop_port_restorer::SelfLoopPortRestorer;
use crate::alg::layered::intermediate::self_loop_post_processor::SelfLoopPostProcessor;
use crate::alg::layered::intermediate::self_loop_pre_processor::SelfLoopPreProcessor;
use crate::alg::layered::intermediate::self_loop_router::SelfLoopRouter;
use crate::alg::layered::intermediate::sort_by_input_model_processor::SortByInputModelProcessor;
use crate::alg::layered::layered_phases::PhaseKind;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::p1cycles::greedy_cycle_breaker::GreedyCycleBreaker;
use crate::alg::layered::p2layers::network_simplex_layerer::NetworkSimplexLayerer;
use crate::alg::layered::p3order::layer_sweep_crossing_minimizer::{
    CrossMinType, LayerSweepCrossingMinimizer,
};
use crate::alg::layered::p4nodes::bk::bk_node_placer::BKNodePlacer;
use crate::alg::layered::p4nodes::network_simplex_placer::NetworkSimplexPlacer;
use crate::alg::layered::p5edges::orthogonal_edge_router::OrthogonalEdgeRouter;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::math::kvector::KVector;
use crate::core::options::content_alignment::ContentAlignment;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::core::util::elk_util;
use crate::error::ElkError;
use crate::graph::elk_graph::ElkGraph;
use crate::java::lang::math;

/// Watches a layout run, and may stand in for processors: the hooks of ELK Layered's test
/// controller (`notifyProcessorReady`/`notifyProcessorFinished`) and of the corpus's trace patch.
pub trait LayoutObserver {
    /// Before the processor at `slot` of a component's list runs. Returning `Some` runs nothing
    /// and takes that result as the processor's.
    fn processor_ready(
        &mut self,
        _slot: usize,
        _processor: ProcessorKind,
        _g: &mut LGraphArena,
        _elk: &ElkGraph,
        _graph: GraphId,
    ) -> Option<Result<(), ElkError>> {
        None
    }

    /// The graph of a component before its first processor (`slot` -1, no processor) and after
    /// each processor: where the trace patch calls `$keglaTrace`.
    fn trace(
        &mut self,
        _slot: i32,
        _processor: Option<ProcessorKind>,
        _g: &LGraphArena,
        _elk: &ElkGraph,
        _graph: GraphId,
    ) {
    }
}

/// An observer that does nothing.
#[derive(Debug, Default)]
pub struct NoObserver;

impl LayoutObserver for NoObserver {}

/// The processor object for a list entry, if the port has it.
fn create_processor(kind: ProcessorKind) -> Option<Box<dyn ILayoutProcessor>> {
    match kind {
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::DirectionPreprocessor) => {
            Some(Box::new(GraphTransformer::new(Mode::ToInputDirection)))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::DirectionPostprocessor) => {
            Some(Box::new(GraphTransformer::new(Mode::ToInternalLtr)))
        }
        ProcessorKind::Intermediate(
            IntermediateProcessorStrategy::EdgeAndLayerConstraintEdgeReverser,
        ) => Some(Box::new(EdgeAndLayerConstraintEdgeReverser)),
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::PartitionPreprocessor) => {
            Some(Box::new(PartitionPreprocessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::LabelDummyInserter) => {
            Some(Box::new(LabelDummyInserter))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::SelfLoopPreprocessor) => {
            Some(Box::new(SelfLoopPreProcessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::LayerConstraintPreprocessor) => {
            Some(Box::new(LayerConstraintPreprocessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::PartitionMidprocessor) => {
            Some(Box::new(PartitionMidprocessor))
        }
        ProcessorKind::Intermediate(
            IntermediateProcessorStrategy::LayerConstraintPostprocessor,
        ) => Some(Box::new(LayerConstraintPostprocessor)),
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::LongEdgeSplitter) => {
            Some(Box::new(LongEdgeSplitter))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::LongEdgeJoiner) => {
            Some(Box::new(LongEdgeJoiner))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::PortSideProcessor) => {
            Some(Box::new(PortSideProcessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::PortListSorter) => {
            Some(Box::new(PortListSorter))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::PartitionPostprocessor) => {
            Some(Box::new(PartitionPostprocessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::ReversedEdgeRestorer) => {
            Some(Box::new(ReversedEdgeRestorer))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::SortByInputOrderOfModel) => {
            Some(Box::new(SortByInputModelProcessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::OneSidedGreedySwitch) => {
            Some(Box::new(LayerSweepCrossingMinimizer::new(
                CrossMinType::OneSidedGreedySwitch,
            )))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::TwoSidedGreedySwitch) => {
            Some(Box::new(LayerSweepCrossingMinimizer::new(
                CrossMinType::TwoSidedGreedySwitch,
            )))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::SelfLoopPortRestorer) => {
            Some(Box::new(SelfLoopPortRestorer::default()))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::InLayerConstraintProcessor) => {
            Some(Box::new(InLayerConstraintProcessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::LabelAndNodeSizeProcessor) => {
            Some(Box::new(LabelAndNodeSizeProcessor))
        }
        ProcessorKind::Intermediate(
            IntermediateProcessorStrategy::InnermostNodeMarginCalculator,
        ) => Some(Box::new(InnermostNodeMarginCalculator)),
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::SelfLoopRouter) => {
            Some(Box::new(SelfLoopRouter::default()))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::SelfLoopPostprocessor) => {
            Some(Box::new(SelfLoopPostProcessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::EndLabelPreprocessor) => {
            Some(Box::new(EndLabelPreprocessor))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::LabelDummySwitcher) => {
            Some(Box::new(LabelDummySwitcher::default()))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::LabelSideSelector) => {
            Some(Box::new(LabelSideSelector))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::LabelDummyRemover) => {
            Some(Box::new(LabelDummyRemover))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::EndLabelSorter) => {
            Some(Box::new(EndLabelSorter))
        }
        ProcessorKind::Intermediate(IntermediateProcessorStrategy::EndLabelPostprocessor) => {
            Some(Box::new(EndLabelPostprocessor))
        }
        ProcessorKind::Phase(PhaseKind::LayerSweepCrossingMinimizer(cross_min_type)) => {
            Some(Box::new(LayerSweepCrossingMinimizer::new(cross_min_type)))
        }
        ProcessorKind::Phase(PhaseKind::GreedyCycleBreaker) => {
            Some(Box::new(GreedyCycleBreaker::new()))
        }
        ProcessorKind::Phase(PhaseKind::NetworkSimplexLayerer) => {
            Some(Box::new(NetworkSimplexLayerer::new()))
        }
        ProcessorKind::Phase(PhaseKind::NetworkSimplexPlacer) => {
            Some(Box::new(NetworkSimplexPlacer::new()))
        }
        ProcessorKind::Phase(PhaseKind::BkNodePlacer) => Some(Box::new(BKNodePlacer::new())),
        ProcessorKind::Phase(PhaseKind::OrthogonalEdgeRouter) => {
            Some(Box::new(OrthogonalEdgeRouter))
        }
        ProcessorKind::Intermediate(
            IntermediateProcessorStrategy::LayerSizeAndGraphHeightCalculator,
        ) => Some(Box::new(LayerSizeAndGraphHeightCalculator)),
        _ => None,
    }
}

/// `ElkLayered`.
#[derive(Debug, Default)]
pub struct ElkLayered {
    graph_configurator: GraphConfigurator,
    components_processor: ComponentsProcessor,
}

impl ElkLayered {
    pub fn new() -> Self {
        ElkLayered {
            graph_configurator: GraphConfigurator::new(),
            components_processor: ComponentsProcessor::new(),
        }
    }

    /// `doLayout(lgraph, monitor)`: configures the graph, lays out each connected component and
    /// puts the components together.
    pub fn do_layout(
        &mut self,
        g: &mut LGraphArena,
        elk: &ElkGraph,
        lgraph: GraphId,
        observer: &mut dyn LayoutObserver,
    ) -> Result<(), ElkError> {
        self.graph_configurator
            .prepare_graph_for_layout(g, lgraph)?;

        let mut components = self.components_processor.split(g, lgraph)?;

        // The processor objects of the assembled list: every component's list is that list.
        let algorithm = g[lgraph]
            .props
            .get_opt(InternalProperties::PROCESSORS)
            .expect("processors assembled");
        let mut processors: Vec<Option<Box<dyn ILayoutProcessor>>> =
            algorithm.iter().map(|_| None).collect();

        for &comp in &components {
            layout(g, elk, comp, &mut processors, observer)?;
        }
        self.components_processor
            .combine(g, &mut components, lgraph);

        resize_graph(g, lgraph)?;
        Ok(())
    }
}

/// `layout(lgraph, monitor)`: runs the component's processors, then moves every node out of the
/// layers.
fn layout(
    g: &mut LGraphArena,
    elk: &ElkGraph,
    lgraph: GraphId,
    processors: &mut [Option<Box<dyn ILayoutProcessor>>],
    observer: &mut dyn LayoutObserver,
) -> Result<(), ElkError> {
    let algorithm = g[lgraph]
        .props
        .get_opt(InternalProperties::PROCESSORS)
        .expect("processors assembled");

    observer.trace(-1, None, g, elk, lgraph);
    for (slot_index, &kind) in algorithm.iter().enumerate() {
        g.begin_trace_slot(slot_index);
        let result = match observer.processor_ready(slot_index, kind, g, elk, lgraph) {
            Some(result) => result,
            None => {
                if processors[slot_index].is_none() {
                    processors[slot_index] = create_processor(kind);
                }
                match processors[slot_index].as_mut() {
                    Some(processor) => processor.process(g, lgraph),
                    None => Err(ElkError::unsupported(format!(
                        "layout processor {} (not ported)",
                        kind.class_name()
                    ))),
                }
            }
        };
        g.end_trace_slot();
        result?;
        observer.trace(slot_index as i32, Some(kind), g, elk, lgraph);
    }

    for layer in g[lgraph].layers.clone() {
        let nodes = std::mem::take(&mut g[layer].nodes);
        g[lgraph].layerless_nodes.extend(nodes);
    }
    for node in g[lgraph].layerless_nodes.clone() {
        g.node_set_layer(node, None);
    }
    g[lgraph].layers.clear();
    Ok(())
}

/// `resizeGraph(lgraph)`: applies the graph's minimum size, if it has one.
fn resize_graph(g: &mut LGraphArena, lgraph: GraphId) -> Result<(), ElkError> {
    let size_constraint = g[lgraph].props.get(LayeredOptions::NODE_SIZE_CONSTRAINTS);
    let size_options = g[lgraph].props.get(LayeredOptions::NODE_SIZE_OPTIONS);

    let calculated_size = g.actual_size(lgraph);
    let mut adjusted_size = calculated_size;

    if size_constraint.contains(SizeConstraint::MinimumSize) {
        let min_size = g[lgraph].props.get_mut(LayeredOptions::NODE_SIZE_MINIMUM);
        if size_options.contains(SizeOptions::DefaultMinimumSize) {
            if min_size.x <= 0.0 {
                min_size.x = elk_util::DEFAULT_MIN_WIDTH;
            }
            if min_size.y <= 0.0 {
                min_size.y = elk_util::DEFAULT_MIN_HEIGHT;
            }
        }
        let min_size = *min_size;
        adjusted_size.x = math::max(calculated_size.x, min_size.x);
        adjusted_size.y = math::max(calculated_size.y, min_size.y);
    }

    if !g[lgraph]
        .props
        .get(LayeredOptions::NODE_SIZE_FIXED_GRAPH_SIZE)
    {
        resize_graph_no_really_i_mean_it(g, lgraph, calculated_size, adjusted_size);
    }
    Ok(())
}

/// `resizeGraphNoReallyIMeanIt(lgraph, oldSize, newSize)`.
fn resize_graph_no_really_i_mean_it(
    g: &mut LGraphArena,
    lgraph: GraphId,
    old_size: KVector,
    new_size: KVector,
) {
    let content_alignment = g[lgraph].props.get(LayeredOptions::CONTENT_ALIGNMENT);

    if new_size.x > old_size.x {
        if content_alignment.contains(ContentAlignment::HCenter) {
            g[lgraph].offset.x += (new_size.x - old_size.x) / 2.0 /* 2f */;
        } else if content_alignment.contains(ContentAlignment::HRight) {
            g[lgraph].offset.x += new_size.x - old_size.x;
        }
    }

    if new_size.y > old_size.y {
        if content_alignment.contains(ContentAlignment::VCenter) {
            g[lgraph].offset.y += (new_size.y - old_size.y) / 2.0 /* 2f */;
        } else if content_alignment.contains(ContentAlignment::VBottom) {
            g[lgraph].offset.y += new_size.y - old_size.y;
        }
    }

    if g[lgraph]
        .props
        .get(InternalProperties::GRAPH_PROPERTIES)
        .contains(GraphProperties::ExternalPorts)
        && (new_size.x > old_size.x || new_size.y > old_size.y)
    {
        for node in g[lgraph].layerless_nodes.clone() {
            if g[node].node_type == NodeType::ExternalPort {
                let ext_port_side = g[node].props.get(InternalProperties::EXT_PORT_SIDE);
                if ext_port_side == PortSide::East {
                    g[node].pos.x += new_size.x - old_size.x;
                } else if ext_port_side == PortSide::South {
                    g[node].pos.y += new_size.y - old_size.y;
                }
            }
        }
    }

    let l_padding = g[lgraph].padding;
    g[lgraph].size.x = new_size.x - l_padding.left - l_padding.right;
    g[lgraph].size.y = new_size.y - l_padding.top - l_padding.bottom;
}
