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
// LayerSizeAndGraphHeightCalculator.java. Changes: a function on the arena; the progress monitor
// is left out; the graph's `SPACING_PORTS_SURROUNDING`, a `Cloneable` default, is stored on the
// graph when read, as `getProperty` does.

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeType};
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::core_options as CoreOptions;
use crate::error::ElkError;
use crate::java::lang::math;

/// Calculates the size of each layer, the height of the graph, and the graph's vertical offset.
/// The graph's width cannot be set at this point since that would require the edge routing phase
/// to have already finished.
///
/// - Precondition: a layered graph with finished node placement; node margins are calculated.
/// - Postcondition: layer sizes are set; the graph's height is set; the graph's offset includes
///   node positions.
/// - Slots: before phase 5.
/// - Same-slot dependencies: none.
#[derive(Debug, Default)]
pub struct LayerSizeAndGraphHeightCalculator;

impl ILayoutProcessor for LayerSizeAndGraphHeightCalculator {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // Remember the lowest and the highest y coordinates
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;

        let mut found_nodes = false;
        for layer in g[layered_graph].layers.clone() {
            // Retrieve and reset layer size (just to be sure...)
            g[layer].size.x = 0.0;
            g[layer].size.y = 0.0;

            // If the layer is empty, skip the rest (should not usually happen)
            if g[layer].nodes.is_empty() {
                continue;
            }

            found_nodes = true;

            // Calculate the layer's width
            for node in g[layer].nodes.clone() {
                let node_size = g[node].size;
                let node_margin = g[node].margin;

                g[layer].size.x = math::max(
                    g[layer].size.x,
                    node_size.x + node_margin.left + node_margin.right,
                );
            }

            // Calculate the layer's height
            let first_node = g[layer].nodes[0];
            let mut top = g[first_node].pos.y - g[first_node].margin.top;
            if g[first_node].node_type == NodeType::ExternalPort {
                // Consider port spacing options for first node
                top -= g[layered_graph]
                    .props
                    .get_mut(CoreOptions::SPACING_PORTS_SURROUNDING)
                    .top;
            }
            let last_node = g[layer].nodes[g[layer].nodes.len() - 1];
            let mut bottom = g[last_node].pos.y + g[last_node].size.y + g[last_node].margin.bottom;
            if g[last_node].node_type == NodeType::ExternalPort {
                // Consider port spacing options for last node
                bottom += g[layered_graph]
                    .props
                    .get_mut(CoreOptions::SPACING_PORTS_SURROUNDING)
                    .bottom;
            }
            g[layer].size.y = bottom - top;

            // Update the lowest and highest encountered Y coordinate
            min_y = math::min(min_y, top);
            max_y = math::max(max_y, bottom);
        }

        // If we didn't find any nodes in the graph, be sure to set the values properly. This can
        // happen if a connected component only contains external ports.
        if !found_nodes {
            min_y = 0.0;
            max_y = 0.0;
        }

        // Set the graph's height
        g[layered_graph].size.y = max_y - min_y;
        g[layered_graph].offset.y -= min_y;

        Ok(())
    }
}
