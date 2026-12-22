// Copyright (c) 2016 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/networksimplex/
// NetworkSimplex.java. Changes: the instance borrows its graph mutably; `execute` takes no
// progress monitor (it only reported progress); `Pair` is a tuple; `null` arrays and lists are
// empty, `None` or a flag (`cutvalue_is_null`); the exceptions of `enterEdge` and `exchange`, and
// the NullPointerException a missing edge raises, are panics. For speed, with the same results:
// `enterEdge` and `exchange` read the four postorder numbers of `isInHead` once per call (`Head`),
// `cutvalues` sums `cutvalue[toDetermine]` in a local and stores it after the loop (the same
// operations in the same order; nothing in the loop reads that entry), and the hot loops index
// the node and edge arenas directly.

use std::collections::VecDeque;

use super::n_edge::NEdgeId;
use super::n_graph::NGraph;
use super::n_node::NNodeId;
use crate::java::util::LinkedHashSet;

/// Empirically determined threshold when removing subtrees pays off.
const REMOVE_SUBTREES_THRESH: usize = 40;

/// Small value smaller than zero. Used to check whether cut values are small than zero and to
/// deal with imprecision of double computations.
const FUZZY_ST_ZERO: f64 = -1e-10;

/// The main class of the network simplex layerer component. It offers an algorithm to determine
/// an optimal layering of all nodes in the graph concerning a minimal length of all edges using
/// the network simplex algorithm described in
///
/// - Emden R. Gansner, Eleftherios Koutsofios, Stephen C. North, Kiem-Phong Vo, A technique for
///   drawing directed graphs. *Software Engineering* 19(3), pp. 214-230, 1993.
///
/// Precondition: the graph has no cycles.
/// Postcondition: all nodes have been assigned a layer such that edges connect only nodes from
/// layers with increasing indices.
pub struct NetworkSimplex<'g, O> {
    // configuration of this network simplex instance
    /// The number of nodes in each layer of a previous layering to be considered during
    /// `normalize()` and `balance(int[])`. That is, for an index `i`,
    /// `previousLayeringNodeCounts[i]` holds the number of nodes that are have previously been
    /// placed in layer `i`.
    previous_layering_node_counts: Option<Vec<i32>>,
    /// Whether to apply `balance(int[])`.
    balance: bool,
    /// A limit on the number of iterations.
    iteration_limit: i32,

    // ================================== Attributes ==============================================
    /// The graph all methods in this class operate on.
    graph: &'g mut NGraph<O>,

    /// An `ArrayList` containing all edges in the graph.
    edges: Vec<NEdgeId>,

    /// A `HashSet` containing all edges that are part of the spanning tree.
    tree_edges: LinkedHashSet<NEdgeId>,

    /// A `LinkedList` containing all source nodes of the graph, i.e. all nodes that have no
    /// incident incoming edges.
    sources: Vec<NNodeId>,

    /// A flag indicating whether a specified edge has been visited during DFS-traversal. This
    /// array has to be filled with `false` each time, before a DFS-based method is invoked.
    edge_visited: Vec<bool>,

    /// The current postorder traversal number used by `postorderTraversal()` to assign an unique
    /// traversal ID to each node.
    post_order: i32,

    /// The postorder traversal ID of each node determined by `postorderTraversal()`.
    po_id: Vec<i32>,

    /// The lowest postorder traversal ID of each nodes reachable through a node lower in the
    /// traversal tree determined by `postorderTraversal`.
    lowest_po_id: Vec<i32>,

    /// The cut value of every edge defined as follows: If the edge is deleted, the spanning tree
    /// breaks into two connected components, the head component containing the target node of
    /// the edge and the tail component containing the source node of the edge. The cut value is
    /// the sum of the weight (here `1`) of all edges going from the tail to the head component,
    /// including the tree edge, minus the sum of the weights of all edges from the head to the
    /// tail component.
    cutvalue: Vec<f64>,
    /// Whether the Java field `cutvalue` is `null` (before `initialize`, after `dispose`).
    cutvalue_is_null: bool,

    /// Nodes that are part of subtrees of the graph. They will be removed prior to the actual
    /// execution of the network simplex since positioning them with minimal edge length is
    /// trivial.
    subtree_nodes_stack: VecDeque<(NNodeId, NEdgeId)>,
}

