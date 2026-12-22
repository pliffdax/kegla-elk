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
// LayerConstraintPostprocessor.java. Changes: functions on the arena; the progress monitor is
// left out; the layer iterator's removal of empty layers is a retain; the
// UnsupportedConfigurationException for a FIRST node with an incoming edge (or a LAST node with
// an outgoing one) is an unsupported error, because its message needs the node's designation,
// which needs the ELK graph a processor does not get (as in LayerConstraintPreprocessor). No
// option the port accepts sets a layer constraint other than through
// LayerConstraintPreprocessor's FIRST_SEPARATE and LAST_SEPARATE nodes, of which FlowCraft
// makes none.

use crate::alg::layered::graph::{GraphId, LGraphArena, LayerId, NodeId, NodeType};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layer_constraint::LayerConstraint;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;

/// `LayerConstraintPostprocessor`: moves nodes with layer constraints to the appropriate layers
/// and restores the nodes `LayerConstraintPreprocessor` hid.
#[derive(Debug, Default)]
pub struct LayerConstraintPostprocessor;

impl ILayoutProcessor for LayerConstraintPostprocessor {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // If the list of layers is non-empty, we may have FIRST and LAST nodes to move around
        if !g[layered_graph].layers.is_empty() {
            // Retrieve the current first and last layers
            let layers = &g[layered_graph].layers;
            let first_layer = layers[0];
            let last_layer = layers[layers.len() - 1];

            // We may also need label dummy layers between the very first / last layers and the
            // first / last layers
            let first_label_layer = g.new_layer(layered_graph);
            let last_label_layer = g.new_layer(layered_graph);

            // Move our nodes!
            move_first_and_last_nodes(
                g,
                layered_graph,
                first_layer,
                last_layer,
                first_label_layer,
                last_label_layer,
            )?;

            // Add non-empty label layers
            if !g[first_label_layer].nodes.is_empty() {
                g[layered_graph].layers.insert(0, first_label_layer);
            }

            if !g[last_label_layer].nodes.is_empty() {
                g[layered_graph].layers.push(last_label_layer);
            }
        }

        // Restore hidden FIRST_SEPARATE and LAST_SEPARATE nodes, if any
        if g[layered_graph].props.has(InternalProperties::HIDDEN_NODES) {
            // Create the new first and last layers, in case they will be needed
            let first_separate_layer = g.new_layer(layered_graph);
            let last_separate_layer = g.new_layer(layered_graph);

            // Restore our nodes
            restore_hidden_nodes(g, layered_graph, first_separate_layer, last_separate_layer);

            // Add non-empty separate layers
            if !g[first_separate_layer].nodes.is_empty() {
                g[layered_graph].layers.insert(0, first_separate_layer);
            }

            if !g[last_separate_layer].nodes.is_empty() {
                g[layered_graph].layers.push(last_separate_layer);
            }
        }
        Ok(())
    }
}

/// `moveFirstAndLastNodes(...)`: moves `FIRST` and `LAST` nodes to their layers and removes the
/// layers that have become empty.
fn move_first_and_last_nodes(
    g: &mut LGraphArena,
    layered_graph: GraphId,
    first_layer: LayerId,
    last_layer: LayerId,
    first_label_layer: LayerId,
    last_label_layer: LayerId,
) -> Result<(), ElkError> {
    // We'll start by moving FIRST and LAST nodes (as well as connected label dummies) to their
    // proper layers
    for layer in g[layered_graph].layers.clone() {
        // Iterate through a node array to avoid ConcurrentModificationExceptions
        let nodes: Vec<NodeId> = g[layer].nodes.clone();

        for node in nodes {
            match g[node].props.get(LayeredOptions::LAYERING_LAYER_CONSTRAINT) {
                LayerConstraint::First => {
                    throw_up_unless_no_incoming_edges(g, node)?;
                    g.node_set_layer(node, Some(first_layer));
                    move_labels_to_label_layer(g, node, true, first_label_layer);
                }
                LayerConstraint::Last => {
                    throw_up_unless_no_outgoing_edges(g, node)?;
                    g.node_set_layer(node, Some(last_layer));
                    move_labels_to_label_layer(g, node, false, last_label_layer);
                }
                _ => {}
            }
        }
    }

    // All the movement can cause layers to be empty. Instead of going to great lengths trying to
    // prevent that in the code above, we simply iterate over all layers and remove the empty ones
    let mut layers = std::mem::take(&mut g[layered_graph].layers);
    layers.retain(|&l| !g[l].nodes.is_empty());
    g[layered_graph].layers = layers;
    Ok(())
}

