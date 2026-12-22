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
// BKAlignedLayout.java. Changes: the arrays of nodes hold node ids and the arrays of boxed
// Doubles hold Options, unboxed as elkjs does (a null throws NullPointerException), so the
// methods that unbox return a Result; methods that read the graph take the arena; cleanup()
// empties the arrays; toString() is left out (only debug output uses it).

use std::rc::Rc;

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::spacings::Spacings;
use crate::alg::layered::p4nodes::bk::neighborhood_information::NeighborhoodInformation;
use crate::error::ElkError;
use crate::java::lang::double::double_value;
use crate::java::lang::math;

/// `VDirection`: the vertical direction of a layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VDirection {
    /// Iteration direction top-down.
    Down,
    /// Iteration direction bottom-up.
    Up,
}

/// `HDirection`: the horizontal direction of a layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HDirection {
    /// Iterating from right to left.
    Right,
    /// Iterating from left to right.
    Left,
}

/// `BKAlignedLayout`: everything about a layout in one of the four direction combinations
/// (or the balanced one, with no directions). Every array is indexed by a node's `id`.
#[derive(Debug)]
pub struct BKAlignedLayout {
    /// `root`: the root node of each node's block.
    pub root: Vec<Option<NodeId>>,
    /// `blockSize`: the size of a block.
    pub block_size: Vec<Option<f64>>,
    /// `align`: the next node in a block, or the first if the current node is the last, forming
    /// a ring.
    pub align: Vec<Option<NodeId>>,
    /// `innerShift`: the value by which a node must be shifted to stay straight inside a block.
    pub inner_shift: Vec<Option<f64>>,
    /// `sink`: the root node of a class, mapped from block root nodes to class root nodes.
    pub sink: Vec<Option<NodeId>>,
    /// `shift`: the value by which a block must be shifted for a more compact placement.
    pub shift: Vec<Option<f64>>,
    /// `y`: the y coordinate of every node, forming the final layout.
    pub y: Vec<Option<f64>>,
    /// `vdir`.
    pub vdir: Option<VDirection>,
    /// `hdir`.
    pub hdir: Option<HDirection>,
    /// `su`: flags blocks, by their root node, that are part of a straightened edge.
    pub su: Vec<bool>,
    /// `od`: flags blocks, by their root node, that are made up of dummy nodes only.
    pub od: Vec<bool>,
    /// `layeredGraph`.
    pub layered_graph: GraphId,
    /// `spacings`.
    pub spacings: Rc<Spacings>,
}

/// A node's `id` as an index.
pub(crate) fn idx(g: &LGraphArena, n: NodeId) -> usize {
    g[n].id as usize
}

impl BKAlignedLayout {
    /// `new BKAlignedLayout(layeredGraph, nodeCount, vdir, hdir)`.
    pub fn new(
        g: &LGraphArena,
        layered_graph: GraphId,
        node_count: i32,
        vdir: Option<VDirection>,
        hdir: Option<HDirection>,
    ) -> Self {
        // Initialize spacing value from layout options.
        let spacings = g[layered_graph]
            .props
            .get_opt(InternalProperties::SPACINGS)
            .expect("spacings");
        let n = node_count as usize;
        BKAlignedLayout {
            root: vec![None; n],
            block_size: vec![None; n],
            align: vec![None; n],
            inner_shift: vec![None; n],
            sink: vec![None; n],
            shift: vec![None; n],
            y: vec![None; n],
            vdir,
            hdir,
            su: vec![false; n],
            od: vec![true; n],
            layered_graph,
            spacings,
        }
    }

    /// `root[n.id]`.
    pub fn root_of(&self, g: &LGraphArena, n: NodeId) -> NodeId {
        self.root[idx(g, n)].expect("a block root")
    }

    /// `align[n.id]`.
    pub fn align_of(&self, g: &LGraphArena, n: NodeId) -> NodeId {
        self.align[idx(g, n)].expect("a next node in the block")
    }

    /// `sink[n.id]`.
    pub fn sink_of(&self, g: &LGraphArena, n: NodeId) -> NodeId {
        self.sink[idx(g, n)].expect("a class sink")
    }

    /// `y[n.id]`, unboxed.
    pub fn y_of(&self, g: &LGraphArena, n: NodeId) -> Result<f64, ElkError> {
        double_value(self.y[idx(g, n)])
    }

    /// `innerShift[n.id]`, unboxed.
    pub fn inner_shift_of(&self, g: &LGraphArena, n: NodeId) -> Result<f64, ElkError> {
        double_value(self.inner_shift[idx(g, n)])
    }

    /// `cleanup()`: explicitly releases the arrays.
    pub fn cleanup(&mut self) {
        self.root.clear();
        self.block_size.clear();
        self.align.clear();
        self.inner_shift.clear();
        self.sink.clear();
        self.shift.clear();
        self.y.clear();
    }

    /// `layoutSize()`: the layout's extent, from the smallest y coordinate of a node to the
    /// largest y coordinate plus its block's size.
    pub fn layout_size(&self, g: &LGraphArena) -> Result<f64, ElkError> {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        // Prior to KIPRA-1426 the size of the layout was determined
        // only based on y coordinates, neglecting any block sizes.
        // We now determine the maximal extend of the layout based on
        // the minimum y coordinate of any node and the maximum
        // y coordinate _plus_ the size of any block.
        for &layer in &g[self.layered_graph].layers {
            for &n in &g[layer].nodes {
                let y_min = self.y_of(g, n)?;
                let y_max = y_min + double_value(self.block_size[idx(g, self.root_of(g, n))])?;
                min = math::min(min, y_min);
                max = math::max(max, y_max);
            }
        }
        Ok(max - min)
    }

