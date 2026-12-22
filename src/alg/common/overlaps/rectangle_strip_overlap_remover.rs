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
// RectangleStripOverlapRemover.java. Changes: the remover owns copies of the rectangles it is
// given, each with a key of the caller's, and `removeOverlaps` hands back the moved rectangles
// by key for the caller to write where it got them from (Java moves the caller's objects); for
// `UP` and `DOWN`, where Java's imported rectangle is the original object, the node keeps one
// rectangle. The nodes overlapping a node are indices into the node list. The `TreeSet` of
// computeOverlaps is a list kept in the comparator's order with `TreeSet`'s rule that elements
// comparing equal are one element. Each node has an identity hash for the strategy's hash set.
// The only strategy is the greedy one (`IRectangleStripOverlapRemovalStrategy` is not a trait);
// `withOverlapRemovalStrategy` has no caller in the ported code and is left out.

use std::cmp::Ordering;

use super::greedy_rectangle_strip_overlap_remover::GreedyRectangleStripOverlapRemover;
use crate::core::math::elk_rectangle::ElkRectangle;
use crate::java::lang::double;
use crate::java::lang::object::{IdentityHash, IdentityHashCounter};
use crate::java::util::sort;

/// `DEFAULT_GAP`.
const DEFAULT_GAP: f64 = 5.0;

/// `RectangleStripOverlapRemover.OverlapRemovalDirection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlapRemovalDirection {
    Up,
    Down,
    Left,
    Right,
}

/// `RectangleStripOverlapRemover.RectangleNode`.
#[derive(Debug)]
pub struct RectangleNode {
    /// The caller's key for the rectangle.
    pub key: usize,
    /// `originalRectangle`.
    original_rectangle: ElkRectangle,
    /// `rectangle`, when it is not the original object (`LEFT`, `RIGHT`).
    rectangle: Option<ElkRectangle>,
    /// `overlappingNodes`, as indices into the remover's node list.
    pub overlapping_nodes: Vec<usize>,
    /// The node's `Object.hashCode()`.
    pub hash: IdentityHash,
}

impl RectangleNode {
    /// `getRectangle()`.
    pub fn rectangle(&self) -> &ElkRectangle {
        self.rectangle.as_ref().unwrap_or(&self.original_rectangle)
    }

    /// `getRectangle()`, to change it.
    pub fn rectangle_mut(&mut self) -> &mut ElkRectangle {
        self.rectangle
            .as_mut()
            .unwrap_or(&mut self.original_rectangle)
    }
}

/// `RectangleStripOverlapRemover`: moves rectangles along one direction until no two overlap.
#[derive(Debug)]
pub struct RectangleStripOverlapRemover {
    overlap_removal_direction: OverlapRemovalDirection,
    gap_vertical: f64,
    gap_horizontal: f64,
    start_coordinate: f64,
    /// `rectangleNodes`.
    pub rectangle_nodes: Vec<RectangleNode>,
}

impl RectangleStripOverlapRemover {
    /// `createForDirection(direction)`.
    pub fn create_for_direction(direction: OverlapRemovalDirection) -> Self {
        RectangleStripOverlapRemover {
            overlap_removal_direction: direction,
            gap_vertical: DEFAULT_GAP,
            gap_horizontal: DEFAULT_GAP,
            start_coordinate: 0.0,
            rectangle_nodes: Vec::new(),
        }
    }

    /// `withGap(theHorizontalGap, theVerticalGap)`.
    pub fn with_gap(mut self, the_horizontal_gap: f64, the_vertical_gap: f64) -> Self {
        self.gap_horizontal = the_horizontal_gap;
        self.gap_vertical = the_vertical_gap;
        self
    }

    /// `withStartCoordinate(coordinate)`.
    pub fn with_start_coordinate(&mut self, coordinate: f64) -> &mut Self {
        self.start_coordinate = coordinate;
        self
    }

    /// `addRectangle(rectangle)`, with the caller's key for it.
    pub fn add_rectangle(&mut self, key: usize, rectangle: ElkRectangle) -> &mut Self {
        let imported = self.import_rectangle(&rectangle);
        self.rectangle_nodes.push(RectangleNode {
            key,
            original_rectangle: rectangle,
            rectangle: imported,
            overlapping_nodes: Vec::new(),
            hash: IdentityHash::default(),
        });
        self
    }

    /// `getHorizontalGap()`.
    pub fn horizontal_gap(&self) -> f64 {
        self.gap_horizontal
    }

    /// `getVerticalGap()`.
    pub fn vertical_gap(&self) -> f64 {
        self.gap_vertical
    }

    /// `importRectangle(rectangle)`: the rectangle itself for `UP` and `DOWN` (`None`), a
    /// transposed copy for `LEFT` and `RIGHT`.
    fn import_rectangle(&self, rectangle: &ElkRectangle) -> Option<ElkRectangle> {
        match self.overlap_removal_direction {
            OverlapRemovalDirection::Up | OverlapRemovalDirection::Down => None,
            OverlapRemovalDirection::Left | OverlapRemovalDirection::Right => Some(
                ElkRectangle::new(rectangle.y, 0.0, rectangle.height, rectangle.width),
            ),
        }
    }

