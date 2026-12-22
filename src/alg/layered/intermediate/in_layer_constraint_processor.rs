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
// InLayerConstraintProcessor.java. Changes: none beyond the arena (see l_graph.rs).

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId};
use crate::alg::layered::options::in_layer_constraint::InLayerConstraint;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;

/// `InLayerConstraintProcessor`: moves nodes constrained to the top or bottom of their layer
/// there, keeping the order otherwise.
#[derive(Debug, Default)]
pub struct InLayerConstraintProcessor;

impl ILayoutProcessor for InLayerConstraintProcessor {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // Iterate through each layer
        for layer in g[layered_graph].layers.clone() {
            let mut top_insertion_index: i32 = -1;
            let mut bottom_constrained_nodes: Vec<NodeId> = Vec::new();

            // Iterate through an array of its nodes
            let nodes = g[layer].nodes.clone();
            for (i, &node) in nodes.iter().enumerate() {
                let constraint = g[node].props.get(InternalProperties::IN_LAYER_CONSTRAINT);

                if top_insertion_index == -1 {
                    // See if this node is the first node that doesn't have a TOP constraint
                    if constraint != InLayerConstraint::Top {
                        top_insertion_index = i as i32;
                    }
                } else if constraint == InLayerConstraint::Top {
                    // We have a node with a TOP constraint after we've seen a non-TOP node;
                    // move it to the top insertion index
                    g.node_set_layer(node, None);
                    g.node_set_layer_at(node, top_insertion_index as usize, Some(layer))
                        .map_err(|m| ElkError::java("java.lang.IndexOutOfBoundsException", m))?;
                    top_insertion_index += 1;
                }

                // Check if this node has a BOTTOM constraint
                if constraint == InLayerConstraint::Bottom {
                    bottom_constrained_nodes.push(node);
                }
            }

            // Append the bottom-constrained nodes
            for node in bottom_constrained_nodes {
                g.node_set_layer(node, None);
                g.node_set_layer(node, Some(layer));
            }
        }
        Ok(())
    }
}