impl<'g, O> NetworkSimplex<'g, O> {
    /// A new instance of the network simplex algorithm for `graph`.
    pub fn for_graph(graph: &'g mut NGraph<O>) -> Self {
        NetworkSimplex {
            previous_layering_node_counts: None,
            balance: false,
            iteration_limit: i32::MAX,
            graph,
            edges: Vec::new(),
            tree_edges: LinkedHashSet::new(),
            sources: Vec::new(),
            edge_visited: Vec::new(),
            post_order: 0,
            po_id: Vec::new(),
            lowest_po_id: Vec::new(),
            cutvalue: Vec::new(),
            cutvalue_is_null: true,
            subtree_nodes_stack: VecDeque::new(),
        }
    }

    /// It balances the layering concerning its width, i.e. the number of nodes in each layer. If
    /// the graph allows multiple optimal layerings regarding a minimal edge length, this method
    /// moves separate nodes to a layer with a minimal amount of currently contained nodes with
    /// respect to the retention of feasibility and optimality of the given layering.
    pub fn with_balancing(mut self, do_balance: bool) -> Self {
        self.balance = do_balance;
        self
    }

    /// Previously layered nodes may become relevant when moving nodes to layers with fewer nodes
    /// during balancing. `None` is Java's `null`.
    pub fn with_previous_layering(mut self, consider_previous_layering: Option<Vec<i32>>) -> Self {
        self.previous_layering_node_counts = consider_previous_layering;
        self
    }

    /// Since there is a theoretical possibility that the network simplex does not terminate
    /// Gansner et al. propose to incorporate an iteration limit. However, in practice this
    /// shouldn't happen.
    pub fn with_iteration_limit(mut self, limit: i32) -> Self {
        self.iteration_limit = limit;
        self
    }

    // =============================== Initialization Methods =====================================

    /// Helper method for the network simplex layerer. It instantiates all necessary attributes
    /// for the execution of the network simplex layerer and initializes them with their default
    /// values. All edges in the connected component given by the input argument will be
    /// determined, as well as the number of incoming and outgoing edges of each node. All sinks
    /// and source nodes in the connected component identified in this step will be added to
    /// `sinks`, respectively `sources`.
    fn initialize(&mut self) {
        // initialize node attributes
        let num_nodes = self.graph.nodes.len();
        for i in 0..num_nodes {
            let n = self.graph.nodes[i];
            self.graph.node_mut(n).tree_node = false;
        }
        self.po_id = vec![0; num_nodes];
        self.lowest_po_id = vec![0; num_nodes];
        self.sources = Vec::new();

        // determine edges and re-index nodes
        let mut the_edges = Vec::new();
        for index in 0..num_nodes {
            let node = self.graph.nodes[index];
            let n = self.graph.node_mut(node);
            n.internal_id = index;
            // add node to sinks, resp. sources
            if n.incoming_edges().is_empty() {
                self.sources.push(node);
            }
            the_edges.extend_from_slice(n.outgoing_edges().as_slice());
        }
        // re-index edges
        for (counter, &edge) in the_edges.iter().enumerate() {
            let e = self.graph.edge_mut(edge);
            e.internal_id = counter;
            e.tree_edge = false;
        }
        // initialize edge attributes
        let num_edges = the_edges.len();
        if self.cutvalue_is_null || self.cutvalue.len() < num_edges {
            self.cutvalue = vec![0.0; num_edges];
            self.cutvalue_is_null = false;
            self.edge_visited = vec![false; num_edges];
        } else {
            self.edge_visited.fill(false);
        }
        self.edges = the_edges;
        // we iterate over this set, thus we have to use a linked hash set
        // to get a deterministic iteration order
        self.tree_edges = LinkedHashSet::new();
        self.post_order = 1;
    }

