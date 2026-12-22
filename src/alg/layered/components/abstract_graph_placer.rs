// Copyright (c) 2012, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/components/
// AbstractGraphPlacer.java. Changes: the shared methods of the graph placers as functions on the
// arena.

use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::math::kvector::KVector;

/// `moveGraphs(destGraph, sourceGraphs, offsetx, offsety)`.
pub fn move_graphs(
    g: &mut LGraphArena,
    dest_graph: GraphId,
    source_graphs: &[GraphId],
    offsetx: f64,
    offsety: f64,
) {
    for &source in source_graphs {
        move_graph(g, dest_graph, source, offsetx, offsety);
    }
}

/// `moveGraph(destGraph, sourceGraph, offsetx, offsety)`: moves the source graph's nodes, with
/// their edges' bend points, junction points and labels, by the source's offset plus
/// (offsetx, offsety), into the destination graph.
pub fn move_graph(
    g: &mut LGraphArena,
    dest_graph: GraphId,
    source_graph: GraphId,
    offsetx: f64,
    offsety: f64,
) {
    let graph_offset = *g[source_graph].offset.add_xy(offsetx, offsety);
    for node in g[source_graph].layerless_nodes.clone() {
        g[node].pos.add(graph_offset);
        offset_outgoing_edges(g, node, graph_offset);
        g[dest_graph].layerless_nodes.push(node);
        g.node_set_graph(node, Some(dest_graph));
    }
}

/// `offsetGraphs(graphs, offsetx, offsety)`.
pub fn offset_graphs(g: &mut LGraphArena, graphs: &[GraphId], offsetx: f64, offsety: f64) {
    for &graph in graphs {
        offset_graph(g, graph, offsetx, offsety);
    }
}

/// `offsetGraph(graph, offsetx, offsety)`: moves the graph's nodes and their edges' bend points,
/// junction points and labels by (offsetx, offsety).
pub fn offset_graph(g: &mut LGraphArena, graph: GraphId, offsetx: f64, offsety: f64) {
    let graph_offset = KVector::new(offsetx, offsety);
    for node in g[graph].layerless_nodes.clone() {
        g[node].pos.add(graph_offset);
        offset_outgoing_edges(g, node, graph_offset);
    }
}

fn offset_outgoing_edges(
    g: &mut LGraphArena,
    node: crate::alg::layered::graph::NodeId,
    offset: KVector,
) {
    for port in g[node].ports.clone() {
        for edge in g[port].outgoing_edges.clone() {
            g[edge].bend_points.offset(offset);
            // The property has a mutable default, which getProperty stores, so it is never null.
            g[edge]
                .props
                .get_mut(LayeredOptions::JUNCTION_POINTS)
                .offset(offset);
            for label in g[edge].labels.clone() {
                g[label].pos.add(offset);
            }
        }
    }
}
