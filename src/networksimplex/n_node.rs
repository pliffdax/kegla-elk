// Copyright (c) 2016, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/networksimplex/
// NNode.java. Changes: a node lives in its graph's arena and is named by an `NNodeId`, edges by
// an `NEdgeId`; `origin` is an `Option<O>` of the graph's origin type instead of an `Object`;
// `type` is `node_type`; `getConnectedEdges` takes `&mut self` to refresh its cache;
// `ChangeAwareArrayList` keeps the list methods ELK calls and a few read-only ones, not the whole
// `List` interface (no `listIterator`, which throws in Java, and no bulk operations).

use super::n_edge::NEdgeId;
use super::n_graph::NGraph;

/// A node of an [`NGraph`], by its index in the graph's arena. Ids are only meaningful for the
/// graph that created them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NNodeId(pub usize);

/// A node used by the [`NetworkSimplex`](super::NetworkSimplex) algorithm. It has a set of
/// incoming and outgoing edges.
#[derive(Clone, Debug)]
pub struct NNode<O> {
    /// A public id, unused internally, use it for whatever you want.
    pub id: i32,
    /// Internally set and used id to index arrays.
    pub(super) internal_id: usize,
    /// An object from which this node is derived.
    pub origin: Option<O>,
    /// The type is attached as label to the debug graph. Apart from this it has no semantic
    /// meaning.
    pub node_type: String,

    /// The layer each node is currently assigned to. Note that during layerer execution, the
    /// lowest layer is not necessary the zeroth layer. To fulfill this characteristic, a final
    /// call of `NetworkSimplex#normalize()` has to be performed.
    pub layer: i32,

    // In addition to a node's incoming and outgoing edges we cache a list of
    // the union of these two. To be able to tell when we have to update this list,
    // we listen (sort of) to changes to the two underlying lists.
    outgoing_edges: ChangeAwareArrayList<NEdgeId>,
    outgoing_edges_mod_cnt: i64,
    incoming_edges: ChangeAwareArrayList<NEdgeId>,
    incoming_edges_mod_cnt: i64,

    /// Internally cached list of all edges.
    pub(super) all_edges: Vec<NEdgeId>,

    /// A flag indicating whether a specified node is part of the spanning tree determined by
    /// `tightTree()`.
    pub(super) tree_node: bool,

    /// A collection of edges for which cutvalues are unknown. Cutvalues are updated during every
    /// iteration of the network simplex algorithm.
    ///
    /// In principle, no order is required. Still, we use `ArrayList` because experiments
    /// showed, that an `ArrayList` performs faster here than a `HashSet`.
    pub(super) unknown_cutvalues: Vec<NEdgeId>,
}

impl<O> NNode<O> {
    fn new() -> Self {
        NNode {
            id: 0,
            internal_id: 0,
            origin: None,
            node_type: String::new(),
            layer: 0,
            outgoing_edges: ChangeAwareArrayList::new(),
            outgoing_edges_mod_cnt: -1,
            incoming_edges: ChangeAwareArrayList::new(),
            incoming_edges_mod_cnt: -1,
            all_edges: Vec::new(),
            tree_node: false,
            unknown_cutvalues: Vec::new(),
        }
    }

    /// A [`NNodeBuilder`] to construct a new node.
    pub fn of() -> NNodeBuilder<O> {
        NNodeBuilder { node: NNode::new() }
    }

    /// The outgoing edges.
    pub fn outgoing_edges(&self) -> &ChangeAwareArrayList<NEdgeId> {
        &self.outgoing_edges
    }

    /// The outgoing edges, to change.
    pub fn outgoing_edges_mut(&mut self) -> &mut ChangeAwareArrayList<NEdgeId> {
        &mut self.outgoing_edges
    }

    /// The incoming edges.
    pub fn incoming_edges(&self) -> &ChangeAwareArrayList<NEdgeId> {
        &self.incoming_edges
    }

    /// The incoming edges, to change.
    pub fn incoming_edges_mut(&mut self) -> &mut ChangeAwareArrayList<NEdgeId> {
        &mut self.incoming_edges
    }

    /// A list with the union of [`incoming_edges`](Self::incoming_edges) and
    /// [`outgoing_edges`](Self::outgoing_edges), incoming first. The list is cached internally,
    /// subsequent calls return the same list as long as neither of the incoming and outgoing
    /// edges changes.
    pub fn connected_edges(&mut self) -> &Vec<NEdgeId> {
        if self.incoming_edges_mod_cnt != self.incoming_edges.mod_cnt()
            || self.outgoing_edges_mod_cnt != self.outgoing_edges.mod_cnt()
        {
            self.all_edges.clear();
            self.all_edges
                .reserve(self.incoming_edges.len() + self.outgoing_edges.len());
            self.all_edges
                .extend_from_slice(self.incoming_edges.as_slice());
            self.all_edges
                .extend_from_slice(self.outgoing_edges.as_slice());

            self.incoming_edges_mod_cnt = self.incoming_edges.mod_cnt();
            self.outgoing_edges_mod_cnt = self.outgoing_edges.mod_cnt();
        }

        &self.all_edges
    }