    /// Release all created resources.
    fn dispose(&mut self) {
        self.cutvalue = Vec::new();
        self.cutvalue_is_null = true;
        self.edges = Vec::new();
        self.tree_edges = LinkedHashSet::new();
        self.edge_visited = Vec::new();
        self.lowest_po_id = Vec::new();
        self.po_id = Vec::new();
        self.sources = Vec::new();
        self.subtree_nodes_stack = VecDeque::new();
    }

    fn po_id(&self, node: NNodeId) -> i32 {
        self.po_id[self.graph.node(node).internal_id]
    }

    fn lowest_po_id(&self, node: NNodeId) -> i32 {
        self.lowest_po_id[self.graph.node(node).internal_id]
    }

    /// The number of connected edges of `node`, refreshing its cache; the edges are then read by
    /// `NNode::cached_connected_edge`, as Java iterates the list `getConnectedEdges` returned.
    fn connected_edge_count(&mut self, node: NNodeId) -> usize {
        self.graph.node_mut(node).connected_edges().len()
    }

    fn connected_edge(&self, node: NNodeId, i: usize) -> NEdgeId {
        self.graph.node(node).cached_connected_edge(i)
    }

    // ============================== Network-Simplex Algorithm ===================================

    /// Determine the optimal layering.
    pub fn execute(&mut self) {
        if self.graph.nodes.is_empty() {
            return;
        }

        // reset any old layering
        for i in 0..self.graph.nodes.len() {
            let node = self.graph.nodes[i];
            self.graph.node_mut(node).layer = 0;
        }

        // remove leafs
        let remove_subtrees = self.graph.nodes.len() >= REMOVE_SUBTREES_THRESH;
        if remove_subtrees {
            self.remove_subtrees();
        }

        // init all the data structures we use
        self.initialize();
        // determine an initial feasible layering
        self.feasible_tree();
        // improve the initial layering until it is optimal
        let mut e = self.leave_edge();
        let mut iter = 0;
        while let Some(leave) = e {
            if iter >= self.iteration_limit {
                break;
            }
            // current layering is not optimal
            let enter = self.enter_edge(leave);
            self.exchange(leave, enter);
            e = self.leave_edge();
            iter += 1;
        }

        // re-attach leafs
        if remove_subtrees {
            self.reattach_subtrees();
        }

        // normalize and, if desired, balance
        //   both methods must work on the NNode#layer field
        if self.balance {
            let filling = self.normalize();
            self.balance(filling);
        } else {
            self.normalize();
        }

        // release the created resources
        self.dispose();
    }

    /// Recursively removes subtrees. In other words, removes leafs from the graph until no more
    /// leafs are present.
    fn remove_subtrees(&mut self) {
        self.subtree_nodes_stack = VecDeque::new();

        // find initial leafs
        let mut leafs: VecDeque<NNodeId> = VecDeque::new();
        for i in 0..self.graph.nodes.len() {
            let node = self.graph.nodes[i];
            if self.graph.node_mut(node).connected_edges().len() == 1 {
                leafs.push_back(node);
            }
        }

        // remove them from the graph like there's no tomorrow
        while let Some(node) = leafs.pop_front() {
            // was the edge already removed?
            if self.graph.node_mut(node).connected_edges().is_empty() {
                continue;
            }
            let edge = self.graph.node_mut(node).connected_edges()[0];
            let is_out_edge = !self.graph.node(node).outgoing_edges().is_empty();

            let other = self.graph.edge(edge).get_other(node);
            if is_out_edge {
                self.graph
                    .node_mut(other)
                    .incoming_edges_mut()
                    .remove(&edge);
            } else {
                self.graph
                    .node_mut(other)
                    .outgoing_edges_mut()
                    .remove(&edge);
            }

            if self.graph.node_mut(other).connected_edges().len() == 1 {
                leafs.push_back(other);
            }

            let leafy = (node, edge);
            self.subtree_nodes_stack.push_front(leafy);
            // remove the node from the graph's nodes
            if let Some(i) = self.graph.nodes.iter().position(|&n| n == node) {
                self.graph.nodes.remove(i);
            }
        }
    }