    /// `exportRectangle(rectangleNode, stripSize)`.
    fn export_rectangle(&mut self, index: usize) {
        let start_coordinate = self.start_coordinate;
        let direction = self.overlap_removal_direction;
        let node = &mut self.rectangle_nodes[index];
        let rectangle = *node.rectangle();
        let original_rectangle = &mut node.original_rectangle;
        match direction {
            OverlapRemovalDirection::Up => {
                original_rectangle.y = start_coordinate - rectangle.height - rectangle.y;
            }
            OverlapRemovalDirection::Down => {
                original_rectangle.y += start_coordinate;
            }
            OverlapRemovalDirection::Left => {
                original_rectangle.x = start_coordinate - rectangle.height - rectangle.y;
            }
            OverlapRemovalDirection::Right => {
                original_rectangle.x = start_coordinate + rectangle.y;
            }
        }
    }

    /// `removeOverlaps()`: the strip's size; afterwards the moved rectangles are `(key,
    /// rectangle)` in [`moved_rectangles`](Self::moved_rectangles).
    pub fn remove_overlaps(&mut self, hashes: &IdentityHashCounter) -> f64 {
        // Sort the rectangles by their left borders
        sort(&mut self.rectangle_nodes, |rn1, rn2| {
            compare_left_rectangle_borders(rn1, rn2)
        });

        // Find the overlaps, run the strategy, and export the rectangles again
        self.compute_overlaps();
        let strip_size = GreedyRectangleStripOverlapRemover::remove_overlaps(self, hashes);
        for i in 0..self.rectangle_nodes.len() {
            self.export_rectangle(i);
        }
        strip_size
    }

    /// The rectangles as `removeOverlaps` left them, by the caller's keys.
    pub fn moved_rectangles(&self) -> Vec<(usize, ElkRectangle)> {
        self.rectangle_nodes
            .iter()
            .map(|n| (n.key, n.original_rectangle))
            .collect()
    }

    /// `computeOverlaps()`: a scanline from left to right over the rectangles' left borders,
    /// keeping the rectangles it still intersects ordered by their right borders.
    fn compute_overlaps(&mut self) {
        // The `TreeSet` ordered by right borders, as indices into the node list
        let mut intersecting_nodes: Vec<usize> = Vec::new();

        for curr in 0..self.rectangle_nodes.len() {
            let scanline_pos = self.rectangle_nodes[curr].rectangle().x;

            // Remove the rectangles the scanline has passed
            while let Some(&intersecting) = intersecting_nodes.first() {
                let r = self.rectangle_nodes[intersecting].rectangle();
                if r.x + r.width < scanline_pos {
                    self.tree_set_remove(&mut intersecting_nodes, intersecting);
                } else {
                    break;
                }
            }

            // The remaining rectangles overlap the current one
            for &intersecting_node in &intersecting_nodes {
                self.rectangle_nodes[intersecting_node]
                    .overlapping_nodes
                    .push(curr);
                self.rectangle_nodes[curr]
                    .overlapping_nodes
                    .push(intersecting_node);
            }

            self.tree_set_add(&mut intersecting_nodes, curr);
        }
    }

    /// `TreeSet.add`: inserted in order of right borders, unless a node with an equal right
    /// border is in the set already.
    fn tree_set_add(&self, set: &mut Vec<usize>, node: usize) {
        let mut index = set.len();
        for (i, &existing) in set.iter().enumerate() {
            match compare_right_rectangle_borders(
                &self.rectangle_nodes[node],
                &self.rectangle_nodes[existing],
            )
            .cmp(&0)
            {
                Ordering::Less => {
                    index = i;
                    break;
                }
                Ordering::Equal => return,
                Ordering::Greater => {}
            }
        }
        set.insert(index, node);
    }

    /// `TreeSet.remove`: removes the node comparing equal to the given one.
    fn tree_set_remove(&self, set: &mut Vec<usize>, node: usize) {
        if let Some(i) = set.iter().position(|&existing| {
            compare_right_rectangle_borders(
                &self.rectangle_nodes[node],
                &self.rectangle_nodes[existing],
            ) == 0
        }) {
            set.remove(i);
        }
    }
}

/// `compareLeftRectangleBorders(rn1, rn2)`.
fn compare_left_rectangle_borders(rn1: &RectangleNode, rn2: &RectangleNode) -> i32 {
    double::compare(rn1.rectangle().x, rn2.rectangle().x)
}

/// `compareRightRectangleBorders(rn1, rn2)`.
fn compare_right_rectangle_borders(rn1: &RectangleNode, rn2: &RectangleNode) -> i32 {
    double::compare(
        rn1.rectangle().x + rn1.rectangle().width,
        rn2.rectangle().x + rn2.rectangle().width,
    )
}
