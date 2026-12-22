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
// BKCompactor.java and ICompactor.java. Changes: ICompactor, whose only implementation this is,
// is not a trait; the graph and the neighbourhood information are passed to each method; the
// class graph's nodes live in a vector (ClassNodeId) that each compaction empties, as Java
// drops them with sinkNodes.clear(); sinkNodes is GWT's HashMap keyed by each sink's identity
// hash, drawn where Java hashes the node; Lists.reverse is a reversed iteration; the queue of
// sinks is a VecDeque; unboxing a null Double throws NullPointerException as in elkjs, so the
// methods return a Result.

use std::collections::VecDeque;
use std::rc::Rc;

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId};
use crate::alg::layered::options::edge_straightening_strategy::EdgeStraighteningStrategy;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::spacings::Spacings;
use crate::alg::layered::p4nodes::bk::bk_aligned_layout::{
    idx, BKAlignedLayout, HDirection, VDirection,
};
use crate::alg::layered::p4nodes::bk::neighborhood_information::NeighborhoodInformation;
use crate::alg::layered::p4nodes::bk::threshold_strategy::{Kind, ThresholdStrategy};
use crate::error::ElkError;
use crate::java::lang::double::double_value;
use crate::java::lang::math;
use crate::java::lang::object::IdentityKey;
use crate::java::util::HashMap;

/// A node of the class graph, by its index in [`BKCompactor`]'s vector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ClassNodeId(usize);

/// `ClassNode`: a node of the class graph.
#[derive(Debug)]
struct ClassNode {
    /// `classShift`.
    class_shift: Option<f64>,
    /// `node`.
    node: NodeId,
    /// `outgoing`.
    outgoing: Vec<ClassEdge>,
    /// `indegree`.
    indegree: i32,
}

/// `ClassEdge`: an edge of the class graph, with the separation required between the classes.
#[derive(Clone, Copy, Debug)]
struct ClassEdge {
    /// `separation`.
    separation: f64,
    /// `target`.
    target: ClassNodeId,
}

/// `BKCompactor`: block placement (`ICompactor`). As opposed to the original compaction, where
/// possible it favours additional straight edges over compactness.
#[derive(Debug)]
pub struct BKCompactor {
    /// `layeredGraph`.
    layered_graph: GraphId,
    /// `threshStrategy`.
    thresh_strategy: ThresholdStrategy,
    /// `spacings`.
    spacings: Rc<Spacings>,
    /// `sinkNodes`: the class graph, by sink node.
    sink_nodes: HashMap<IdentityKey<NodeId>, ClassNodeId>,
    /// The class nodes `sink_nodes` refers to.
    class_nodes: Vec<ClassNode>,
}

impl BKCompactor {
    /// `new BKCompactor(layeredGraph, ni)`.
    pub fn new(g: &LGraphArena, layered_graph: GraphId) -> Self {
        let spacings = g[layered_graph]
            .props
            .get_opt(InternalProperties::SPACINGS)
            .expect("spacings");

        // configure the requested threshold strategy
        let thresh_strategy = if g[layered_graph]
            .props
            .get(LayeredOptions::NODE_PLACEMENT_BK_EDGE_STRAIGHTENING)
            == EdgeStraighteningStrategy::ImproveStraightness
        {
            ThresholdStrategy::new(Kind::Simple)
        } else {
            // mimics the original compaction strategy without additional straightening
            ThresholdStrategy::new(Kind::Null)
        };
        BKCompactor {
            layered_graph,
            thresh_strategy,
            spacings,
            sink_nodes: HashMap::new(),
            class_nodes: Vec::new(),
        }
    }