    /// Re-attaches the previously removed tree nodes. It is important that the nodes are
    /// re-attached in the opposite order than they were removed.
    fn reattach_subtrees(&mut self) {
        while let Some(leafy) = self.subtree_nodes_stack.pop_front() {
            let (node, edge) = leafy;

            let placed = self.graph.edge(edge).get_other(node);
            let (target, delta) = {
                let e = self.graph.edge(edge);
                (e.target, e.delta)
            };

            if target == node {
                self.graph.node_mut(placed).outgoing_edges_mut().add(edge);
                self.graph.node_mut(node).layer = self.graph.node(placed).layer + delta;
            } else {
                self.graph.node_mut(placed).incoming_edges_mut().add(edge);
                self.graph.node_mut(node).layer = self.graph.node(placed).layer - delta;
            }

            self.graph.nodes.push(node);
        }
    }

    /// Helper method for the network simplex layerer. It determines an initial feasible spanning
    /// tree of the graph. This graph will be tight by construction. For determination, an
    /// initial feasible tree is being computed. If all tree edges contained are tight (i.e. their
    /// minimal length corresponds with their actual length), a tight tree has already been
    /// found. If not, this method iteratively determines a non-tree edge incident to the tree
    /// with a minimal amount of slack (i.e. the edge with the lowest difference between its
    /// current and minimal length) and shifts all tree edges accordingly to shorten the edge to
    /// its minimal size. The edge has become tight and will be added to the spanning tree
    /// together with all tight edges leading to non-tree nodes as well. If all nodes of the graph
    /// are contained in the spanning tree, a tight tree has been found. A concluding computation
    /// of each edge's initial cut value takes place.
    fn feasible_tree(&mut self) {
        // determine initial layering
        let sources = std::mem::take(&mut self.sources);
        self.layering_topological_numbering(&sources);
        self.sources = sources;

        if !self.edges.is_empty() {
            self.edge_visited.fill(false);
            while self.tight_tree_dfs(self.graph.nodes[0]) < self.graph.nodes.len() as i32 {
                // some nodes are still not part of the tree
                let e = self
                    .minimal_slack()
                    .expect("NullPointerException: no edge leaves the tight tree");
                let (source, target, delta) = {
                    let edge = self.graph.edge(e);
                    (edge.source(), edge.target(), edge.delta)
                };
                let mut slack =
                    self.graph.node(target).layer - self.graph.node(source).layer - delta;
                if self.graph.node(target).tree_node {
                    slack = -slack;
                }

                // update tree
                for i in 0..self.graph.nodes.len() {
                    let node = self.graph.nodes[i];
                    let n = self.graph.node_mut(node);
                    if n.tree_node {
                        n.layer += slack;
                    }
                }
                self.edge_visited.fill(false);
            }
            // update tree-related attributes
            self.edge_visited.fill(false);
            self.postorder_traversal(self.graph.nodes[0]);
            self.cutvalues();
        }
    }

    /// Helper method for the network simplex layerer. It determines an (initial) feasible
    /// layering for the graph by traversing it by a minimal topological numbering, following
    /// outgoing edges from the given roots (the sources).
    fn layering_topological_numbering(&mut self, initial_root_nodes: &[NNodeId]) {
        // initialize the number of incident edges for each node
        let mut incident = vec![0i32; self.graph.nodes.len()];
        for &node in &self.graph.nodes {
            let n = self.graph.node(node);
            incident[n.internal_id] += n.incoming_edges().len() as i32;
        }

        let mut roots: VecDeque<NNodeId> = initial_root_nodes.iter().copied().collect();
        while let Some(node) = roots.pop_front() {
            let count = self.graph.node(node).outgoing_edges().len();
            for i in 0..count {
                let edge = *self.graph.node(node).outgoing_edges().get(i);
                let (target, delta) = {
                    let e = self.graph.edge(edge);
                    (e.target(), e.delta)
                };
                let node_layer = self.graph.node(node).layer;
                let t = self.graph.node_mut(target);
                t.layer = t.layer.max(node_layer + delta);
                incident[t.internal_id] -= 1;
                if incident[t.internal_id] == 0 {
                    roots.push_back(target);
                }
            }
        }
    }

