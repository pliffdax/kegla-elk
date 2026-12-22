// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// LongEdgeSplitter.java. Changes: functions on the arena; the progress monitor is left out;
// the loops over a layer's nodes, a node's ports and a port's outgoing edges read the lists by
// index, as Java's iterators see them: splitting an edge adds a node only to the next layer,
// ports only to that node, and an edge only to the new node's port, so none of the lists being
// iterated changes.

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, LayerId, NodeId, NodeType, Origin};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;

/// `LongEdgeSplitter`: splits every edge that spans more than one layer with a long edge dummy
/// node in each layer in between, so that every edge connects consecutive layers.
#[derive(Debug, Default)]
pub struct LongEdgeSplitter;

impl ILayoutProcessor for LongEdgeSplitter {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        if g[layered_graph].layers.len() <= 2 {
            return Ok(());
        }

        // Iterate through the layers
        let layer_count = g[layered_graph].layers.len();
        let mut next_layer = g[layered_graph].layers[0];
        for next_index in 1..layer_count {
            let layer = next_layer;
            next_layer = g[layered_graph].layers[next_index];

            // Iterate through the nodes
            let mut n = 0;
            while n < g[layer].nodes.len() {
                let node = g[layer].nodes[n];
                // Iterate through the outgoing edges
                let mut p = 0;
                while p < g[node].ports.len() {
                    let port = g[node].ports[p];
                    // Iterate through the edges
                    let mut e = 0;
                    while e < g[port].outgoing_edges.len() {
                        let edge = g[port].outgoing_edges[e];
                        let target_port = g[edge].target.expect("a target");
                        let target_layer = g[g[target_port].owner.expect("a node")].layer;

                        // If the edge doesn't go to the current or next layer, split it
                        if target_layer != Some(layer) && target_layer != Some(next_layer) {
                            // Split the edge
                            let dummy = create_dummy_node(g, layered_graph, next_layer, edge);
                            split_edge(g, edge, dummy);
                        }
                        e += 1;
                    }
                    p += 1;
                }
                n += 1;
            }
        }
        Ok(())
    }
}

/// `createDummyNode(layeredGraph, targetLayer, edgeToSplit)`: a long edge dummy node in the
/// target layer, whose origin is the edge it will split.
fn create_dummy_node(
    g: &mut LGraphArena,
    layered_graph: GraphId,
    target_layer: LayerId,
    edge_to_split: EdgeId,
) -> NodeId {
    let dummy_node = g.new_node(layered_graph);

    g[dummy_node].node_type = NodeType::LongEdge;
    g[dummy_node]
        .props
        .set(InternalProperties::ORIGIN, Origin::LEdge(edge_to_split));
    g[dummy_node]
        .props
        .set(LayeredOptions::PORT_CONSTRAINTS, PortConstraints::FixedPos);
    g.node_set_layer(dummy_node, Some(target_layer));

    dummy_node
}

/// `splitEdge(edge, dummyNode)`: splits the edge at the dummy node, which gets an input port on
/// the west and an output port on the east; the edge now ends at the input port and a new edge
/// from the output port takes over the old target and the head labels. Returns the new edge.
pub fn split_edge(g: &mut LGraphArena, edge: EdgeId, dummy_node: NodeId) -> EdgeId {
    let old_edge_target = g[edge].target;

    // Set thickness of the edge
    let mut thickness = g[edge].props.get(LayeredOptions::EDGE_THICKNESS);
    if thickness < 0.0 {
        thickness = 0.0;
        g[edge].props.set(LayeredOptions::EDGE_THICKNESS, thickness);
    }
    g[dummy_node].size.y = thickness;
    let port_pos = (thickness / 2.0).floor();

    // Create dummy input and output ports
    let dummy_input = g.new_port();
    g.port_set_side(dummy_input, PortSide::West);
    g.port_set_node(dummy_input, Some(dummy_node));
    g[dummy_input].pos.y = port_pos;

    let dummy_output = g.new_port();
    g.port_set_side(dummy_output, PortSide::East);
    g.port_set_node(dummy_output, Some(dummy_node));
    g[dummy_output].pos.y = port_pos;

    g.edge_set_target(edge, Some(dummy_input));

    // Create a dummy edge
    let dummy_edge = g.new_edge();
    let edge_props = g[edge].props.clone();
    g[dummy_edge].props.copy_properties(&edge_props);
    g[dummy_edge]
        .props
        .set_opt(LayeredOptions::JUNCTION_POINTS, None);
    g.edge_set_source(dummy_edge, Some(dummy_output));
    g.edge_set_target(dummy_edge, old_edge_target);

    set_dummy_node_properties(g, dummy_node, edge, dummy_edge);
    move_head_labels(g, edge, dummy_edge);

    dummy_edge
}

