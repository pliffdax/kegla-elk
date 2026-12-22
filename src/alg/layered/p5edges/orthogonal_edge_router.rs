// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p5edges/
// OrthogonalEdgeRouter.java. Changes: a unit struct; the configurations of additions are
// functions that build them; the progress monitor is left out; the layer list iterator is an
// index; `float xpos` is an f64, since GWT computes a float as a JavaScript number (never rounded
// to single precision).

use crate::alg::layered::graph::l_graph_util;
use crate::alg::layered::graph::{GraphId, LGraphArena, LayerId, NodeId};
use crate::alg::layered::intermediate::intermediate_processor_strategy::IntermediateProcessorStrategy as S;
use crate::alg::layered::layered_phases::LayeredPhases as P;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::p5edges::orthogonal::direction::routing_direction::RoutingDirection;
use crate::alg::layered::p5edges::orthogonal::orthogonal_routing_generator::OrthogonalRoutingGenerator;
use crate::alg::layered::p5edges::polyline_edge_router::pred_external_west_or_east_port;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::alg::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::error::ElkError;

/// `OrthogonalEdgeRouter`: edge routing with orthogonal bend points between the layers, which
/// also places the layers horizontally.
#[derive(Debug, Default)]
pub struct OrthogonalEdgeRouter;

impl ILayoutProcessor for OrthogonalEdgeRouter {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // Retrieve some generic values
        let node_node_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_NODE_NODE_BETWEEN_LAYERS);
        let edge_edge_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_EDGE_EDGE_BETWEEN_LAYERS);
        let edge_node_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_EDGE_NODE_BETWEEN_LAYERS);

        // Prepare for iteration!
        let mut routing_generator =
            OrthogonalRoutingGenerator::new(RoutingDirection::WestToEast, edge_edge_spacing);
        let mut xpos: f64 = 0.0;
        let layers = g[layered_graph].layers.clone();
        let mut layer_iter = layers.iter().copied();
        let mut left_layer: Option<LayerId> = None;
        let mut right_layer: Option<LayerId>;
        let mut left_layer_nodes: Option<Vec<NodeId>> = None;
        let mut right_layer_nodes: Option<Vec<NodeId>>;

        // Iterate!
        loop {
            // Fetch the next layer, if any
            right_layer = layer_iter.next();
            right_layer_nodes = right_layer.map(|layer| g[layer].nodes.clone());

            // Place the left layer's nodes, if any
            if let Some(left) = left_layer {
                l_graph_util::place_nodes_horizontally(g, left, xpos);
                xpos += g[left].size.x;
            }

            // Route edges between the two layers
            let start_pos = if left_layer.is_none() {
                xpos
            } else {
                xpos + edge_node_spacing
            };
            let slots_count = routing_generator.route_edges(
                g,
                layered_graph,
                left_layer_nodes.as_deref(),
                right_layer_nodes.as_deref(),
                start_pos,
            );

            let is_left_layer_external = match &left_layer_nodes {
                None => true,
                Some(nodes) => nodes
                    .iter()
                    .all(|&node| pred_external_west_or_east_port(g, node)),
            };
            let is_right_layer_external = match &right_layer_nodes {
                None => true,
                Some(nodes) => nodes
                    .iter()
                    .all(|&node| pred_external_west_or_east_port(g, node)),
            };

            if slots_count > 0 {
                // Compute routing area's width
                let mut routing_width = f64::from(slots_count - 1) * edge_edge_spacing;

                if left_layer.is_some() {
                    routing_width += edge_node_spacing;
                }

                if right_layer.is_some() {
                    routing_width += edge_node_spacing;
                }

                // If we are between two layers, make sure their minimal spacing is preserved
                if routing_width < node_node_spacing
                    && !is_left_layer_external
                    && !is_right_layer_external
                {
                    routing_width = node_node_spacing;
                }
                xpos += routing_width;
            } else if !is_left_layer_external && !is_right_layer_external {
                // If all edges are straight, use the usual spacing
                xpos += node_node_spacing;
            }

            left_layer = right_layer;
            left_layer_nodes = right_layer_nodes;

            if right_layer.is_none() {
                break;
            }
        }

        g[layered_graph].size.x = xpos;
        Ok(())
    }
}

fn hyperedge_processing_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P4NodePlacement, S::HyperedgeDummyMerger);
    c
}

fn inverted_port_processing_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P3NodeOrdering, S::InvertedPortProcessor);
    c
}

fn north_south_port_processing_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P3NodeOrdering, S::NorthSouthPortPreprocessor)
        .add_after(P::P5EdgeRouting, S::NorthSouthPortPostprocessor);
    c
}

fn hierarchical_port_processing_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P3NodeOrdering, S::HierarchicalPortConstraintProcessor)
        .add_before(P::P4NodePlacement, S::HierarchicalPortDummySizeProcessor)
        .add_after(P::P5EdgeRouting, S::HierarchicalPortOrthogonalEdgeRouter);
    c
}

fn self_loop_processing_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P1CycleBreaking, S::SelfLoopPreprocessor)
        .add_after(P::P5EdgeRouting, S::SelfLoopPostprocessor)
        .before(P::P4NodePlacement)
        .add(S::SelfLoopPortRestorer)
        .add(S::SelfLoopRouter);
    c
}

fn hypernode_processing_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_after(P::P5EdgeRouting, S::HypernodeProcessor);
    c
}

fn center_edge_label_processing_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P2Layering, S::LabelDummyInserter)
        .add_before(P::P4NodePlacement, S::LabelDummySwitcher)
        .add_before(P::P4NodePlacement, S::LabelSideSelector)
        .add_after(P::P5EdgeRouting, S::LabelDummyRemover);
    c
}

fn end_edge_label_processing_additions() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(P::P4NodePlacement, S::LabelSideSelector)
        .add_before(P::P4NodePlacement, S::EndLabelPreprocessor)
        .add_after(P::P5EdgeRouting, S::EndLabelPostprocessor);
    c
}

/// `getLayoutProcessorConfiguration(graph)`: the additions the graph's properties call for.
pub fn layout_processor_configuration(
    g: &LGraphArena,
    graph: GraphId,
) -> LayoutProcessorConfiguration {
    let graph_properties = g[graph].props.get(InternalProperties::GRAPH_PROPERTIES);
    let mut configuration = LayoutProcessorConfiguration::create();

    if graph_properties.contains(GraphProperties::Hyperedges) {
        configuration.add_all(&hyperedge_processing_additions());
        configuration.add_all(&inverted_port_processing_additions());
    }

    if graph_properties.contains(GraphProperties::NonFreePorts)
        || g[graph].props.get(LayeredOptions::FEEDBACK_EDGES)
    {
        configuration.add_all(&inverted_port_processing_additions());
        if graph_properties.contains(GraphProperties::NorthSouthPorts) {
            configuration.add_all(&north_south_port_processing_additions());
        }
    }

    if graph_properties.contains(GraphProperties::ExternalPorts) {
        configuration.add_all(&hierarchical_port_processing_additions());
    }

    if graph_properties.contains(GraphProperties::SelfLoops) {
        configuration.add_all(&self_loop_processing_additions());
    }

    if graph_properties.contains(GraphProperties::Hypernodes) {
        configuration.add_all(&hypernode_processing_additions());
    }

    if graph_properties.contains(GraphProperties::CenterLabels) {
        configuration.add_all(&center_edge_label_processing_additions());
    }

    if graph_properties.contains(GraphProperties::EndLabels) {
        configuration.add_all(&end_edge_label_processing_additions());
    }

    configuration
}