    /// Helper method for the network simplex layerer. It determines the length of the currently
    /// shortest incoming or outgoing edge of the input node: a pair of the length of the
    /// shortest incoming (first element) and outgoing edge (second element) incident to the
    /// input node or `-1` as the length, if no such edge is incident.
    fn minimal_span(&mut self, node: NNodeId) -> (i32, i32) {
        let mut min_span_out = i32::MAX;
        let mut min_span_in = i32::MAX;
        let mut current_span;

        let count = self.connected_edge_count(node);
        for i in 0..count {
            let edge = self.connected_edge(node, i);
            let (source, target) = {
                let e = self.graph.edge(edge);
                (e.source(), e.target())
            };
            current_span = self.graph.node(target).layer - self.graph.node(source).layer;
            if target == node && current_span < min_span_in {
                min_span_in = current_span;
            } else if current_span < min_span_out {
                min_span_out = current_span;
            }
        }

        if min_span_in == i32::MAX {
            min_span_in = -1;
        }
        if min_span_out == i32::MAX {
            min_span_out = -1;
        }

        (min_span_in, min_span_out)
    }

    /// Helper method for the network simplex layerer. It determines a DFS-subtree of the graph
    /// by traversing tight edges only (i.e. edges whose current length matches their minimal
    /// length in the layering) and returns the number of nodes in this. If this number is equal
    /// to the total number of nodes in the graph, a tight spanning tree has been determined.
    fn tight_tree_dfs(&mut self, node: NNodeId) -> i32 {
        let mut node_count = 1;
        self.graph.node_mut(node).tree_node = true;
        let mut opposite;
        let count = self.connected_edge_count(node);
        for i in 0..count {
            let edge = self.connected_edge(node, i);
            let internal_id = self.graph.edge(edge).internal_id;
            if !self.edge_visited[internal_id] {
                self.edge_visited[internal_id] = true;
                opposite = self.graph.edge(edge).get_other(node);
                let e = self.graph.edge(edge);
                if e.tree_edge {
                    // edge is a tree edge already: follow this path
                    node_count += self.tight_tree_dfs(opposite);
                } else if !self.graph.node(opposite).tree_node
                    && e.delta
                        == self.graph.node(e.target()).layer - self.graph.node(e.source()).layer
                {
                    // edge is a tight non-tree edge
                    self.graph.edge_mut(edge).tree_edge = true;
                    self.tree_edges.insert(edge);
                    node_count += self.tight_tree_dfs(opposite);
                }
            }
        }
        node_count
    }

    /// Helper method for the network simplex layerer. It returns the non-tree edge incident on
    /// the tree and incident to a non-tree node with a minimal amount of slack (i.e. an edge with
    /// the lowest difference between its current and minimal length) or `None`, if no such edge
    /// exists. Note, that the returned edge's slack is never `0`, since otherwise, the edge would
    /// be a tree-edge.
    fn minimal_slack(&self) -> Option<NEdgeId> {
        let mut min_slack = i32::MAX;
        let mut min_slack_edge = None;
        let mut cur_slack;
        for &edge in &self.edges {
            let e = self.graph.edge(edge);
            let source = self.graph.node(e.source());
            let target = self.graph.node(e.target());
            if source.tree_node ^ target.tree_node {
                // edge is non-tree edge and incident on the tree
                cur_slack = target.layer - source.layer - e.delta;
                if cur_slack < min_slack {
                    min_slack = cur_slack;
                    min_slack_edge = Some(edge);
                }
            }
        }
        min_slack_edge
    }

    /// Helper method for the network simplex layerer. It performs a postorder DFS-traversal of
    /// the graph beginning with the input node. Each node will be assigned a unique traversal ID,
    /// which will be stored in `po_id`. Furthermore, the lowest postorder traversal ID of any
    /// node in a descending path relative to the input node will be computed and stored in
    /// `lowest_po_id`, which is also the return value of this method.
    fn postorder_traversal(&mut self, node: NNodeId) -> i32 {
        let mut lowest = i32::MAX;
        let count = self.connected_edge_count(node);
        for i in 0..count {
            let (nodes, edges) = self.graph.stores();
            let e = &edges[nodes[node.0].all_edges[i].0];
            if e.tree_edge && !self.edge_visited[e.internal_id] {
                self.edge_visited[e.internal_id] = true;
                let other = e.get_other(node);
                lowest = lowest.min(self.postorder_traversal(other));
            }
        }
        let internal_id = self.graph.node(node).internal_id;
        self.po_id[internal_id] = self.post_order;
        self.lowest_po_id[internal_id] = lowest.min(self.post_order);
        self.post_order += 1;
        self.lowest_po_id[internal_id]
    }

