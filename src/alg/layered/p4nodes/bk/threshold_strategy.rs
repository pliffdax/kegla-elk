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
// ThresholdStrategy.java. Changes: the abstract class and its two subclasses are one struct
// with the subclass as a field (Kind); the layout and the neighbourhood information that
// init() stores are passed to each method instead; a Postprocessable is a value (Java shares
// the object between the queue, the stack and pickEdge's result, which only pickEdge changes,
// right before each use); the set of finished blocks is keyed by each root's identity hash,
// drawn where Java hashes the node; the assertions are left out (GWT compiles them away);
// getOther's IllegalArgumentException, unreachable (every edge is one of the node's own), is a
// panic.

use std::collections::VecDeque;

use crate::alg::layered::graph::{EdgeId, LGraphArena, NodeId};
use crate::alg::layered::p4nodes::bk::bk_aligned_layout::{
    idx, BKAlignedLayout, HDirection, VDirection,
};
use crate::alg::layered::p4nodes::bk::neighborhood_information::NeighborhoodInformation;
use crate::error::ElkError;
use crate::java::lang::object::IdentityKey;
use crate::java::util::HashSet;

/// `THRESHOLD`.
const THRESHOLD: f64 = f64::MAX;

/// The subclass of `ThresholdStrategy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `NullThresholdStrategy`: the classic compaction of the original algorithm, with a
    /// threshold that has no effect.
    Null,
    /// `SimpleThresholdStrategy`: computes a threshold only for the first and last node of a
    /// block, picking the first valid edge it finds.
    Simple,
}

/// `Postprocessable`: a unit to be post-processed.
#[derive(Clone, Copy, Debug)]
struct Postprocessable {
    /// `free`: the node whose block can potentially be moved.
    free: NodeId,
    /// `isRoot`: whether `free` is the root node of its block.
    is_root: bool,
    /// `hasEdges`: whether `free` has edges.
    has_edges: bool,
    /// `edge`: the edge that was selected to be straightened.
    edge: Option<EdgeId>,
}

impl Postprocessable {
    /// `new Postprocessable(free, isRoot)`.
    fn new(free: NodeId, is_root: bool) -> Self {
        Postprocessable {
            free,
            is_root,
            has_edges: false,
            edge: None,
        }
    }
}

/// `ThresholdStrategy`.
#[derive(Debug)]
pub struct ThresholdStrategy {
    kind: Kind,
    /// `blockFinished`: the blocks that have been completely placed, by root.
    block_finished: HashSet<IdentityKey<NodeId>>,
    /// `postProcessablesQueue`: blocks postponed during compaction.
    post_processables_queue: VecDeque<Postprocessable>,
    /// `postProcessablesStack`: postponed nodes, treated in reversed order.
    post_processables_stack: Vec<Postprocessable>,
}

impl ThresholdStrategy {
    /// `new NullThresholdStrategy()` or `new SimpleThresholdStrategy()`.
    pub fn new(kind: Kind) -> Self {
        ThresholdStrategy {
            kind,
            block_finished: HashSet::new(),
            post_processables_queue: VecDeque::new(),
            post_processables_stack: Vec::new(),
        }
    }

    /// `init(theBal, theNi)`: resets the internal state.
    pub fn init(&mut self) {
        self.block_finished.clear();
        self.post_processables_queue.clear();
        self.post_processables_stack.clear();
    }

    /// `finishBlock(n)`: marks the block of root `n` as completely placed.
    pub fn finish_block(&mut self, g: &LGraphArena, n: NodeId) {
        self.block_finished.insert(g.node_key(n));
    }

    /// `calculateThreshold(oldThresh, blockRoot, currentNode)`: a bound that would let one more
    /// edge be drawn straight.
    pub fn calculate_threshold(
        &mut self,
        g: &LGraphArena,
        bal: &mut BKAlignedLayout,
        old_thresh: f64,
        block_root: NodeId,
        current_node: NodeId,
    ) -> Result<f64, ElkError> {
        match self.kind {
            Kind::Null => {
                if bal.vdir == Some(VDirection::Up) {
                    // new value calculated using min(a,thresh) --> thresh = +infty has no effect
                    Ok(f64::INFINITY)
                } else {
                    Ok(f64::NEG_INFINITY)
                }
            }
            Kind::Simple => {
                self.simple_calculate_threshold(g, bal, old_thresh, block_root, current_node)
            }
        }
    }

    /// `postProcess()`: handles the nodes marked as having potential to lead to further
    /// straight edges, after all blocks were placed.
    pub fn post_process(
        &mut self,
        g: &LGraphArena,
        bal: &mut BKAlignedLayout,
        ni: &NeighborhoodInformation,
    ) -> Result<(), ElkError> {
        match self.kind {
            Kind::Null => Ok(()),
            Kind::Simple => self.simple_post_process(g, bal, ni),
        }
    }

