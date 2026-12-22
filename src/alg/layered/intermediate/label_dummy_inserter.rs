// Copyright (c) 2012, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// LabelDummyInserter.java. Changes: functions on the arena; a node's outgoing edges are copied
// before the loop (splitting an edge changes only the target's lists, never the source port's
// outgoing edges); the represented labels are collected and then stored on the dummy, which no
// one reads in between; the label iterator removal is an index loop.

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, LabelId, NodeId, NodeType, Origin};
use crate::alg::layered::intermediate::long_edge_splitter;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::core::options::port_constraints::PortConstraints;
use crate::error::ElkError;
use crate::java::lang::math;

/// `LabelDummyInserter`: puts a label dummy node into every edge with center labels, which
/// takes the labels over.
#[derive(Debug, Default)]
pub struct LabelDummyInserter;

/// `CENTER_LABEL`: whether a label is placed at the center of its edge.
fn is_center_label(g: &LGraphArena, label: LabelId) -> bool {
    g[label].props.get(LayeredOptions::EDGE_LABELS_PLACEMENT) == EdgeLabelPlacement::Center
}

impl ILayoutProcessor for LabelDummyInserter {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // We cannot add the nodes to the graph while we're iterating over it, so remember the
        // dummy nodes we create
        let mut new_dummy_nodes: Vec<NodeId> = Vec::new();

        let edge_label_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_EDGE_LABEL);
        let label_label_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_LABEL_LABEL);
        let layout_direction = g[layered_graph].props.get(LayeredOptions::DIRECTION);

        for node in g[layered_graph].layerless_nodes.clone() {
            for edge in g.node_outgoing_edges(node) {
                if edge_needs_to_be_processed(g, edge) {
                    let thickness = retrieve_thickness(g, edge);

                    // Create dummy node and remember represented labels (to be filled below)
                    let mut represented_labels: Vec<LabelId> =
                        Vec::with_capacity(g[edge].labels.len());
                    let dummy_node = create_label_dummy(g, layered_graph, edge, thickness);
                    new_dummy_nodes.push(dummy_node);

                    // Determine the size of the dummy node and move labels over to it
                    let mut i = 0;
                    while i < g[edge].labels.len() {
                        let label = g[edge].labels[i];

                        if g[label].props.get(LayeredOptions::EDGE_LABELS_PLACEMENT)
                            == EdgeLabelPlacement::Center
                        {
                            let label_size = g[label].size;
                            let dummy_size = &mut g[dummy_node].size;
                            // The way we stack labels depends on the layout direction
                            if layout_direction.is_vertical() {
                                dummy_size.x += label_size.x + label_label_spacing;
                                dummy_size.y = math::max(dummy_size.y, label_size.y);
                            } else {
                                dummy_size.x = math::max(dummy_size.x, label_size.x);
                                dummy_size.y += label_size.y + label_label_spacing;
                            }

                            // Move the label over to the dummy node's REPRESENTED_LABELS property
                            represented_labels.push(label);
                            g[edge].labels.remove(i);
                        } else {
                            i += 1;
                        }
                    }

                    // The dummy node now contains a superfluous label-label spacing and does not
                    // include the edge-label spacing yet
                    let dummy_size = &mut g[dummy_node].size;
                    if layout_direction.is_vertical() {
                        dummy_size.x -= label_label_spacing;
                        dummy_size.y += edge_label_spacing + thickness;
                    } else {
                        dummy_size.y += edge_label_spacing - label_label_spacing + thickness;
                    }
                    g[dummy_node]
                        .props
                        .set(InternalProperties::REPRESENTED_LABELS, represented_labels);
                }
            }
        }

        // Add created dummies to graph
        g[layered_graph].layerless_nodes.extend(new_dummy_nodes);
        Ok(())
    }
}

/// `edgeNeedsToBeProcessed(edge)`: not a self loop, and with a center label.
fn edge_needs_to_be_processed(g: &LGraphArena, edge: EdgeId) -> bool {
    let source = g[g[edge].source.expect("a source")].owner;
    let target = g[g[edge].target.expect("a target")].owner;
    source != target && g[edge].labels.iter().any(|&l| is_center_label(g, l))
}

/// `retrieveThickness(edge)`: the edge's thickness, set to 0 where it is negative.
fn retrieve_thickness(g: &mut LGraphArena, edge: EdgeId) -> f64 {
    let mut thickness = g[edge].props.get(LayeredOptions::EDGE_THICKNESS);
    if thickness < 0.0 {
        thickness = 0.0;
        g[edge].props.set(LayeredOptions::EDGE_THICKNESS, thickness);
    }
    thickness
}

/// `createLabelDummy(layeredGraph, edge, thickness, representedLabels)`: the label dummy node,
/// with the edge split at it. `REPRESENTED_LABELS` is set by the caller once filled.
fn create_label_dummy(
    g: &mut LGraphArena,
    layered_graph: GraphId,
    edge: EdgeId,
    thickness: f64,
) -> NodeId {
    let dummy_node = g.new_node(layered_graph);
    g[dummy_node].node_type = NodeType::Label;

    let source = g[edge].source;
    let target = g[edge].target;
    let props = &mut g[dummy_node].props;
    props.set(InternalProperties::ORIGIN, Origin::LEdge(edge));
    props.set(LayeredOptions::PORT_CONSTRAINTS, PortConstraints::FixedPos);
    props.set_opt(InternalProperties::LONG_EDGE_SOURCE, source);
    props.set_opt(InternalProperties::LONG_EDGE_TARGET, target);

    // Actually split the edge
    long_edge_splitter::split_edge(g, edge, dummy_node);

    // Place ports at the edge's center
    let port_pos = (thickness / 2.0).floor();
    for port in g[dummy_node].ports.clone() {
        g[port].pos.y = port_pos;
    }

    dummy_node
}