    /// Helper method for the the network simplex layerer. It determines, whether an node is part
    /// of the head component of the given edge defined as follows: If the input edge is deleted,
    /// the spanning tree breaks into to connected components. The head component is that
    /// component, which contains the edge's target node, and the tail component is the
    /// component, which contains the edge's source node. Note that a node either belongs to the
    /// head or tail component. Therefore, if the node is not part of the head component, it must
    /// be part of the tail component and vice versa.
    fn is_in_head(&self, node: NNodeId, edge: NEdgeId) -> bool {
        self.head_of(edge).contains(self.po_id(node))
    }

    /// The postorder numbers `is_in_head` compares a node's with, read once per edge.
    fn head_of(&self, edge: NEdgeId) -> Head {
        let source = self.graph.edge(edge).source();
        let target = self.graph.edge(edge).target();
        Head {
            lowest_source: self.lowest_po_id(source),
            source: self.po_id(source),
            lowest_target: self.lowest_po_id(target),
            target: self.po_id(target),
        }
    }

    /// Helper method for the network simplex layerer. It determines the cut value of each tree
    /// edge, which is defined as follows: If the edge is deleted, the spanning tree breaks into
    /// two connected components, the head component containing the target node of the edge and
    /// the tail component containing the source node of the edge. The cut value is the sum of
    /// the weights of all edges going from the tail to the head component, including the tree
    /// edge itself, minus the sum of the weights of all edges from the head to the tail
    /// component.
    fn cutvalues(&mut self) {
        let (graph_nodes, nodes, edges) = self.graph.split_mut();
        let cutvalue: &mut [f64] = &mut self.cutvalue;
        // determine incident tree edges for each node
        let mut leafs = Vec::new();
        let mut tree_edge_count;
        for &node in graph_nodes {
            let n = &mut nodes[node.0];
            tree_edge_count = 0;
            n.unknown_cutvalues.clear();
            n.connected_edges();
            for &edge in &n.all_edges {
                if edges[edge.0].tree_edge {
                    n.unknown_cutvalues.push(edge);
                    tree_edge_count += 1;
                }
            }
            if tree_edge_count == 1 {
                leafs.push(node);
            }
        }

        // determine cut values
        let mut to_determine;
        let (mut source, mut target);
        for &leaf in &leafs {
            let mut node = leaf;
            while nodes[node.0].unknown_cutvalues.len() == 1 {
                // one tree edge with undetermined cut value is incident
                to_determine = nodes[node.0].unknown_cutvalues[0];
                let td = &edges[to_determine.0];
                // cutvalue[toDetermine], kept in a local while the loop below changes it
                let mut td_cutvalue = td.weight;
                source = td.source;
                target = td.target;
                let n = &mut nodes[node.0];
                n.connected_edges();
                for &edge in &n.all_edges {
                    if edge != to_determine {
                        let e = &edges[edge.0];
                        if e.tree_edge {
                            // edge is tree edge
                            if source == e.source || target == e.target {
                                // edge has not the same direction as toDetermine
                                td_cutvalue -= cutvalue[e.internal_id] - e.weight;
                            } else {
                                td_cutvalue += cutvalue[e.internal_id] - e.weight;
                            }
                        } else {
                            // edge is non-tree edge
                            if node == source {
                                if e.source == node {
                                    td_cutvalue += e.weight;
                                } else {
                                    td_cutvalue -= e.weight;
                                }
                            } else if e.source == node {
                                td_cutvalue -= e.weight;
                            } else {
                                td_cutvalue += e.weight;
                            }
                        }
                    }
                }
                cutvalue[td.internal_id] = td_cutvalue;

                // remove edge from 'unknownCutvalues'
                remove_first(&mut nodes[source.0].unknown_cutvalues, to_determine);
                remove_first(&mut nodes[target.0].unknown_cutvalues, to_determine);

                // proceed with next node
                if source == node {
                    node = td.target;
                } else {
                    node = td.source;
                }
            }
        }
    }

