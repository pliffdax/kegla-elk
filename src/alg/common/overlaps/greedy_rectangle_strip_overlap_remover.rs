// Copyright (c) 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/overlaps/
// GreedyRectangleStripOverlapRemover.java and IRectangleStripOverlapRemovalStrategy.java.
// Changes: the strategy interface is not a trait, the greedy strategy being the only one; the
// nodes are indices into the remover's node list; the hash set of placed nodes is a GWT
// `HashSet` keyed by the nodes' identity hashes.

use super::rectangle_strip_overlap_remover::{RectangleNode, RectangleStripOverlapRemover};
use crate::java::lang::double;
use crate::java::lang::math;
use crate::java::lang::object::{IdentityHashCounter, IdentityKey};
use crate::java::util::{sort, HashSet};

/// `GreedyRectangleStripOverlapRemover`: places the rectangles one by one, in the order of their
/// left borders, as close to the start as the rectangles placed before allow.
#[derive(Debug, Default)]
pub struct GreedyRectangleStripOverlapRemover;

impl GreedyRectangleStripOverlapRemover {
    /// `removeOverlaps(overlapRemover)`: the strip's size.
    pub fn remove_overlaps(
        overlap_remover: &mut RectangleStripOverlapRemover,
        hashes: &IdentityHashCounter,
    ) -> f64 {
        let vertical_gap = overlap_remover.vertical_gap();
        let mut already_placed_nodes: HashSet<IdentityKey<usize>> = HashSet::new();
        let mut strip_size: f64 = 0.0;

        for curr in 0..overlap_remover.rectangle_nodes.len() {
            let mut y_pos = 0.0;

            // Sort the overlapping nodes by their y coordinates
            let mut overlapping =
                std::mem::take(&mut overlap_remover.rectangle_nodes[curr].overlapping_nodes);
            {
                let nodes = &overlap_remover.rectangle_nodes;
                sort(&mut overlapping, |&a, &b| {
                    compare_by_y_coordinate(&nodes[a], &nodes[b])
                });
            }

            // Find the lowest position below the placed nodes this one overlaps
            for &overlap in &overlapping {
                let nodes = &overlap_remover.rectangle_nodes;
                if already_placed_nodes
                    .contains(&IdentityKey::new(nodes[overlap].hash.get(hashes), overlap))
                {
                    let curr_rect = nodes[curr].rectangle();
                    let overlap_rect = nodes[overlap].rectangle();

                    // Check if the current y coordinate would cause an overlap
                    if y_pos < overlap_rect.y + overlap_rect.height + vertical_gap
                        && y_pos + curr_rect.height + vertical_gap > overlap_rect.y
                    {
                        y_pos = overlap_rect.y + overlap_rect.height + vertical_gap;
                    }
                }
            }
            overlap_remover.rectangle_nodes[curr].overlapping_nodes = overlapping;

            // Assign the y coordinate
            let node = &mut overlap_remover.rectangle_nodes[curr];
            node.rectangle_mut().y = y_pos;
            already_placed_nodes.insert(IdentityKey::new(node.hash.get(hashes), curr));

            strip_size = math::max(strip_size, node.rectangle().y + node.rectangle().height);
        }

        strip_size
    }
}

/// `compareByYCoordinate(node1, node2)`.
pub fn compare_by_y_coordinate(node1: &RectangleNode, node2: &RectangleNode) -> i32 {
    double::compare(node1.rectangle().y, node2.rectangle().y)
}
