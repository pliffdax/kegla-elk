// Copyright (c) 2010, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// EdgeAndLayerConstraintEdgeReverser.java. Changes: functions on the arena; the assertions of
// canReverseOutgoingEdge and canReverseIncomingEdge are left out (Java runs without -ea, GWT
// drops them).

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::edge_constraint::EdgeConstraint;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layer_constraint::LayerConstraint;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::port_type::PortType;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;

/// `EdgeAndLayerConstraintEdgeReverser`: makes nodes with layer constraints have only incoming or
/// only outgoing edges, and reverses the edges of nodes whose fixed ports are all reversed.
#[derive(Debug, Default)]
pub struct EdgeAndLayerConstraintEdgeReverser;

impl ILayoutProcessor for EdgeAndLayerConstraintEdgeReverser {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // Apply edge reversal to all FIRST and FIRST_SEPARATE as well as LAST and LAST_SEPARATE
        // nodes
        let remaining_nodes = handle_outer_nodes(g, layered_graph);

        // Apply edge reversal to remaining nodes
        handle_inner_nodes(g, layered_graph, &remaining_nodes);
        Ok(())
    }
}

/// The edge constraint a layer constraint implies (`null` for none).
fn edge_constraint_for(layer_constraint: LayerConstraint) -> Option<EdgeConstraint> {
    match layer_constraint {
        LayerConstraint::First | LayerConstraint::FirstSeparate => {
            Some(EdgeConstraint::OutgoingOnly)
        }
        LayerConstraint::Last | LayerConstraint::LastSeparate => Some(EdgeConstraint::IncomingOnly),
        LayerConstraint::None => None,
    }
}

/// Applies an edge constraint: sets `EDGE_CONSTRAINT` (to `OUTGOING_ONLY` in either case, as the
/// Java does) and reverses the edges that contradict it.
fn apply_edge_constraint(
    g: &mut LGraphArena,
    layered_graph: GraphId,
    node: NodeId,
    layer_constraint: LayerConstraint,
    edge_constraint: EdgeConstraint,
) {
    // Set the edge constraint on the node
    g[node].props.set(
        InternalProperties::EDGE_CONSTRAINT,
        EdgeConstraint::OutgoingOnly,
    );

    if edge_constraint == EdgeConstraint::IncomingOnly {
        reverse_edges(g, layered_graph, node, layer_constraint, PortType::Input);
    } else if edge_constraint == EdgeConstraint::OutgoingOnly {
        reverse_edges(g, layered_graph, node, layer_constraint, PortType::Output);
    }
}

/// `handleOuterNodes(layeredGraph)`: returns the nodes that are not outer nodes.
fn handle_outer_nodes(g: &mut LGraphArena, layered_graph: GraphId) -> Vec<NodeId> {
    let mut remaining_nodes = Vec::with_capacity(g[layered_graph].layerless_nodes.len());
    for node in g[layered_graph].layerless_nodes.clone() {
        // Check if there is a layer constraint
        let layer_constraint = g[node].props.get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);
        match edge_constraint_for(layer_constraint) {
            Some(edge_constraint) => {
                apply_edge_constraint(g, layered_graph, node, layer_constraint, edge_constraint);
            }
            None => {
                // Remember this node for the next loop
                remaining_nodes.push(node);
            }
        }
    }
    remaining_nodes
}