    /// `calculateDelta(src, tgt)`: larger than 0 if the `tgt` port has a larger y coordinate
    /// than `src`, smaller than 0 if `src` has the larger one.
    pub fn calculate_delta(
        &self,
        g: &LGraphArena,
        src: PortId,
        tgt: PortId,
    ) -> Result<f64, ElkError> {
        let src_node = g[src].owner.expect("a node");
        let tgt_node = g[tgt].owner.expect("a node");
        let src_pos = self.y_of(g, src_node)?
            + self.inner_shift_of(g, src_node)?
            + g[src].pos.y
            + g[src].anchor.y;
        let tgt_pos = self.y_of(g, tgt_node)?
            + self.inner_shift_of(g, tgt_node)?
            + g[tgt].pos.y
            + g[tgt].anchor.y;
        Ok(tgt_pos - src_pos)
    }

    /// `shiftBlock(rootNode, delta)`: shifts the y coordinates of every node of the block of
    /// `root_node` by `delta`.
    pub fn shift_block(
        &mut self,
        g: &LGraphArena,
        root_node: NodeId,
        delta: f64,
    ) -> Result<(), ElkError> {
        let mut current = root_node;
        loop {
            let new_pos = self.y_of(g, current)? + delta;
            self.y[idx(g, current)] = Some(new_pos);
            current = self.align_of(g, current);
            if current == root_node {
                break;
            }
        }
        Ok(())
    }

    /// `checkSpaceAbove(blockRoot, delta, ni)`: how far, at most `delta`, the block of
    /// `block_root` can move up without overlapping any of its nodes' upper neighbours.
    pub fn check_space_above(
        &self,
        g: &LGraphArena,
        block_root: NodeId,
        delta: f64,
        ni: &NeighborhoodInformation,
    ) -> Result<f64, ElkError> {
        let mut available_space = delta;
        let root_node = block_root;
        // iterate through the block
        let mut current = root_node;
        loop {
            current = self.align_of(g, current);
            // get minimum possible position of the current node
            let min_y_current = self.get_min_y(g, current)?;

            if let Some(neighbor) = get_upper_neighbor(g, current, ni) {
                let max_y_neighbor = self.get_max_y(g, neighbor)?;
                // minimal position at which the current block node could validly be placed
                available_space = math::min(
                    available_space,
                    min_y_current
                        - (max_y_neighbor + self.spacings.vertical_spacing(g, current, neighbor)),
                );
            }
            // until we wrap around
            if root_node == current {
                break;
            }
        }
        Ok(available_space)
    }

    /// `checkSpaceBelow(blockRoot, delta, ni)`: how far, at most `delta`, the block of
    /// `block_root` can move down without overlapping any of its nodes' lower neighbours.
    pub fn check_space_below(
        &self,
        g: &LGraphArena,
        block_root: NodeId,
        delta: f64,
        ni: &NeighborhoodInformation,
    ) -> Result<f64, ElkError> {
        let mut available_space = delta;
        let root_node = block_root;
        // iterate through the block
        let mut current = root_node;
        loop {
            current = self.align_of(g, current);
            // get maximum possible position of the current node
            let max_y_current = self.get_max_y(g, current)?;

            // get the lower neighbor and check its position allows shifting
            if let Some(neighbor) = get_lower_neighbor(g, current, ni) {
                let min_y_neighbor = self.get_min_y(g, neighbor)?;

                // minimal position at which the current block node could validly be placed
                available_space = math::min(
                    available_space,
                    min_y_neighbor
                        - (max_y_current + self.spacings.vertical_spacing(g, current, neighbor)),
                );
            }
            // until we wrap around
            if root_node == current {
                break;
            }
        }
        Ok(available_space)
    }

    /// `getMinY(n)`: `n.y + n.innerShift - n.margin.top` (no spacing).
    pub fn get_min_y(&self, g: &LGraphArena, n: NodeId) -> Result<f64, ElkError> {
        // node size + margins + inside shift etc
        let root_node = self.root_of(g, n);
        Ok(self.y_of(g, root_node)? + self.inner_shift_of(g, n)? - g[n].margin.top)
    }

    /// `getMaxY(n)`: `n.y + n.innerShift + n.size + n.margin.bottom` (no spacing).
    pub fn get_max_y(&self, g: &LGraphArena, n: NodeId) -> Result<f64, ElkError> {
        // node size + margins + inside shift etc
        let root_node = self.root_of(g, n);
        Ok(
            self.y_of(g, root_node)?
                + self.inner_shift_of(g, n)?
                + g[n].size.y
                + g[n].margin.bottom,
        )
    }
}

/// `getLowerNeighbor(n, ni)`: the node after `n` in its layer, if any.
fn get_lower_neighbor(g: &LGraphArena, n: NodeId, ni: &NeighborhoodInformation) -> Option<NodeId> {
    let l = g[n].layer.expect("a layer");
    let layer_index = ni.node_index[idx(g, n)];
    if layer_index < g[l].nodes.len() as i32 - 1 {
        return Some(g[l].nodes[(layer_index + 1) as usize]);
    }
    None
}

/// `getUpperNeighbor(n, ni)`: the node before `n` in its layer, if any.
fn get_upper_neighbor(g: &LGraphArena, n: NodeId, ni: &NeighborhoodInformation) -> Option<NodeId> {
    let l = g[n].layer.expect("a layer");
    let layer_index = ni.node_index[idx(g, n)];
    if layer_index > 0 {
        return Some(g[l].nodes[(layer_index - 1) as usize]);
    }
    None
}