    /// `SimpleThresholdStrategy.calculateThreshold`.
    fn simple_calculate_threshold(
        &mut self,
        g: &LGraphArena,
        bal: &mut BKAlignedLayout,
        old_thresh: f64,
        block_root: NodeId,
        current_node: NodeId,
    ) -> Result<f64, ElkError> {
        // just the root or last node of a block

        // Remember that for blocks with a single node both flags can be true
        let is_root = block_root == current_node;
        let is_last = bal.align_of(g, current_node) == block_root;

        if !(is_root || is_last) {
            return Ok(old_thresh);
        }

        // Remember two things:
        //  1) it is not guaranteed that adjacent nodes are already placed
        //  2) blocks can consist of a single node implying that the current
        //     node is both the root and the last node

        let mut t = old_thresh;
        if bal.hdir == Some(HDirection::Right) {
            if is_root {
                t = self.get_bound(g, bal, block_root, true)?;
            }
            if t.is_infinite() && is_last {
                t = self.get_bound(g, bal, current_node, false)?;
            }
        } else {
            // LEFT
            if is_root {
                t = self.get_bound(g, bal, block_root, true)?;
            }
            if t.is_infinite() && is_last {
                t = self.get_bound(g, bal, current_node, false)?;
            }
        }

        Ok(t)
    }

    /// `pickEdge(pp)`: the first edge of `pp.free` (into the block for a root, out of it for the
    /// last node, by direction) whose other end's block is finished; if there is none,
    /// `has_edges` says whether some edge might become valid later.
    fn pick_edge(&self, g: &LGraphArena, bal: &BKAlignedLayout, pp: &mut Postprocessable) {
        let edges = if pp.is_root {
            if bal.hdir == Some(HDirection::Right) {
                g.node_incoming_edges(pp.free)
            } else {
                g.node_outgoing_edges(pp.free)
            }
        } else if bal.hdir == Some(HDirection::Left) {
            g.node_incoming_edges(pp.free)
        } else {
            g.node_outgoing_edges(pp.free)
        };

        let mut has_edges = false;
        for e in edges {
            // ignore in-layer edges unless the block is solely connected by in-layer edges
            //  rationale: With self-loops and feedback edges it can happen that blocks contain
            //  only dummy nodes, thus are not connected to other blocks by non-inlayer edges. To
            //  avoid unnecessarily long edges in these cases, such blocks are allowed to be
            //  handled here as well (to shorten the edges)
            let only_dummies = bal.od[idx(g, bal.root_of(g, pp.free))];
            if !only_dummies && g.edge_is_in_layer_edge(e) {
                continue;
            }

            // in order to straighten 'e' the block represented by 'pp.free'
            // would have to be moved. However, since that block is already
            // part of a straightened edge, it cannot be moved again
            if bal.su[idx(g, bal.root_of(g, pp.free))] || bal.su[idx(g, bal.root_of(g, pp.free))] {
                continue;
            }

            has_edges = true;

            // if the other node does not have a position yet, ignore this edge
            let other_root = bal.root_of(g, get_other(g, e, pp.free));
            if self.block_finished.contains(&g.node_key(other_root)) {
                pp.has_edges = true;
                pp.edge = Some(e);
                return;
            }
        }

        // no edge picked
        pp.has_edges = has_edges;
        pp.edge = None;
    }

