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
// NGraph.java. Changes: the graph also owns the arena of its nodes and edges (`node`, `edge` and
// their `_mut` forms resolve the ids); `nodes` holds ids; `writeDebugGraph` (KGraph debug output
// through EMF, never called by ELK Layered) is left out.

use std::collections::VecDeque;

use super::n_edge::{NEdge, NEdgeId};
use super::n_node::{NNode, NNodeId};

/// A graph structure used by the [`NetworkSimplex`](super::NetworkSimplex) algorithm.
/// The class holds a list of nodes and provides some convenient methods.
///
/// `O` is the type of the `origin` of nodes and edges (Java's `Object`).
#[derive(Clone, Debug)]
pub struct NGraph<O = ()> {
    /// The nodes of the network simplex graph.
    pub nodes: Vec<NNodeId>,
    node_store: Vec<NNode<O>>,
    edge_store: Vec<NEdge<O>>,
}

impl<O> Default for NGraph<O> {
    fn default() -> Self {
        Self::new()
    }
}

impl<O> NGraph<O> {
    /// An empty graph.
    pub fn new() -> Self {
        NGraph {
            nodes: Vec::new(),
            node_store: Vec::new(),
            edge_store: Vec::new(),
        }
    }

    /// The node `id` names.
    pub fn node(&self, id: NNodeId) -> &NNode<O> {
        &self.node_store[id.0]
    }

    /// The node `id` names, to change.
    pub fn node_mut(&mut self, id: NNodeId) -> &mut NNode<O> {
        &mut self.node_store[id.0]
    }

    /// The edge `id` names.
    pub fn edge(&self, id: NEdgeId) -> &NEdge<O> {
        &self.edge_store[id.0]
    }

    /// The edge `id` names, to change.
    pub fn edge_mut(&mut self, id: NEdgeId) -> &mut NEdge<O> {
        &mut self.edge_store[id.0]
    }

    /// Every node created for this graph, in order of creation, whether or not it is in
    /// [`nodes`](Self::nodes).
    pub fn node_count(&self) -> usize {
        self.node_store.len()
    }

    /// Every edge created for this graph, in order of creation.
    pub fn edge_count(&self) -> usize {
        self.edge_store.len()
    }

    /// The arenas, indexed by `NNodeId.0` and `NEdgeId.0`, for loops that read many of them.
    pub(super) fn stores(&self) -> (&[NNode<O>], &[NEdge<O>]) {
        (&self.node_store, &self.edge_store)
    }

    /// `nodes` and the arenas, for loops that change nodes while reading edges.
    pub(super) fn split_mut(&mut self) -> (&[NNodeId], &mut [NNode<O>], &mut [NEdge<O>]) {
        (&self.nodes, &mut self.node_store, &mut self.edge_store)
    }

    pub(super) fn store_node(&mut self, node: NNode<O>) -> NNodeId {
        self.node_store.push(node);
        NNodeId(self.node_store.len() - 1)
    }

    pub(super) fn store_edge(&mut self, edge: NEdge<O>) -> NEdgeId {
        self.edge_store.push(edge);
        NEdgeId(self.edge_store.len() - 1)
    }

    /// Checks if this graph is connected. If not, it identifies one representative per connected
    /// component and connects each of them to a new artificial root node, which it returns.
    pub fn make_connected(&mut self) -> Option<NNodeId> {
        for id in 0..self.nodes.len() {
            let n = self.nodes[id];
            self.node_mut(n).internal_id = id;
        }
        let cc_rep = self.find_con_comp_representatives();
        let mut root = None;
        if cc_rep.len() > 1 {
            root = Some(self.create_artificial_root_and_connect(&cc_rep));
        }
        root
    }

    /// Creates and returns a new node and connects the passed `nodes_to_connect` to the new node
    /// with zero-weight, zero-delta edges.
    fn create_artificial_root_and_connect(&mut self, nodes_to_connect: &[NNodeId]) -> NNodeId {
        let root = NNode::of().create(self);
        for &src in nodes_to_connect {
            NEdge::of()
                .delta(0)
                .weight(0.0)
                .source(root)
                .target(src)
                .create(self);
        }
        root
    }

    /// Identifies and returns one representative node per connected component.
    fn find_con_comp_representatives(&mut self) -> Vec<NNodeId> {
        let mut cc_rep = Vec::new();
        let mut mark = vec![false; self.nodes.len()];
        for i in 0..self.nodes.len() {
            let node = self.nodes[i];
            if !mark[self.node(node).internal_id] {
                cc_rep.push(node);
                self.dfs(node, &mut mark);
            }
        }
        cc_rep
    }

    fn dfs(&mut self, node: NNodeId, mark: &mut [bool]) {
        if mark[self.node(node).internal_id] {
            return;
        }
        mark[self.node(node).internal_id] = true;
        let count = self.node_mut(node).connected_edges().len();
        for i in 0..count {
            let edge = self.node(node).cached_connected_edge(i);
            let other = self.edge(edge).get_other(node);
            self.dfs(other, mark);
        }
    }

    /// Creates a topological ordering and checks for back edges: true if the graph is acyclic,
    /// false if it is cyclic.
    pub fn is_acyclic(&mut self) -> bool {
        for id in 0..self.nodes.len() {
            let n = self.nodes[id];
            self.node_mut(n).internal_id = id;
        }

        // initialize the number of incident edges for each node
        let mut incident = vec![0i32; self.nodes.len()];
        let mut layer = vec![0i32; self.nodes.len()];
        for &node in &self.nodes {
            let n = self.node(node);
            incident[n.internal_id] += n.incoming_edges().len() as i32;
        }

        let mut roots: VecDeque<NNodeId> = VecDeque::new();
        for &node in &self.nodes {
            if self.node(node).incoming_edges().is_empty() {
                roots.push_back(node);
            }
        }
        if roots.is_empty() && !self.nodes.is_empty() {
            return false;
        }
        while let Some(node) = roots.pop_front() {
            let node_id = self.node(node).internal_id;
            for &edge in self.node(node).outgoing_edges() {
                let target = self.edge(edge).target();
                let target_id = self.node(target).internal_id;
                layer[target_id] = layer[target_id].max(layer[node_id] + 1);
                incident[target_id] -= 1;
                if incident[target_id] == 0 {
                    roots.push_back(target);
                }
            }
        }

        // check for backward edges
        for &node in &self.nodes {
            for &edge in self.node(node).outgoing_edges() {
                let e = self.edge(edge);
                if layer[self.node(e.target).internal_id] <= layer[self.node(e.source).internal_id]
                {
                    return false;
                }
            }
        }

        true
    }
}