    /// `horizontalCompaction(bal)`: places every block, then shifts the classes towards each
    /// other where there is room.
    pub fn horizontal_compaction(
        &mut self,
        g: &LGraphArena,
        ni: &NeighborhoodInformation,
        bal: &mut BKAlignedLayout,
    ) -> Result<(), ElkError> {
        // Initialize fields with basic values, partially depending on the direction
        for &layer in &g[self.layered_graph].layers {
            for &node in &g[layer].nodes {
                bal.sink[idx(g, node)] = Some(node);
                bal.shift[idx(g, node)] = Some(if bal.vdir == Some(VDirection::Up) {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                });
            }
        }
        // clear any previous sinks
        self.sink_nodes.clear();
        self.class_nodes.clear();

        // If the horizontal direction is LEFT, the layers are traversed from right to left, thus
        // a reverse iterator is needed (note that this does not change the original list of
        // layers)
        let mut layers = g[self.layered_graph].layers.clone();
        if bal.hdir == Some(HDirection::Left) {
            layers.reverse();
        }

        // init threshold strategy
        self.thresh_strategy.init();
        // mark all blocks as unplaced
        bal.y.fill(None);

        for &layer in &layers {
            // As with layers, we need a reversed iterator for blocks for different directions
            let mut nodes = g[layer].nodes.clone();
            if bal.vdir == Some(VDirection::Up) {
                nodes.reverse();
            }

            // Do an initial placement for all blocks
            for v in nodes {
                if bal.root_of(g, v) == v {
                    self.place_block(g, ni, v, bal)?;
                }
            }
        }

        // Try to compact classes by shifting them towards each other if there is space between
        // them. Other than the original algorithm we use a "class graph" here in conjunction
        // with a longest path layering based on previously calculated separations between any
        // pair of adjacent classes. This allows to have different node sizes and disconnected
        // graphs.
        self.place_classes(g, bal)?;

        // apply final coordinates
        for &layer in &layers {
            for &v in &g[layer].nodes {
                bal.y[idx(g, v)] = bal.y[idx(g, bal.root_of(g, v))];

                // If this is the root node of the block, check if the whole block can be shifted
                // to further compact the drawing (the block's non-root nodes will be processed
                // later by this loop and will thus use the updated y position calculated here)
                if v == bal.root_of(g, v) {
                    let sink_shift = double_value(bal.shift[idx(g, bal.sink_of(g, v))])?;

                    if (bal.vdir == Some(VDirection::Up) && sink_shift > f64::NEG_INFINITY)
                        || (bal.vdir == Some(VDirection::Down) && sink_shift < f64::INFINITY)
                    {
                        bal.y[idx(g, v)] = Some(bal.y_of(g, v)? + sink_shift);
                    }
                }
            }
        }

        // all blocks were placed, shift latecomers
        self.thresh_strategy.post_process(g, bal, ni)
    }