/// `moveLabelsToLabelLayer(node, incoming, labelLayer)`: moves the label dummies on the node's
/// incoming (or outgoing) edges to the label layer.
fn move_labels_to_label_layer(
    g: &mut LGraphArena,
    node: NodeId,
    incoming: bool,
    label_layer: LayerId,
) {
    let edges = if incoming {
        g.node_incoming_edges(node)
    } else {
        g.node_outgoing_edges(node)
    };
    for edge in edges {
        let end = if incoming {
            g[edge].source
        } else {
            g[edge].target
        };
        let possible_lable_dummy = g[end.expect("an edge end")].owner.expect("a node");

        if g[possible_lable_dummy].node_type == NodeType::Label {
            g.node_set_layer(possible_lable_dummy, Some(label_layer));
        }
    }
}

/// `restoreHiddenNodes(...)`: puts the hidden nodes into the separate layers and reconnects
/// their edges.
fn restore_hidden_nodes(
    g: &mut LGraphArena,
    layered_graph: GraphId,
    first_separate_layer: LayerId,
    last_separate_layer: LayerId,
) {
    let hidden_nodes = g[layered_graph]
        .props
        .get_opt(InternalProperties::HIDDEN_NODES)
        .expect("hidden nodes");
    for hidden_node in hidden_nodes {
        // Add the node to the appropriate layer
        match g[hidden_node]
            .props
            .get(LayeredOptions::LAYERING_LAYER_CONSTRAINT)
        {
            LayerConstraint::FirstSeparate => {
                g.node_set_layer(hidden_node, Some(first_separate_layer));
            }
            LayerConstraint::LastSeparate => {
                g.node_set_layer(hidden_node, Some(last_separate_layer));
            }
            _ => {
                // Only *_SEPARATE nodes should be in the list
            }
        }

        // Restore the node's edges
        for hidden_edge in g.node_connected_edges(hidden_node) {
            // A hidden node will usually be incident only to edges that were hidden together with
            // the node. There is one exception, though: if an edge connects two hidden nodes, only
            // one will have been responsible for hiding it. Thus, we may find an edge here that is
            // already restored!
            if g[hidden_edge].source.is_some() && g[hidden_edge].target.is_some() {
                continue;
            }

            // One end point is the hidden node, the other is null
            let is_outgoing = g[hidden_edge].target.is_none();

            let original_opposite_port = g[hidden_edge]
                .props
                .get_opt(InternalProperties::ORIGINAL_OPPOSITE_PORT);
            if is_outgoing {
                g.edge_set_target(hidden_edge, original_opposite_port);
            } else {
                g.edge_set_source(hidden_edge, original_opposite_port);
            }
        }
    }
}

/// `throwUpUnlessNoIncomingEdges(node)`.
fn throw_up_unless_no_incoming_edges(g: &LGraphArena, node: NodeId) -> Result<(), ElkError> {
    for incoming in g.node_incoming_edges(node) {
        let source = g[g[incoming].source.expect("a source")]
            .owner
            .expect("a node");
        if g[source].node_type != NodeType::Label {
            return Err(ElkError::unsupported(
                "a FIRST node with an incoming edge that does not come from a label dummy \
                 (UnsupportedConfigurationException naming the node)",
            ));
        }
    }
    Ok(())
}

/// `throwUpUnlessNoOutgoingEdges(node)`.
fn throw_up_unless_no_outgoing_edges(g: &LGraphArena, node: NodeId) -> Result<(), ElkError> {
    for outgoing in g.node_outgoing_edges(node) {
        let target = g[g[outgoing].target.expect("a target")]
            .owner
            .expect("a node");
        if g[target].node_type != NodeType::Label {
            return Err(ElkError::unsupported(
                "a LAST node with an outgoing edge that does not go to a label dummy \
                 (UnsupportedConfigurationException naming the node)",
            ));
        }
    }
    Ok(())
}
