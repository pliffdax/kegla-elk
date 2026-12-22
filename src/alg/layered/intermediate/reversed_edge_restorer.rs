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
// ReversedEdgeRestorer.java. Changes: functions on the arena; the layers, nodes and ports are
// iterated by index over the live lists (reversing an edge without adapting ports changes none
// of them), the edges over a copy, as in Java.

use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;

/// `ReversedEdgeRestorer`: restores the direction of every edge marked `REVERSED`.
#[derive(Debug, Default)]
pub struct ReversedEdgeRestorer;

impl ILayoutProcessor for ReversedEdgeRestorer {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // Iterate through the layers
        let mut l = 0;
        while l < g[layered_graph].layers.len() {
            let layer = g[layered_graph].layers[l];
            // Iterate through the nodes
            let mut n = 0;
            while n < g[layer].nodes.len() {
                let node = g[layer].nodes[n];
                // Iterate over all the ports, looking for outgoing edges that should be reversed
                let mut p = 0;
                while p < g[node].ports.len() {
                    let port = g[node].ports[p];
                    // Iterate over a copy of the edges to avoid concurrent modification
                    let edge_array = g[port].outgoing_edges.clone();
                    for edge in edge_array {
                        if g[edge].props.get(InternalProperties::REVERSED) {
                            g.edge_reverse(edge, layered_graph, false);
                        }
                    }
                    p += 1;
                }
                n += 1;
            }
            l += 1;
        }
        Ok(())
    }
}