    /// `placeBlock(root, bal)`: places the block of `root` by going through every layer it
    /// occupies and moving the whole block up or down where it overlaps a block placed before.
    fn place_block(
        &mut self,
        g: &LGraphArena,
        ni: &NeighborhoodInformation,
        root: NodeId,
        bal: &mut BKAlignedLayout,
    ) -> Result<(), ElkError> {
        // Skip if the block was already placed
        if bal.y[idx(g, root)].is_some() {
            return Ok(());
        }

        // Initial placement
        // As opposed to the original algorithm we cannot rely on the fact that
        //  0.0 as initial block position is always feasible. This is due to
        //  the inside shift allowing for negative block positions in conjunction with
        //  a RIGHT (bottom-to-top) traversal direction. Computing the minimum with
        //  an initial position of 0.0 thus leads to wrong results.
        // The wrong behavior is documented in KIPRA-1426
        let mut is_initial_assignment = true;
        bal.y[idx(g, root)] = Some(0.0);

        // Iterate through block and determine, where the block can be placed (until we arrive
        // at the block's root node again)
        let mut current_node = root;
        let mut thresh = if bal.vdir == Some(VDirection::Down) {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        loop {
            let current_index_in_layer = ni.node_index[idx(g, current_node)];
            let current_layer = g[current_node].layer.expect("a layer");
            let current_layer_size = g[current_layer].nodes.len() as i32;

            // If the node is the top or bottom node of its layer, it can be placed safely since
            // it is the first to be placed in its layer. If it's not, we'll have to check its
            // neighbours
            if (bal.vdir == Some(VDirection::Down) && current_index_in_layer > 0)
                || (bal.vdir == Some(VDirection::Up)
                    && current_index_in_layer < (current_layer_size - 1))
            {
                // Get the node which is above / below the current node as well as the root of
                // its block
                let neighbor = if bal.vdir == Some(VDirection::Up) {
                    g[current_layer].nodes[(current_index_in_layer + 1) as usize]
                } else {
                    g[current_layer].nodes[(current_index_in_layer - 1) as usize]
                };
                let neighbor_root = bal.root_of(g, neighbor);

                // Ensure the neighbor was already placed
                self.place_block(g, ni, neighbor_root, bal)?;

                // calculate threshold value for additional straight edges
                // this call has to be _after_ place block, otherwise the
                // order of the elements in the postprocessing queue is wrong
                thresh =
                    self.thresh_strategy
                        .calculate_threshold(g, bal, thresh, root, current_node)?;

                // Note that the two nodes and their blocks form a unit called class in the
                // original algorithm. These are combinations of blocks which play a role in the
                // final compaction
                if bal.sink_of(g, root) == root {
                    bal.sink[idx(g, root)] = bal.sink[idx(g, neighbor_root)];
                }

                // Check if the blocks of the two nodes are members of the same class
                if bal.sink_of(g, root) == bal.sink_of(g, neighbor_root) {
                    // They are part of the same class

                    // The minimal spacing between the two nodes depends on their node type
                    let spacing = self.spacings.vertical_spacing(g, current_node, neighbor);

                    // Determine the block's final position
                    if bal.vdir == Some(VDirection::Up) {
                        let current_block_position = bal.y_of(g, root)?;
                        let new_position = bal.y_of(g, neighbor_root)?
                            + bal.inner_shift_of(g, neighbor)?
                            - g[neighbor].margin.top
                            - spacing
                            - g[current_node].margin.bottom
                            - g[current_node].size.y
                            - bal.inner_shift_of(g, current_node)?;

                        if is_initial_assignment {
                            is_initial_assignment = false;
                            bal.y[idx(g, root)] = Some(math::min(new_position, thresh));
                        } else {
                            bal.y[idx(g, root)] = Some(math::min(
                                current_block_position,
                                math::min(new_position, thresh),
                            ));
                        }
                    } else {
                        // DOWN
                        let current_block_position = bal.y_of(g, root)?;
                        let new_position = bal.y_of(g, neighbor_root)?
                            + bal.inner_shift_of(g, neighbor)?
                            + g[neighbor].size.y
                            + g[neighbor].margin.bottom
                            + spacing
                            + g[current_node].margin.top
                            - bal.inner_shift_of(g, current_node)?;

                        if is_initial_assignment {
                            is_initial_assignment = false;
                            bal.y[idx(g, root)] = Some(math::max(new_position, thresh));
                        } else {
                            bal.y[idx(g, root)] = Some(math::max(
                                current_block_position,
                                math::max(new_position, thresh),
                            ));
                        }
                    }
                } else {
                    // CLASSES

                    // They are not part of the same class. Compute how the two classes can be
                    // compacted later. Hence we determine a minimal required space between the
                    // two classes relative two the two class sinks.
                    let spacing = g[self.layered_graph]
                        .props
                        .get(LayeredOptions::SPACING_NODE_NODE);

                    let sink_node = self.get_or_create_class_node(g, bal.sink_of(g, root));
                    let neighbor_sink =
                        self.get_or_create_class_node(g, bal.sink_of(g, neighbor_root));

                    if bal.vdir == Some(VDirection::Up) {
                        //  possible setup:
                        //  root         --> currentNode
                        //  neighborRoot --> neighbor
                        let required_space = bal.y_of(g, root)?
                            + bal.inner_shift_of(g, current_node)?
                            + g[current_node].size.y
                            + g[current_node].margin.bottom
                            + spacing
                            - (bal.y_of(g, neighbor_root)? + bal.inner_shift_of(g, neighbor)?
                                - g[neighbor].margin.top);

                        // add an edge to the class graph
                        self.add_edge(sink_node, neighbor_sink, required_space);

                        // original algorithms procedure here:
                        // bal.shift[bal.sink[neighborRoot.id].id] =
                        // Math.max(bal.shift[bal.sink[neighborRoot.id].id], requiredSpace);
                    } else {
                        // DOWN
                        //  possible setup:
                        //  neighborRoot --> neighbor
                        //  root         --> currentNode
                        let required_space = bal.y_of(g, root)?
                            + bal.inner_shift_of(g, current_node)?
                            - g[current_node].margin.top
                            - bal.y_of(g, neighbor_root)?
                            - bal.inner_shift_of(g, neighbor)?
                            - g[neighbor].size.y
                            - g[neighbor].margin.bottom
                            - spacing;

                        // add an edge to the class graph
                        self.add_edge(sink_node, neighbor_sink, required_space);

                        // original algorithms procedure here:
                        // bal.shift[bal.sink[neighborRoot.id].id] =
                        // Math.min(bal.shift[bal.sink[neighborRoot.id].id], requiredSpace);
                    }
                }
            } else {
                thresh =
                    self.thresh_strategy
                        .calculate_threshold(g, bal, thresh, root, current_node)?;
            }

            // Get the next node in the block
            current_node = bal.align_of(g, current_node);
            if current_node == root {
                break;
            }
        }

        self.thresh_strategy.finish_block(g, root);
        Ok(())
    }

    /// `placeClasses(bal)`: propagates the classes' shifts through the class graph, longest-path
    /// fashion, and records each class's shift on its sink.
    fn place_classes(
        &mut self,
        g: &LGraphArena,
        bal: &mut BKAlignedLayout,
    ) -> Result<(), ElkError> {
        // collect sinks of the class graph
        let mut sinks: VecDeque<ClassNodeId> = VecDeque::new();
        for &n in self.sink_nodes.values() {
            if self.class_nodes[n.0].indegree == 0 {
                sinks.push_back(n);
            }
        }

        // propagate shifts in a longest path layering fashion
        while let Some(n) = sinks.pop_front() {
            // position the root of the class node tree
            if self.class_nodes[n.0].class_shift.is_none() {
                self.class_nodes[n.0].class_shift = Some(0.0);
            }

            for i in 0..self.class_nodes[n.0].outgoing.len() {
                let e = self.class_nodes[n.0].outgoing[i];
                let n_class_shift = self.class_nodes[n.0].class_shift;
                let target = &mut self.class_nodes[e.target.0];

                // initial position of a target does not depend on previous positions
                // (we need this as we cannot assume the top-most position to be 0)
                if target.class_shift.is_none() {
                    target.class_shift = Some(double_value(n_class_shift)? + e.separation);
                } else if bal.vdir == Some(VDirection::Down) {
                    target.class_shift = Some(math::min(
                        double_value(target.class_shift)?,
                        double_value(n_class_shift)? + e.separation,
                    ));
                } else {
                    target.class_shift = Some(math::max(
                        double_value(target.class_shift)?,
                        double_value(n_class_shift)? + e.separation,
                    ));
                }

                target.indegree -= 1;

                if target.indegree == 0 {
                    sinks.push_back(e.target);
                }
            }
        }

        // remember final shifts for all classes such that they
        // can be applied as absolute coordinates
        for &n in self.sink_nodes.values() {
            let class_node = &self.class_nodes[n.0];
            bal.shift[idx(g, class_node.node)] = class_node.class_shift;
        }
        Ok(())
    }

    /// `getOrCreateClassNode(sinkNode, bal)`.
    fn get_or_create_class_node(&mut self, g: &LGraphArena, sink_node: NodeId) -> ClassNodeId {
        let key = g.node_key(sink_node);
        if let Some(&node) = self.sink_nodes.get(&key) {
            return node;
        }
        let node = ClassNodeId(self.class_nodes.len());
        self.class_nodes.push(ClassNode {
            class_shift: None,
            node: sink_node,
            outgoing: Vec::new(),
            indegree: 0,
        });
        self.sink_nodes.insert(key, node);
        node
    }

    /// `ClassNode.addEdge(target, separation)`.
    fn add_edge(&mut self, source: ClassNodeId, target: ClassNodeId, separation: f64) {
        let se = ClassEdge { separation, target };
        self.class_nodes[target.0].indegree += 1;
        self.class_nodes[source.0].outgoing.push(se);
    }
}