    /// Helper method for the network simplex layerer. It returns a tree edge with a negative cut
    /// value or `None`, if no such edge exists, meaning that the current layer assignment of all
    /// nodes is optimal. Note, that this method returns any edge with a negative cut value. A
    /// special preference to an edge with lowest value will not be given.
    fn leave_edge(&self) -> Option<NEdgeId> {
        let (_, edges) = self.graph.stores();
        let cutvalue: &[f64] = &self.cutvalue;
        for &edge in self.tree_edges.iter() {
            let e = &edges[edge.0];
            if e.tree_edge && cutvalue[e.internal_id] < FUZZY_ST_ZERO {
                return Some(edge);
            }
        }
        None
    }

    /// Helper method for the network simplex layerer. It determines an non-tree edge to replace
    /// the given tree edge in the spanning tree. All edges going from the head component to the
    /// tail component of the edge will be considered. The edge with a minimal amount of slack
    /// (i.e. the lowest difference between its current to its minimal length) will be returned.
    ///
    /// # Panics
    ///
    /// If the input edge is not a tree edge (Java's `IllegalArgumentException`).
    fn enter_edge(&self, leave: NEdgeId) -> Option<NEdgeId> {
        if !self.graph.edge(leave).tree_edge {
            panic!("The input edge is not a tree edge.");
        }

        let mut replace = None;
        let mut rep_slack = i32::MAX;
        let mut slack;
        let (mut source, mut target);
        let head = self.head_of(leave);
        let (nodes, edges) = self.graph.stores();
        let po_id: &[i32] = &self.po_id;
        for &edge in &self.edges {
            let e = &edges[edge.0];
            source = &nodes[e.source.0];
            target = &nodes[e.target.0];
            if head.contains(po_id[source.internal_id]) && !head.contains(po_id[target.internal_id])
            {
                // edge is to consider
                slack = target.layer - source.layer - e.delta;
                if slack < rep_slack {
                    rep_slack = slack;
                    replace = Some(edge);
                }
            }
        }
        replace
    }

    /// Helper method for the network simplex layerer. It exchanges the tree-edge `leave` by the
    /// non-tree edge `enter` and updates all values based on the tree (i.e. performs a new
    /// postorder DFS-traversal and updates the cut values).
    ///
    /// # Panics
    ///
    /// If either `leave` is no tree edge or `enter` is a tree edge already (Java's
    /// `IllegalArgumentException`), or `enter` is missing (Java's `NullPointerException`).
    fn exchange(&mut self, leave: NEdgeId, enter: Option<NEdgeId>) {
        if !self.graph.edge(leave).tree_edge {
            panic!("Given leave edge is no tree edge.");
        }
        let enter = enter.expect("NullPointerException: no edge to enter the tree");
        if self.graph.edge(enter).tree_edge {
            panic!("Given enter edge is a tree edge already.");
        }

        // update tree
        self.graph.edge_mut(leave).tree_edge = false;
        self.tree_edges.remove(&leave);
        self.graph.edge_mut(enter).tree_edge = true;
        self.tree_edges.insert(enter);
        let (enter_source, enter_target, enter_delta) = {
            let e = self.graph.edge(enter);
            (e.source(), e.target(), e.delta)
        };
        let mut delta =
            self.graph.node(enter_target).layer - self.graph.node(enter_source).layer - enter_delta;
        if !self.is_in_head(enter_target, leave) {
            delta = -delta;
        }
        let head = self.head_of(leave);
        let (graph_nodes, nodes, _) = self.graph.split_mut();
        let po_id: &[i32] = &self.po_id;
        for &node in graph_nodes {
            let n = &mut nodes[node.0];
            if !head.contains(po_id[n.internal_id]) {
                n.layer += delta;
            }
        }

        // TODO it should be possible to do this incrementally right?
        // update tree-based values
        self.post_order = 1;
        self.edge_visited.fill(false);
        self.postorder_traversal(self.graph.nodes[0]);
        self.cutvalues();
    }

