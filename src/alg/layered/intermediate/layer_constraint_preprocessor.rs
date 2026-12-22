// Copyright (c) 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// LayerConstraintPreprocessor.java. Changes: functions on the arena; a node's connected edges
// are copied before hiding them (hiding changes only the opposite ports' lists); the
// UnsupportedConfigurationException for a FIRST_SEPARATE node with incoming edges (or a
// LAST_SEPARATE node with outgoing ones) is an unsupported error, because its message needs the
// node's designation, which needs the ELK graph a processor does not get. No option the port
// accepts sets a layer constraint, so only the loop over the nodes runs.

#![allow(non_camel_case_types)]

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeId, NodeType, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layer_constraint::LayerConstraint;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;
use crate::{java_enum, properties};

/// `LayerConstraintPreprocessor`: hides nodes with a `FIRST_SEPARATE` or `LAST_SEPARATE` layer
/// constraint, and their edges, until `LayerConstraintPostprocessor` puts them back.
#[derive(Debug, Default)]
pub struct LayerConstraintPreprocessor;

impl ILayoutProcessor for LayerConstraintPreprocessor {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let mut hidden_nodes: Vec<NodeId> = Vec::new();

        let mut i = 0;
        while i < g[layered_graph].layerless_nodes.len() {
            let l_node = g[layered_graph].layerless_nodes[i];

            if is_relevant_node(g, l_node) {
                hide(g, l_node)?;
                hidden_nodes.push(l_node);
                g[layered_graph].layerless_nodes.remove(i);
            } else {
                i += 1;
            }
        }

        if !hidden_nodes.is_empty() {
            g[layered_graph]
                .props
                .set(InternalProperties::HIDDEN_NODES, hidden_nodes);
        }
        Ok(())
    }
}

/// `isRelevantNode(lNode)`: a `FIRST_SEPARATE` or `LAST_SEPARATE` node.
fn is_relevant_node(g: &LGraphArena, l_node: NodeId) -> bool {
    matches!(
        g[l_node]
            .props
            .get(LayeredOptions::LAYERING_LAYER_CONSTRAINT),
        LayerConstraint::FirstSeparate | LayerConstraint::LastSeparate
    )
}

/// `hide(lNode)`.
fn hide(g: &mut LGraphArena, l_node: NodeId) -> Result<(), ElkError> {
    ensure_no_inacceptable_edges(g, l_node)?;

    for l_edge in g.node_connected_edges(l_node) {
        hide_edge(g, l_node, l_edge);
    }
    Ok(())
}

/// `hide(lNode, lEdge)`: detaches the edge from the opposite port and remembers that port.
fn hide_edge(g: &mut LGraphArena, l_node: NodeId, l_edge: EdgeId) {
    let source = g[l_edge].source.expect("a source");
    let target = g[l_edge].target.expect("a target");
    let is_outgoing = g[source].owner == Some(l_node);
    let opposite_port: PortId = if is_outgoing { target } else { source };

    // Hide the edge and remember its original target or source
    if is_outgoing {
        g.edge_set_target(l_edge, None);
    } else {
        g.edge_set_source(l_edge, None);
    }

    g[l_edge]
        .props
        .set(InternalProperties::ORIGINAL_OPPOSITE_PORT, opposite_port);

    // We may want to control where the other node will end up in the layering...
    let opposite_node = g[opposite_port].owner.expect("a node");
    update_opposite_node_layer_constraints(g, l_node, opposite_node);
}

java_enum! {
    /// `HiddenNodeConnections`: the kinds of hidden nodes a node was connected to.
    pub enum HiddenNodeConnections {
        None = "NONE",
        FirstSeparate = "FIRST_SEPARATE",
        LastSeparate = "LAST_SEPARATE",
        Both = "BOTH",
    }
}

