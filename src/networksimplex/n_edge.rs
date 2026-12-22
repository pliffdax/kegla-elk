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
// NEdge.java. Changes: an edge lives in its graph's arena and is named by an `NEdgeId`, so
// `create` and `reverse` take the graph; `origin` is an `Option<O>` of the graph's origin type;
// `of(Object)` is `of_origin` (it ignores its argument, as the Java does); the exceptions of
// `getOther` and `create` are panics with the same messages.

use super::n_graph::NGraph;
use super::n_node::NNodeId;
use crate::java::util::{HashKey, JavaHash};

/// An edge of an [`NGraph`], by its index in the graph's arena. Ids are only meaningful for the
/// graph that created them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NEdgeId(pub usize);

impl JavaHash for NEdgeId {
    /// `NEdge` inherits `Object.hashCode()`: identity, unique within the graph.
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Identity(self.0 as u64)
    }

    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

/// An edge in the graph processed by the [`NetworkSimplex`](super::NetworkSimplex) algorithm.
/// It has a source and target node, a weight and a minimum length (delta).
#[derive(Clone, Debug)]
pub struct NEdge<O> {
    /// A public id, unused internally, use it for whatever you want.
    pub id: i32,
    /// Internally set and used id to index arrays.
    pub(super) internal_id: usize,
    /// An object from which this edge is derived.
    pub origin: Option<O>,
    /// The source node of this edge.
    pub source: NNodeId,
    /// The target node of this edge.
    pub target: NNodeId,
    /// The weight of this edge.
    pub weight: f64,
    /// The minimum length of this edge.
    pub delta: i32,

    /// A flag indicating whether a specified edge is part of the spanning tree determined by
    /// `tightTree()`.
    pub(super) tree_edge: bool,
}

impl<O> NEdge<O> {
    /// An [`NEdgeBuilder`] to create a new edge.
    pub fn of() -> NEdgeBuilder<O> {
        NEdgeBuilder::new()
    }

    /// An [`NEdgeBuilder`] to create a new edge. As in ELK, `origin` is not stored; set it with
    /// [`NEdgeBuilder::origin`].
    pub fn of_origin(_origin: O) -> NEdgeBuilder<O> {
        NEdgeBuilder::new()
    }

    /// The source.
    pub fn source(&self) -> NNodeId {
        self.source
    }

    /// The target.
    pub fn target(&self) -> NNodeId {
        self.target
    }

    /// The opposite node of `some`: if `some` is the source node of this edge, the target node is
    /// returned and vice versa.
    ///
    /// # Panics
    ///
    /// If `some` is neither target nor source of this edge (Java's `IllegalArgumentException`).
    pub fn get_other(&self, some: NNodeId) -> NNodeId {
        if some == self.source {
            self.target
        } else if some == self.target {
            self.source
        } else {
            panic!("Node {some:?} not part of edge {self}");
        }
    }

    /// Reverses `edge`, i.e. the target becomes the source and the source becomes the target.
    /// Also, the lists of incoming and outgoing edges of the source and target node are updated.
    pub fn reverse(graph: &mut NGraph<O>, edge: NEdgeId) -> NEdgeId {
        let e = graph.edge_mut(edge);
        std::mem::swap(&mut e.source, &mut e.target);
        let (source, target) = (e.source, e.target);

        graph.node_mut(target).outgoing_edges_mut().remove(&edge);
        graph.node_mut(target).incoming_edges_mut().add(edge);

        graph.node_mut(source).incoming_edges_mut().remove(&edge);
        graph.node_mut(source).outgoing_edges_mut().add(edge);
        edge
    }
}

impl<O> std::fmt::Display for NEdge<O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "NEdge[id={} w={} d={}]",
            self.id, self.weight, self.delta
        )
    }
}

/// Builder for an [`NEdge`]. Allows to conveniently construct new edges.
pub struct NEdgeBuilder<O> {
    id: i32,
    origin: Option<O>,
    weight: f64,
    delta: i32,
    source: Option<NNodeId>,
    target: Option<NNodeId>,
}

impl<O> NEdgeBuilder<O> {
    fn new() -> Self {
        NEdgeBuilder {
            id: 0,
            origin: None,
            weight: 0.0,
            delta: 1,
            source: None,
            target: None,
        }
    }

    /// Sets the id field.
    pub fn id(mut self, id: i32) -> Self {
        self.id = id;
        self
    }

    /// Sets the origin field.
    pub fn origin(mut self, origin: O) -> Self {
        self.origin = Some(origin);
        self
    }

    /// Sets the weight of this edge (some positive weight).
    pub fn weight(mut self, weight: f64) -> Self {
        self.weight = weight;
        self
    }

    /// Sets the minimal length of this edge (a non-negative integer).
    pub fn delta(mut self, delta: i32) -> Self {
        self.delta = delta;
        self
    }

    /// Sets the source node.
    pub fn source(mut self, source: NNodeId) -> Self {
        self.source = Some(source);
        self
    }

    /// Sets the target node.
    pub fn target(mut self, target: NNodeId) -> Self {
        self.target = Some(target);
        self
    }

    /// Finally returns the edge. As a side effect the edge is added to the outgoing edges of the
    /// source node and to the incoming edges of the target node.
    ///
    /// # Panics
    ///
    /// If either no source or target was specified, or if source equals target (Java's
    /// `IllegalStateException`).
    pub fn create(self, graph: &mut NGraph<O>) -> NEdgeId {
        let (Some(source), Some(target)) = (self.source, self.target) else {
            panic!("NEdge must have a source and target NNode specified.");
        };
        let edge = NEdge {
            id: self.id,
            internal_id: 0,
            origin: self.origin,
            source,
            target,
            weight: self.weight,
            delta: self.delta,
            tree_edge: false,
        };
        if source == target {
            panic!("Network simplex does not support self-loops: {edge} {source:?} {target:?}");
        }
        let id = graph.store_edge(edge);

        graph.node_mut(source).outgoing_edges_mut().add(id);
        graph.node_mut(target).incoming_edges_mut().add(id);

        id
    }
}