    /// Helper method for the network simplex layerer. It normalizes the layering, i.e.
    /// determines the lowest layer assigned to a node and shifts all nodes up or down in the
    /// layers accordingly. After termination, the lowest layer assigned to a node will be zeroth
    /// (and therefore first) layer. This method returns an integer array indicating how many
    /// nodes are assigned to which layer. Note that the total number of layers necessary to layer
    /// the graph is indicated thereby, which is the size if the array.
    fn normalize(&mut self) -> Vec<i32> {
        // determine lowest assigned layer and layer count
        let mut highest = i32::MIN;
        let mut lowest = i32::MAX;
        for &node in &self.graph.nodes {
            let layer = self.graph.node(node).layer;
            lowest = lowest.min(layer);
            highest = highest.max(layer);
        }
        // normalize and determine layer filling
        let mut filling = vec![0i32; (highest - lowest + 1) as usize];
        for i in 0..self.graph.nodes.len() {
            let node = self.graph.nodes[i];
            let n = self.graph.node_mut(node);
            n.layer -= lowest;
            filling[n.layer as usize] += 1;
        }

        // also consider nodes of already layered connected components
        let mut layer_id = 0;
        if let Some(previous) = &self.previous_layering_node_counts {
            for &node_cnt_in_layer in previous {
                filling[layer_id] += node_cnt_in_layer;
                layer_id += 1;
                if filling.len() == layer_id {
                    break;
                }
            }
        }
        filling
    }

    /// Helper method for the network simplex layerer. It balances the layering concerning its
    /// width, i.e. the number of nodes in each layer. If the graph allows multiple optimal
    /// layerings regarding a minimal edge length, this method moves separate nodes to a layer
    /// with a minimal amount of currently contained nodes with respect to the retention of
    /// feasibility and optimality of the given layering.
    fn balance(&mut self, mut filling: Vec<i32>) {
        // determine possible layers
        let mut new_layer;
        let mut range;
        for n in 0..self.graph.nodes.len() {
            let node = self.graph.nodes[n];
            if self.graph.node(node).incoming_edges().len()
                == self.graph.node(node).outgoing_edges().len()
            {
                // node might get shifted
                let layer = self.graph.node(node).layer;
                new_layer = layer;
                range = self.minimal_span(node);
                let mut i = layer - range.0 + 1;
                while i < layer + range.1 {
                    if filling[i as usize] < filling[new_layer as usize] {
                        new_layer = i;
                    }
                    i += 1;
                }
                // assign new layer
                if filling[new_layer as usize] < filling[layer as usize] {
                    filling[layer as usize] -= 1;
                    filling[new_layer as usize] += 1;
                    self.graph.node_mut(node).layer = new_layer;
                }
            }
        }
    }
}

/// `Collection.remove(Object)` on an `ArrayList`: removes the first occurrence.
fn remove_first(list: &mut Vec<NEdgeId>, edge: NEdgeId) {
    if let Some(i) = list.iter().position(|&e| e == edge) {
        list.remove(i);
    }
}

/// The postorder numbers of a tree edge's ends, which decide whether a node is in the edge's head
/// component (`NetworkSimplex::is_in_head`).
#[derive(Clone, Copy)]
struct Head {
    lowest_source: i32,
    source: i32,
    lowest_target: i32,
    target: i32,
}

impl Head {
    /// `isInHead(node, edge)` for a node with postorder number `po_node`.
    fn contains(self, po_node: i32) -> bool {
        if self.lowest_source <= po_node
            && po_node <= self.source
            && self.lowest_target <= po_node
            && po_node <= self.target
        {
            // node is in a descending path in the DFS-Tree
            if self.source < self.target {
                // root is in the head component
                return false;
            }
            return true;
        }
        if self.source < self.target {
            // root is in the head component
            return true;
        }
        false
    }
}