/// `setDummyNodeProperties(dummyNode, inEdge, outEdge)`: the long edge's source and target
/// ports, and whether it has label dummies.
fn set_dummy_node_properties(
    g: &mut LGraphArena,
    dummy_node: NodeId,
    in_edge: EdgeId,
    out_edge: EdgeId,
) {
    let in_edge_source_node = g[g[in_edge].source.expect("a source")]
        .owner
        .expect("a node");
    let out_edge_target_node = g[g[out_edge].target.expect("a target")]
        .owner
        .expect("a node");

    if g[in_edge_source_node].node_type == NodeType::LongEdge {
        // The incoming edge originates from a long edge dummy node, so we can just copy its
        // properties
        let source = g[in_edge_source_node]
            .props
            .get_opt(InternalProperties::LONG_EDGE_SOURCE);
        let target = g[in_edge_source_node]
            .props
            .get_opt(InternalProperties::LONG_EDGE_TARGET);
        let has_label_dummies = g[in_edge_source_node]
            .props
            .get(InternalProperties::LONG_EDGE_HAS_LABEL_DUMMIES);
        let props = &mut g[dummy_node].props;
        props.set_opt(InternalProperties::LONG_EDGE_SOURCE, source);
        props.set_opt(InternalProperties::LONG_EDGE_TARGET, target);
        props.set(
            InternalProperties::LONG_EDGE_HAS_LABEL_DUMMIES,
            has_label_dummies,
        );
    } else if g[in_edge_source_node].node_type == NodeType::Label {
        // The incoming edge originates from a label dummy node, so we can just copy its
        // properties
        let source = g[in_edge_source_node]
            .props
            .get_opt(InternalProperties::LONG_EDGE_SOURCE);
        let target = g[in_edge_source_node]
            .props
            .get_opt(InternalProperties::LONG_EDGE_TARGET);
        let props = &mut g[dummy_node].props;
        props.set_opt(InternalProperties::LONG_EDGE_SOURCE, source);
        props.set_opt(InternalProperties::LONG_EDGE_TARGET, target);
        props.set(InternalProperties::LONG_EDGE_HAS_LABEL_DUMMIES, true);
    } else if g[out_edge_target_node].node_type == NodeType::Label {
        // The outgoing edge points to a label dummy node, so we can just copy its properties
        let source = g[out_edge_target_node]
            .props
            .get_opt(InternalProperties::LONG_EDGE_SOURCE);
        let target = g[out_edge_target_node]
            .props
            .get_opt(InternalProperties::LONG_EDGE_TARGET);
        let props = &mut g[dummy_node].props;
        props.set_opt(InternalProperties::LONG_EDGE_SOURCE, source);
        props.set_opt(InternalProperties::LONG_EDGE_TARGET, target);
        props.set(InternalProperties::LONG_EDGE_HAS_LABEL_DUMMIES, true);
    } else {
        // The source is the input edge's source port, the target is the output edge's target
        // port. Also, the long edge doesn't seem to have label dummy nodes
        let source = g[in_edge].source;
        let target = g[out_edge].target;
        let props = &mut g[dummy_node].props;
        props.set_opt(InternalProperties::LONG_EDGE_SOURCE, source);
        props.set_opt(InternalProperties::LONG_EDGE_TARGET, target);
    }
}

/// `moveHeadLabels(oldEdge, newEdge)`: moves the head labels of the old edge to the new one.
fn move_head_labels(g: &mut LGraphArena, old_edge: EdgeId, new_edge: EdgeId) {
    let mut i = 0;
    while i < g[old_edge].labels.len() {
        let label = g[old_edge].labels[i];
        let label_placement = g[label].props.get(LayeredOptions::EDGE_LABELS_PLACEMENT);

        if label_placement == EdgeLabelPlacement::Head {
            g[old_edge].labels.remove(i);
            g[new_edge].labels.push(label);

            if !g[label].props.has(InternalProperties::END_LABEL_EDGE) {
                g[label]
                    .props
                    .set(InternalProperties::END_LABEL_EDGE, old_edge);
            }
        } else {
            i += 1;
        }
    }
}