impl HiddenNodeConnections {
    /// `combine(layerConstraint)`.
    fn combine(self, layer_constraint: LayerConstraint) -> HiddenNodeConnections {
        match self {
            HiddenNodeConnections::None => {
                if layer_constraint == LayerConstraint::FirstSeparate {
                    HiddenNodeConnections::FirstSeparate
                } else {
                    HiddenNodeConnections::LastSeparate
                }
            }
            HiddenNodeConnections::FirstSeparate => {
                if layer_constraint == LayerConstraint::FirstSeparate {
                    HiddenNodeConnections::FirstSeparate
                } else {
                    HiddenNodeConnections::Both
                }
            }
            HiddenNodeConnections::LastSeparate => {
                if layer_constraint == LayerConstraint::FirstSeparate {
                    HiddenNodeConnections::Both
                } else {
                    HiddenNodeConnections::LastSeparate
                }
            }
            HiddenNodeConnections::Both => HiddenNodeConnections::Both,
        }
    }
}

properties! {
    HIDDEN_NODE_CONNECTIONS: HiddenNodeConnections => hidden_node_connections = HiddenNodeConnections::None; "separateLayerConnections"
}

/// `updateOppositeNodeLayerConstraints(hiddenNode, oppositeNode)`.
fn update_opposite_node_layer_constraints(
    g: &mut LGraphArena,
    hidden_node: NodeId,
    opposite_node: NodeId,
) {
    // If the node already has a layer constraint, don't bother
    if g[opposite_node]
        .props
        .has(LayeredOptions::LAYERING_LAYER_CONSTRAINT)
    {
        return;
    }

    // Update which kinds of hidden nodes the opposite node is connected to
    let hidden_constraint = g[hidden_node]
        .props
        .get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);
    let connections = g[opposite_node]
        .props
        .get(HIDDEN_NODE_CONNECTIONS)
        .combine(hidden_constraint);
    g[opposite_node]
        .props
        .set(HIDDEN_NODE_CONNECTIONS, connections);

    // If the node is still connected to things, don't bother
    if !g.node_connected_edges(opposite_node).is_empty() {
        return;
    }

    // Our hidden node is the last node the opposite node was connected to. Check if we should add
    // a constraint
    match connections {
        HiddenNodeConnections::FirstSeparate => {
            g[opposite_node].props.set(
                LayeredOptions::LAYERING_LAYER_CONSTRAINT,
                LayerConstraint::First,
            );
        }
        HiddenNodeConnections::LastSeparate => {
            g[opposite_node].props.set(
                LayeredOptions::LAYERING_LAYER_CONSTRAINT,
                LayerConstraint::Last,
            );
        }
        _ => {}
    }
}

/// `ensureNoInacceptableEdges(lNode)`.
fn ensure_no_inacceptable_edges(g: &LGraphArena, l_node: NodeId) -> Result<(), ElkError> {
    let layer_constraint = g[l_node]
        .props
        .get(LayeredOptions::LAYERING_LAYER_CONSTRAINT);

    // Ensure the node only has acceptable incident edges
    if layer_constraint == LayerConstraint::FirstSeparate {
        for in_edge in g.node_incoming_edges(l_node) {
            if !is_acceptable_incident_edge(g, in_edge) {
                return Err(ElkError::unsupported(
                    "a FIRST_SEPARATE node with an incoming edge \
                     (UnsupportedConfigurationException naming the node)",
                ));
            }
        }
    } else if layer_constraint == LayerConstraint::LastSeparate {
        for out_edge in g.node_outgoing_edges(l_node) {
            if !is_acceptable_incident_edge(g, out_edge) {
                return Err(ElkError::unsupported(
                    "a LAST_SEPARATE node with an outgoing edge \
                     (UnsupportedConfigurationException naming the node)",
                ));
            }
        }
    }
    Ok(())
}

/// `isAcceptableIncidentEdge(edge)`: both ends are external port dummies.
fn is_acceptable_incident_edge(g: &LGraphArena, edge: EdgeId) -> bool {
    let source_node = g[g[edge].source.expect("a source")].owner.expect("a node");
    let target_node = g[g[edge].target.expect("a target")].owner.expect("a node");

    // If both nodes are external port dummies, that's fine
    g[source_node].node_type == NodeType::ExternalPort
        && g[target_node].node_type == NodeType::ExternalPort
}
