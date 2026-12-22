// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p4nodes/bk/
// BKAligner.java. Changes: the graph and the neighbourhood information are passed to each
// method instead of being fields; Lists.reverse is a reversed iteration; the set of marked
// edges is keyed by each edge's identity hash, drawn where Java hashes the edge (contains).

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeType};
use crate::alg::layered::p4nodes::bk::bk_aligned_layout::{
    idx, BKAlignedLayout, HDirection, VDirection,
};
use crate::alg::layered::p4nodes::bk::bk_node_placer::{get_blocks, get_edge};
use crate::alg::layered::p4nodes::bk::neighborhood_information::NeighborhoodInformation;
use crate::error::ElkError;
use crate::java::lang::math;
use crate::java::lang::object::IdentityKey;
use crate::java::util::HashSet;

/// `BKAligner`: block building and inner shifting.
#[derive(Debug, Clone, Copy)]
pub struct BKAligner {
    /// `layeredGraph`.
    layered_graph: GraphId,
}

impl BKAligner {
    /// `new BKAligner(layeredGraph, ni)`.
    pub fn new(layered_graph: GraphId) -> Self {
        BKAligner { layered_graph }
    }

    /// `verticalAlignment(bal, markedEdges)`: traverses the graph in the layout's directions and
    /// groups nodes into blocks, whose nodes are later placed so that the edges between them are
    /// straight. Type 1 conflicts are resolved so that a long edge's dummies share a block where
    /// possible.
    pub fn vertical_alignment(
        &self,
        g: &LGraphArena,
        ni: &NeighborhoodInformation,
        bal: &mut BKAlignedLayout,
        marked_edges: &HashSet<IdentityKey<EdgeId>>,
    ) {
        // Initialize root and align maps
        for &layer in &g[self.layered_graph].layers {
            for &v in &g[layer].nodes {
                bal.root[idx(g, v)] = Some(v);
                bal.align[idx(g, v)] = Some(v);
                bal.inner_shift[idx(g, v)] = Some(0.0);
            }
        }

        let mut layers = g[self.layered_graph].layers.clone();

        // If the horizontal direction is LEFT, the layers are traversed from
        // right to left, thus a reverse iterator is needed
        if bal.hdir == Some(HDirection::Left) {
            layers.reverse();
        }

        for layer in layers {
            // r denotes the position in layer order where the last block was found
            // It is initialized with -1, since nothing is found and the ordering starts with 0
            let mut r: i32 = -1;
            let mut nodes = g[layer].nodes.clone();

            if bal.vdir == Some(VDirection::Up) {
                // If the alignment direction is UP, the nodes in a layer are traversed
                // reversely, thus we start at INT_MAX and with the reversed list of nodes.
                r = i32::MAX;
                nodes.reverse();
            }

            // Variable names here are again taken from the paper mentioned above.
            // i denotes the index of the layer and k the position of the node within the layer.
            // m denotes the position of a neighbor in the neighbor list of a node.
            for v_i_k in nodes {
                let neighbors = if bal.hdir == Some(HDirection::Left) {
                    &ni.right_neighbors[idx(g, v_i_k)]
                } else {
                    &ni.left_neighbors[idx(g, v_i_k)]
                };

                if !neighbors.is_empty() {
                    // When a node has many upper neighbors, consider only the (two) nodes in the
                    // middle.
                    let d = neighbors.len() as i32;
                    let low = ((f64::from(d) + 1.0) / 2.0).floor() as i32 - 1;
                    let high = ((f64::from(d) + 1.0) / 2.0).ceil() as i32 - 1;

                    if bal.vdir == Some(VDirection::Up) {
                        // Check, whether v_i_k can be added to a block of its upper/lower
                        // neighbor(s)
                        let mut m = high;
                        while m >= low {
                            if bal.align[idx(g, v_i_k)] == Some(v_i_k) {
                                let (u_m, u_m_edge) = neighbors[m as usize];

                                // Again, getEdge won't return null because the neighbor
                                // relationship ensures that at least one edge exists
                                if !marked_edges.contains(&edge_key(g, u_m_edge))
                                    && r > ni.node_index[idx(g, u_m)]
                                {
                                    bal.align[idx(g, u_m)] = Some(v_i_k);
                                    bal.root[idx(g, v_i_k)] = bal.root[idx(g, u_m)];
                                    bal.align[idx(g, v_i_k)] = bal.root[idx(g, v_i_k)];
                                    let root = idx(g, bal.root_of(g, v_i_k));
                                    bal.od[root] &= g[v_i_k].node_type == NodeType::LongEdge;

                                    r = ni.node_index[idx(g, u_m)];
                                }
                            }
                            m -= 1;
                        }
                    } else {
                        // Check, whether vik can be added to a block of its upper/lower
                        // neighbor(s)
                        for m in low..=high {
                            if bal.align[idx(g, v_i_k)] == Some(v_i_k) {
                                let (um, um_edge) = neighbors[m as usize];

                                if !marked_edges.contains(&edge_key(g, um_edge))
                                    && r < ni.node_index[idx(g, um)]
                                {
                                    bal.align[idx(g, um)] = Some(v_i_k);
                                    bal.root[idx(g, v_i_k)] = bal.root[idx(g, um)];
                                    bal.align[idx(g, v_i_k)] = bal.root[idx(g, v_i_k)];
                                    let root = idx(g, bal.root_of(g, v_i_k));
                                    bal.od[root] &= g[v_i_k].node_type == NodeType::LongEdge;

                                    r = ni.node_index[idx(g, um)];
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// `insideBlockShift(bal)`: moves the nodes inside each block so that every edge inside it
    /// is straight, and computes each block's size (port and node size handling, not in the
    /// original algorithm).
    pub fn inside_block_shift(
        &self,
        g: &LGraphArena,
        bal: &mut BKAlignedLayout,
    ) -> Result<(), ElkError> {
        let blocks = get_blocks(g, bal);
        for root_key in blocks.keys() {
            let root = root_key.object;
            // For each block, we place the top left corner of the root node at coordinate (0,0).
            // We then calculate the space required above the top left corner (due to other nodes
            // placed above and to top margins of nodes, including the root node) and the space
            // required below the top left corner. The sum of both becomes the block size, and the
            // y coordinate of each node relative to the block's top border becomes the inner
            // shift of that node.

            // Reserve space for the root node
            let mut space_above = g[root].margin.top;
            let mut space_below = g[root].size.y + g[root].margin.bottom;
            bal.inner_shift[idx(g, root)] = Some(0.0);

            // Iterate over all other nodes of the block
            let mut current = root;
            loop {
                let next = bal.align_of(g, current);
                if next == root {
                    break;
                }
                // Find the edge between the current and the next node
                let edge = get_edge(g, current, next).expect("an edge inside the block");
                let source = g[edge].source.expect("a source");
                let target = g[edge].target.expect("a target");

                // Calculate the y coordinate difference between the two nodes required to
                // straighten the edge
                let port_pos_diff = if bal.hdir == Some(HDirection::Left) {
                    g[target].pos.y + g[target].anchor.y - g[source].pos.y - g[source].anchor.y
                } else {
                    g[source].pos.y + g[source].anchor.y - g[target].pos.y - g[target].anchor.y
                };

                // The current node already has an inner shift value that we need to use as the
                // basis to calculate the next node's inner shift
                let next_inner_shift = bal.inner_shift_of(g, current)? + port_pos_diff;
                bal.inner_shift[idx(g, next)] = Some(next_inner_shift);

                // Update the space required above and below the root node's top left corner
                space_above = math::max(space_above, g[next].margin.top - next_inner_shift);
                space_below = math::max(
                    space_below,
                    next_inner_shift + g[next].size.y + g[next].margin.bottom,
                );

                // The next node is the current node in the next iteration
                current = next;
            }

            // Adjust each node's inner shift by the space required above the root node's top
            // left corner (which the inner shifts are relative to at the moment)
            current = root;
            loop {
                let shifted = bal.inner_shift_of(g, current)? + space_above;
                bal.inner_shift[idx(g, current)] = Some(shifted);
                current = bal.align_of(g, current);
                if current == root {
                    break;
                }
            }

            // Remember the block size
            bal.block_size[idx(g, root)] = Some(space_above + space_below);
        }
        Ok(())
    }
}

/// An edge as a key of a GWT hash container: its identity hash, drawn on the first call.
pub(crate) fn edge_key(g: &LGraphArena, edge: EdgeId) -> IdentityKey<EdgeId> {
    IdentityKey::new(g[edge].hash.get(&g.hashes), edge)
}