    /// `getBound(blockNode, isRoot)`: only for the root and last nodes of a block.
    fn get_bound(
        &mut self,
        g: &LGraphArena,
        bal: &mut BKAlignedLayout,
        block_node: NodeId,
        is_root: bool,
    ) -> Result<f64, ElkError> {
        let invalid = if bal.vdir == Some(VDirection::Up) {
            f64::INFINITY
        } else {
            f64::NEG_INFINITY
        };

        let mut pick = Postprocessable::new(block_node, is_root);
        self.pick_edge(g, bal, &mut pick);

        // if edges exist but we couldn't find a good one
        if pick.edge.is_none() && pick.has_edges {
            self.post_processables_queue.push_back(pick);
            return Ok(invalid);
        } else if let Some(edge) = pick.edge {
            let threshold;
            let left = g[edge].source.expect("a source");
            let right = g[edge].target.expect("a target");

            if is_root {
                // We handle the root (first) node of a block here
                let root_port = if bal.hdir == Some(HDirection::Right) {
                    right
                } else {
                    left
                };
                let other_port = if bal.hdir == Some(HDirection::Right) {
                    left
                } else {
                    right
                };

                let other_node = g[other_port].owner.expect("a node");
                let root_node = g[root_port].owner.expect("a node");
                let other_root = bal.root_of(g, other_node);
                threshold = bal.y_of(g, other_root)?
                    + bal.inner_shift_of(g, other_node)?
                    + g[other_port].pos.y
                    + g[other_port].anchor.y
                    // root node
                    - bal.inner_shift_of(g, root_node)?
                    - g[root_port].pos.y
                    - g[root_port].anchor.y;
            } else {
                // ... and the last node of a block here
                let root_port = if bal.hdir == Some(HDirection::Left) {
                    right
                } else {
                    left
                };
                let other_port = if bal.hdir == Some(HDirection::Left) {
                    left
                } else {
                    right
                };

                let other_node = g[other_port].owner.expect("a node");
                let root_node = g[root_port].owner.expect("a node");
                threshold = bal.y_of(g, bal.root_of(g, other_node))?
                    + bal.inner_shift_of(g, other_node)?
                    + g[other_port].pos.y
                    + g[other_port].anchor.y
                    // root node
                    - bal.inner_shift_of(g, root_node)?
                    - g[root_port].pos.y
                    - g[root_port].anchor.y;
            }

            // we are not allowed to move this block anymore
            // in order to straighten another edge
            let left_root = bal.root_of(g, g[left].owner.expect("a node"));
            bal.su[idx(g, left_root)] = true;
            let right_root = bal.root_of(g, g[right].owner.expect("a node"));
            bal.su[idx(g, right_root)] = true;

            return Ok(threshold);
        }
        Ok(invalid)
    }

    /// `SimpleThresholdStrategy.postProcess`.
    fn simple_post_process(
        &mut self,
        g: &LGraphArena,
        bal: &mut BKAlignedLayout,
        ni: &NeighborhoodInformation,
    ) -> Result<(), ElkError> {
        // try original iteration order
        while let Some(mut pp) = self.post_processables_queue.pop_front() {
            // first is the node, second whether it is regarded as root
            self.pick_edge(g, bal, &mut pp);

            let Some(edge) = pp.edge else {
                continue;
            };

            // ignore in-layer edges
            let only_dummies = bal.od[idx(g, bal.root_of(g, pp.free))];
            if !only_dummies && g.edge_is_in_layer_edge(edge) {
                continue;
            }

            // try to straighten the edge ...
            let moved = process(g, bal, ni, &pp)?;
            // if it wasn't possible try again later in the opposite iteration direction
            if !moved {
                self.post_processables_stack.push(pp);
            }
        }

        // reversed iteration order
        while let Some(pp) = self.post_processables_stack.pop() {
            process(g, bal, ni, &pp)?;
        }
        Ok(())
    }
}

/// `SimpleThresholdStrategy.process(pp)`: tries to straighten `pp`'s edge by moving the block of
/// `pp.free`; whether it moved.
fn process(
    g: &LGraphArena,
    bal: &mut BKAlignedLayout,
    ni: &NeighborhoodInformation,
    pp: &Postprocessable,
) -> Result<bool, ElkError> {
    let edge = pp.edge.expect("an edge picked");
    let source = g[edge].source.expect("a source");
    let target = g[edge].target.expect("a target");
    let fix = if g[source].owner == Some(pp.free) {
        target
    } else {
        source
    };
    let block = if g[source].owner == Some(pp.free) {
        source
    } else {
        target
    };
    let block_node = g[block].owner.expect("a node");

    // t has to be the root node of a different block
    let delta = bal.calculate_delta(g, fix, block)?;

    if delta > 0.0 && delta < THRESHOLD {
        // target y larger than source y --> shift upwards?
        let available_space = bal.check_space_above(g, block_node, delta, ni)?;
        bal.shift_block(g, block_node, -available_space)?;
        return Ok(available_space > 0.0);
    } else if delta < 0.0 && -delta < THRESHOLD {
        // direction is up, we possibly shifted some blocks too far upward
        // for an edge to be straight, so check if we can shift down again
        let available_space = bal.check_space_below(g, block_node, -delta, ni)?;
        bal.shift_block(g, block_node, available_space)?;
        return Ok(available_space > 0.0);
    }

    Ok(false)
}

/// `getOther(edge, n)`: for an edge `(o, n)`, `o`.
fn get_other(g: &LGraphArena, edge: EdgeId, n: NodeId) -> NodeId {
    let source = g[g[edge].source.expect("a source")].owner;
    let target = g[g[edge].target.expect("a target")].owner;
    if source == Some(n) {
        target.expect("a node")
    } else if target == Some(n) {
        source.expect("a node")
    } else {
        panic!("java.lang.IllegalArgumentException: Node is neither source nor target of edge")
    }
}
