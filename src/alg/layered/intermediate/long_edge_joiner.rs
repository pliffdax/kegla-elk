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
// LongEdgeJoiner.java. Changes: functions on the arena; the progress monitor is left out; the
// layer's node iterator with its removal is an index loop; `getProperty(JUNCTION_POINTS)`, which
// stores the (cloned, mutable) default when the edge has none, is `get_mut`, so neither list is
// ever null, as in ELK; the NoSuchElementException of a long edge dummy without a west or east
// port is a panic (LongEdgeSplitter always makes both).

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, NodeType, PortId};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::math::kvector::KVector;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;

/// `LongEdgeJoiner`: removes the long edge dummy nodes, joining the edges they split back into
/// one, with the bend points, labels and junction points of both.
#[derive(Debug, Default)]
pub struct LongEdgeJoiner;

impl ILayoutProcessor for LongEdgeJoiner {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let add_unnecessary_bendpoints = g[layered_graph]
            .props
            .get(LayeredOptions::UNNECESSARY_BENDPOINTS);

        // Iterate through the layers
        for layer in g[layered_graph].layers.clone() {
            // Go through the layer's nodes (since we might be removing dummy nodes from it)
            let mut i = 0;
            while i < g[layer].nodes.len() {
                let node = g[layer].nodes[i];

                // Check if it's a dummy edge we're looking for
                if g[node].node_type == NodeType::LongEdge {
                    join_at(g, node, add_unnecessary_bendpoints);

                    // Remove the node
                    g[layer].nodes.remove(i);
                } else {
                    i += 1;
                }
            }
        }
        Ok(())
    }
}

/// `getPorts(side).iterator().next()`: the node's first port on the side.
fn first_port_on(g: &LGraphArena, node: NodeId, side: PortSide) -> PortId {
    *g[node]
        .ports
        .iter()
        .find(|&&p| g[p].side == side)
        .expect("java.util.NoSuchElementException: a long edge dummy's port")
}

/// `joinAt(longEdgeDummy, addUnnecessaryBendpoints)`: joins the edges at a long edge dummy
/// node: each incoming edge takes over the target, bend points, labels and junction points of
/// the outgoing edge at the same index, which is dropped.
pub fn join_at(g: &mut LGraphArena, long_edge_dummy: NodeId, add_unnecessary_bendpoints: bool) {
    // Get the input and output port (of which we assume to have only one, on the western side
    // and on the eastern side, respectively); the incoming edges are retained, and the outgoing
    // edges are discarded
    let input_port = first_port_on(g, long_edge_dummy, PortSide::West);
    let output_port = first_port_on(g, long_edge_dummy, PortSide::East);
    let mut edge_count = g[input_port].incoming_edges.len();

    // If we are to add unnecessary bend points, we need to know where. We take the position of
    // the first port we find. (It doesn't really matter which port we're using, so we opt to keep
    // it surprisingly simple.)
    let unnecessary_bendpoint = g.port_absolute_anchor(g[long_edge_dummy].ports[0]);

    // The following code assumes that edges with the same indices in the two lists originate
    // from the same long edge, which is true for the current implementation of LongEdgeSplitter
    // and HyperedgeDummyMerger
    while edge_count > 0 {
        edge_count -= 1;
        // Get the two edges
        let surviving_edge = g[input_port].incoming_edges[0];
        let dropped_edge = g[output_port].outgoing_edges[0];

        // The surviving edge's target needs to be set to the old target of the dropped edge,
        // at the dropped edge's index in the target's incoming edges (KIPRA-1670)
        let dropped_target = g[dropped_edge].target.expect("a target");
        let dropped_edge_list_index = g[dropped_target]
            .incoming_edges
            .iter()
            .position(|&e| e == dropped_edge)
            .expect("the dropped edge among its target's incoming edges");
        g.edge_set_target_at(
            surviving_edge,
            Some(dropped_target),
            dropped_edge_list_index,
        );

        // Remove the dropped edge from the graph
        g.edge_set_source(dropped_edge, None);
        g.edge_set_target(dropped_edge, None);

        // Join their bend points and add possibly an unnecessary one
        if add_unnecessary_bendpoints {
            g[surviving_edge].bend_points.add_last(KVector::new(
                unnecessary_bendpoint.x,
                unnecessary_bendpoint.y,
            ));
        }

        let dropped_bend_points: Vec<KVector> =
            g[dropped_edge].bend_points.iter().copied().collect();
        for bend_point in dropped_bend_points {
            g[surviving_edge]
                .bend_points
                .add_last(KVector::new(bend_point.x, bend_point.y));
        }

        // Join their labels
        let dropped_labels = g[dropped_edge].labels.clone();
        g[surviving_edge].labels.extend(dropped_labels);

        // Join their junction points
        g[surviving_edge]
            .props
            .get_mut(LayeredOptions::JUNCTION_POINTS);
        let dropped_junctions_points: Vec<KVector> = g[dropped_edge]
            .props
            .get_mut(LayeredOptions::JUNCTION_POINTS)
            .iter()
            .copied()
            .collect();
        let surviving_junction_points = g[surviving_edge]
            .props
            .get_mut(LayeredOptions::JUNCTION_POINTS);
        for jp in dropped_junctions_points {
            surviving_junction_points.add_last(KVector::new(jp.x, jp.y));
        }
    }
}