/// `handleInnerNodes(layeredGraph, remainingNodes)`.
fn handle_inner_nodes(g: &mut LGraphArena, layered_graph: GraphId, remaining_nodes: &[NodeId]) {
    // Iterate over the remaining nodes
    for &node in remaining_nodes {
        // Check if there is a layer constraint
        let layer_constraint = g[node].props.get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);
        match edge_constraint_for(layer_constraint) {
            Some(edge_constraint) => {
                apply_edge_constraint(g, layered_graph, node, layer_constraint, edge_constraint);
            }
            None => {
                // If the port sides are fixed, but all ports are reversed, that probably means
                // that we have a feedback node; we then reverse all connected edges. Only if none
                // of the connected nodes have layer constraints set.
                if g[node]
                    .props
                    .get(LayeredOptions::PORT_CONSTRAINTS)
                    .is_side_fixed()
                    && !g[node].ports.is_empty()
                {
                    let mut all_ports_reversed = true;

                    for &port in &g[node].ports {
                        // A non-reversed eastern port has more outgoing than incoming edges (net
                        // flow <= 0). A non-reversed western port has more incoming than outgoing
                        // edges (net flow >= 0).
                        let side = g[port].side;
                        let net_flow = g.port_net_flow(port);
                        if !(side == PortSide::East && net_flow > 0
                            || side == PortSide::West && net_flow < 0)
                        {
                            all_ports_reversed = false;
                            break;
                        }

                        // no LAST or LAST_SEPARATE allowed for the target of outgoing edges
                        for &e in &g[port].outgoing_edges {
                            let target = g[g[e].target.expect("a target")].owner.expect("a node");
                            let lc = g[target]
                                .props
                                .get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);
                            if lc == LayerConstraint::Last || lc == LayerConstraint::LastSeparate {
                                all_ports_reversed = false;
                                break;
                            }
                        }
                        // no FIRST or FIRST_SEPARATE allowed for the source of incoming edgs
                        for &e in &g[port].incoming_edges {
                            let source = g[g[e].source.expect("a source")].owner.expect("a node");
                            let lc = g[source]
                                .props
                                .get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);
                            if lc == LayerConstraint::First || lc == LayerConstraint::FirstSeparate
                            {
                                all_ports_reversed = false;
                                break;
                            }
                        }
                    }

                    if all_ports_reversed {
                        // Reverse all kinds of edges
                        reverse_edges(
                            g,
                            layered_graph,
                            node,
                            layer_constraint,
                            PortType::Undefined,
                        );
                    }
                }
            }
        }
    }
}

/// `reverseEdges(layeredGraph, node, nodeLayerConstraint, targetPortType)`: reverses the
/// node's outgoing edges (for `INPUT`), incoming edges (for `OUTPUT`) or both (`UNDEFINED`),
/// where allowed.
fn reverse_edges(
    g: &mut LGraphArena,
    layered_graph: GraphId,
    node: NodeId,
    node_layer_constraint: LayerConstraint,
    target_port_type: PortType,
) {
    // Iterate through the node's edges and reverse them, if necessary
    for port in g[node].ports.clone() {
        // Only incoming edges
        if target_port_type == PortType::Input || target_port_type == PortType::Undefined {
            let outgoing = g[port].outgoing_edges.clone();
            for edge in outgoing {
                // Reverse the edge if we're allowed to do so
                if can_reverse_outgoing_edge(g, node_layer_constraint, edge) {
                    g.edge_reverse(edge, layered_graph, true);
                }
            }
        }

        // Only outgoing edges
        if target_port_type == PortType::Output || target_port_type == PortType::Undefined {
            let incoming = g[port].incoming_edges.clone();
            for edge in incoming {
                // Reverse the edge if we're allowed to do so
                if can_reverse_incoming_edge(g, node_layer_constraint, edge) {
                    g.edge_reverse(edge, layered_graph, true);
                }
            }
        }
    }
}

/// `canReverseOutgoingEdge(sourceNodeLayerConstraint, edge)`.
fn can_reverse_outgoing_edge(
    g: &LGraphArena,
    source_node_layer_constraint: LayerConstraint,
    edge: EdgeId,
) -> bool {
    // If the edge is already reversed, we don't want to reverse it again
    if g[edge].props.get(InternalProperties::REVERSED) {
        return false;
    }

    let target_node = g[g[edge].target.expect("a target")].owner.expect("a node");

    // If the node is supposed to be in the LAST layer and is connected to a label dummy, we
    // won't reverse it
    if source_node_layer_constraint == LayerConstraint::Last
        && g[target_node].node_type == NodeType::Label
    {
        return false;
    }

    // If the target is a node in the LAST_SEPARATE layer, we won't reverse it
    let target_layer_constraint = g[target_node]
        .props
        .get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);
    if target_layer_constraint == LayerConstraint::LastSeparate {
        return false;
    }

    true
}

/// `canReverseIncomingEdge(targetNodeLayerConstraint, edge)`.
fn can_reverse_incoming_edge(
    g: &LGraphArena,
    target_node_layer_constraint: LayerConstraint,
    edge: EdgeId,
) -> bool {
    // If the edge is already reversed, we don't want to reverse it again
    if g[edge].props.get(InternalProperties::REVERSED) {
        return false;
    }

    let source_node = g[g[edge].source.expect("a source")].owner.expect("a node");

    // If the node is supposed to be in the FIRST layer and is connected to a label dummy, we
    // won't reverse it
    if target_node_layer_constraint == LayerConstraint::First
        && g[source_node].node_type == NodeType::Label
    {
        return false;
    }

    // If the source is a node in the FIRST_SEPARATE layer, we won't reverse it
    let source_layer_constraint = g[source_node]
        .props
        .get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);
    if source_layer_constraint == LayerConstraint::FirstSeparate {
        return false;
    }

    true
}