    /// The `i`-th entry of the cached connected edges as the last
    /// [`connected_edges`](Self::connected_edges) left them: iterating that list while the graph
    /// is borrowed elsewhere.
    pub(super) fn cached_connected_edge(&self, i: usize) -> NEdgeId {
        self.all_edges[i]
    }
}

/// Builder for [`NNode`]s.
pub struct NNodeBuilder<O> {
    /// The node currently being constructed.
    node: NNode<O>,
}

impl<O> NNodeBuilder<O> {
    /// Sets the id field (a non-negative integer).
    pub fn id(mut self, id: i32) -> Self {
        self.node.id = id;
        self
    }

    /// Sets the origin field.
    pub fn origin(mut self, origin: O) -> Self {
        self.node.origin = Some(origin);
        self
    }

    /// Sets the type field: any string, has no semantic meaning, can be used for debugging.
    pub fn node_type(mut self, node_type: impl Into<String>) -> Self {
        self.node.node_type = node_type.into();
        self
    }

    /// Finally creates this node. That is, the node is added to the passed [`NGraph`].
    pub fn create(self, graph: &mut NGraph<O>) -> NNodeId {
        let id = graph.store_node(self.node);
        graph.nodes.push(id);
        id
    }
}

/// Delegates all its calls to an internal `ArrayList`, counting its changes. An easy
/// implementation would just expose the `AbstractList`'s `modCount` field. However this is not
/// compatible with GWT since GWT's list implementations do not increment the 'modCount' variable.
#[derive(Clone, Debug)]
pub struct ChangeAwareArrayList<E> {
    list: Vec<E>,
    mod_count: i64,
}

impl<E> ChangeAwareArrayList<E> {
    fn new() -> Self {
        ChangeAwareArrayList {
            list: Vec::new(),
            mod_count: 0,
        }
    }

    fn mod_cnt(&self) -> i64 {
        self.mod_count
    }

    /// `size()`.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// `iterator()` (unmodifiable).
    pub fn iter(&self) -> std::slice::Iter<'_, E> {
        self.list.iter()
    }

    /// The elements in order.
    pub fn as_slice(&self) -> &[E] {
        &self.list
    }

    /// `get(index)`.
    pub fn get(&self, index: usize) -> &E {
        &self.list[index]
    }

    /// `add(e)`.
    pub fn add(&mut self, e: E) -> bool {
        self.mod_count += 1;
        self.list.push(e);
        true
    }

    /// `add(index, e)`.
    pub fn insert(&mut self, index: usize, e: E) {
        self.mod_count += 1;
        self.list.insert(index, e);
    }

    /// `set(index, e)`: returns the previous element.
    pub fn set(&mut self, index: usize, e: E) -> E {
        self.mod_count += 1;
        std::mem::replace(&mut self.list[index], e)
    }

    /// `remove(index)`.
    pub fn remove_at(&mut self, index: usize) -> E {
        self.mod_count += 1;
        self.list.remove(index)
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.mod_count += 1;
        self.list.clear();
    }
}

impl<E: PartialEq> ChangeAwareArrayList<E> {
    /// `contains(o)`.
    pub fn contains(&self, o: &E) -> bool {
        self.list.contains(o)
    }

    /// `indexOf(o)`, -1 when absent.
    pub fn index_of(&self, o: &E) -> i32 {
        self.list
            .iter()
            .position(|e| e == o)
            .map_or(-1, |i| i as i32)
    }

    /// `lastIndexOf(o)`, -1 when absent.
    pub fn last_index_of(&self, o: &E) -> i32 {
        self.list
            .iter()
            .rposition(|e| e == o)
            .map_or(-1, |i| i as i32)
    }

    /// `remove(o)`: removes the first occurrence; counts as a change even when `o` is absent.
    pub fn remove(&mut self, o: &E) -> bool {
        self.mod_count += 1;
        match self.list.iter().position(|e| e == o) {
            Some(i) => {
                self.list.remove(i);
                true
            }
            None => false,
        }
    }
}

impl<'a, E> IntoIterator for &'a ChangeAwareArrayList<E> {
    type Item = &'a E;
    type IntoIter = std::slice::Iter<'a, E>;

    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}
