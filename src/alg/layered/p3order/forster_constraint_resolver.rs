// Copyright (c) 2016, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/
// ForsterConstraintResolver.java, with BarycenterHeuristic.BarycenterState. Changes: the
// barycenter states and the constraint groups are owned here, the groups in an arena addressed by
// index (a group made by merging two is appended and never freed); the multimap of layout units
// is an insertion-ordered map of insertion-ordered value lists (LinkedHashMultimap); assertions,
// which GWT drops, are left out; `Double.floatValue()` is the value itself in GWT.

use crate::alg::layered::graph::{LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::java::lang::object::IdentityKey;
use crate::java::util::LinkedHashMap;

/// `BarycenterHeuristic.BarycenterState`.
#[derive(Clone, Debug)]
pub struct BarycenterState {
    pub node: NodeId,
    pub summed_weight: f64,
    pub degree: i32,
    pub barycenter: Option<f64>,
    pub visited: bool,
}

impl BarycenterState {
    fn new(node: NodeId) -> Self {
        BarycenterState {
            node,
            summed_weight: 0.0,
            degree: 0,
            barycenter: None,
            visited: false,
        }
    }
}

/// `ConstraintGroup`.
#[derive(Clone, Debug)]
struct ConstraintGroup {
    summed_weight: f64,
    degree: i32,
    nodes: Vec<NodeId>,
    outgoing_constraints: Option<Vec<usize>>,
    incoming_constraints: Option<Vec<usize>>,
    incoming_constraints_count: i32,
}

impl ConstraintGroup {
    fn new(node: NodeId) -> Self {
        ConstraintGroup {
            summed_weight: 0.0,
            degree: 0,
            nodes: vec![node],
            outgoing_constraints: None,
            incoming_constraints: None,
            incoming_constraints_count: 0,
        }
    }

    fn has_outgoing_constraints(&self) -> bool {
        self.outgoing_constraints
            .as_ref()
            .is_some_and(|c| !c.is_empty())
    }

    fn has_incoming_constraints(&self) -> bool {
        self.incoming_constraints
            .as_ref()
            .is_some_and(|c| !c.is_empty())
    }
}

/// `ForsterConstraintResolver`: resolves in-layer ordering constraints after the barycenters
/// are computed.
#[derive(Debug)]
pub struct ForsterConstraintResolver {
    constraints_between_non_dummies: bool,
    layout_units: LinkedHashMap<IdentityKey<NodeId>, Vec<NodeId>>,
    barycenter_states: Vec<Vec<Option<BarycenterState>>>,
    /// Per layer and node id, the node's group (an index into `groups`).
    constraint_groups: Vec<Vec<usize>>,
    groups: Vec<ConstraintGroup>,
}

impl ForsterConstraintResolver {
    /// `new ForsterConstraintResolver(currentNodeOrder)`.
    pub fn new(g: &LGraphArena, current_node_order: &[Vec<NodeId>]) -> Self {
        let mut constraints_between_non_dummies = false;
        if !current_node_order.is_empty() && !current_node_order[0].is_empty() {
            let graph = g
                .node_graph(current_node_order[0][0])
                .expect("a node in a graph");
            constraints_between_non_dummies = g[graph]
                .props
                .get(InternalProperties::IN_LAYER_SUCCESSOR_CONSTRAINTS_BETWEEN_NON_DUMMIES);
        }
        ForsterConstraintResolver {
            constraints_between_non_dummies,
            layout_units: LinkedHashMap::new(),
            barycenter_states: vec![Vec::new(); current_node_order.len()],
            constraint_groups: vec![Vec::new(); current_node_order.len()],
            groups: Vec::new(),
        }
    }

    /// `initAtLayerLevel(l, nodeOrder)`.
    pub fn init_at_layer_level(&mut self, l: usize, layer_len: usize) {
        self.barycenter_states[l] = vec![None; layer_len];
        self.constraint_groups[l] = vec![usize::MAX; layer_len];
    }

    /// `initAtNodeLevel(l, n, nodeOrder)`.
    pub fn init_at_node_level(&mut self, g: &LGraphArena, node: NodeId) {
        self.init_node(g, node, true);
    }

    fn init_node(&mut self, g: &LGraphArena, node: NodeId, full_init: bool) {
        let layer_index = layer_id(g, node);
        let node_index = g[node].id as usize;

        // Create a constraint group for the node
        self.groups.push(ConstraintGroup::new(node));
        self.constraint_groups[layer_index][node_index] = self.groups.len() - 1;

        if full_init {
            // Create a barycenter state for the node
            self.barycenter_states[layer_index][node_index] = Some(BarycenterState::new(node));

            // Check whether the node is part of a layout unit
            if let Some(layout_unit) = g[node]
                .props
                .get_opt(InternalProperties::IN_LAYER_LAYOUT_UNIT)
            {
                let units = self
                    .layout_units
                    .get_or_insert_with(g.node_key(layout_unit), Vec::new);
                if !units.contains(&node) {
                    units.push(node);
                }
            }
        }
    }

    /// `stateOf(node)`.
    pub fn state_of(&self, g: &LGraphArena, node: NodeId) -> &BarycenterState {
        self.barycenter_states[layer_id(g, node)][g[node].id as usize]
            .as_ref()
            .expect("a barycenter state")
    }

    /// `stateOf(node)`, for changing it.
    pub fn state_of_mut(&mut self, g: &LGraphArena, node: NodeId) -> &mut BarycenterState {
        self.barycenter_states[layer_id(g, node)][g[node].id as usize]
            .as_mut()
            .expect("a barycenter state")
    }

    /// `processConstraints(nodes)`.
    pub fn process_constraints(&mut self, g: &LGraphArena, nodes: &mut Vec<NodeId>) {
        if self.constraints_between_non_dummies {
            self.process_constraints_of(g, nodes, true);
            for &node in nodes.iter() {
                self.init_node(g, node, false);
            }
        }
        self.process_constraints_of(g, nodes, false);
    }

    fn process_constraints_of(
        &mut self,
        g: &LGraphArena,
        nodes: &mut Vec<NodeId>,
        only_between_normal_nodes: bool,
    ) {
        // Build the constraints graph
        let mut groups: Vec<usize> = Vec::with_capacity(nodes.len());
        for &node in nodes.iter() {
            groups.push(self.group_of(g, node));
        }

        self.build_constraints_graph(g, &groups, only_between_normal_nodes);

        // Find violated vertices
        while let Some((first, second)) = self.find_violated_constraint(g, &groups) {
            self.handle_violated_constraint(g, first, second, &mut groups);
        }

        // Apply the determined positions
        nodes.clear();
        for &group in &groups {
            let barycenter = self.barycenter_of(g, group);
            for node in self.groups[group].nodes.clone() {
                nodes.push(node);
                self.state_of_mut(g, node).barycenter = barycenter;
            }
        }
    }

    fn build_constraints_graph(
        &mut self,
        g: &LGraphArena,
        groups: &[usize],
        only_between_normal_nodes: bool,
    ) {
        // Reset the constraint fields
        for &group in groups {
            self.groups[group].outgoing_constraints = None;
            self.groups[group].incoming_constraints_count = 0;
        }

        // Iterate through the vertices, adding constraints
        let mut last_non_dummy_node: Option<NodeId> = None;
        for &group in groups {
            let node = self.groups[group].nodes[0];

            if only_between_normal_nodes && g[node].node_type != NodeType::Normal {
                continue;
            }

            // Add the in-layer successor constraints
            for successor in g[node]
                .props
                .get(InternalProperties::IN_LAYER_SUCCESSOR_CONSTRAINTS)
            {
                if !only_between_normal_nodes || g[successor].node_type == NodeType::Normal {
                    let successor_group = self.group_of(g, successor);
                    self.outgoing(group).push(successor_group);
                    self.groups[successor_group].incoming_constraints_count += 1;
                }
            }

            // Check whether we have any layout unit constraints
            if !only_between_normal_nodes && g[node].node_type == NodeType::Normal {
                if let Some(last) = last_non_dummy_node {
                    let last_units = self.units_of(g, last);
                    let current_units = self.units_of(g, node);
                    for &last_unit_node in &last_units {
                        for &current_unit_node in &current_units {
                            let last_group = self.group_of(g, last_unit_node);
                            let current_group = self.group_of(g, current_unit_node);
                            self.outgoing(last_group).push(current_group);
                            self.groups[current_group].incoming_constraints_count += 1;
                        }
                    }
                }
                last_non_dummy_node = Some(node);
            }
        }
    }

    fn units_of(&self, g: &LGraphArena, node: NodeId) -> Vec<NodeId> {
        self.layout_units
            .get(&g.node_key(node))
            .cloned()
            .unwrap_or_default()
    }

    fn outgoing(&mut self, group: usize) -> &mut Vec<usize> {
        self.groups[group]
            .outgoing_constraints
            .get_or_insert_with(Vec::new)
    }

    fn incoming(&mut self, group: usize) -> &mut Vec<usize> {
        self.groups[group]
            .incoming_constraints
            .get_or_insert_with(Vec::new)
    }

    fn find_violated_constraint(
        &mut self,
        g: &LGraphArena,
        groups: &[usize],
    ) -> Option<(usize, usize)> {
        // Iterate through the constrained vertices
        let mut active_groups: Option<Vec<usize>> = None;

        for &group in groups {
            self.groups[group].incoming_constraints = None;

            if self.groups[group].has_outgoing_constraints()
                && self.groups[group].incoming_constraints_count == 0
            {
                active_groups.get_or_insert_with(Vec::new).push(group);
            }
        }

        // Iterate through the active vertices to find one with violated constraints
        if let Some(mut active_groups) = active_groups {
            while !active_groups.is_empty() {
                let group = active_groups.remove(0);

                // See if we can find a violated constraint
                if self.groups[group].has_incoming_constraints() {
                    let group_bary = self.barycenter_of(g, group);
                    for predecessor in self.incoming(group).clone() {
                        let predecessor_bary = self.barycenter_of(g, predecessor);
                        let p = predecessor_bary.expect("a barycenter");
                        let q = group_bary.expect("a barycenter");
                        if p == q {
                            let pos_predecessor = groups.iter().position(|&x| x == predecessor);
                            let pos_group = groups.iter().position(|&x| x == group);
                            if index_of(pos_predecessor) > index_of(pos_group) {
                                // The predecessor has equal barycenter but higher index
                                return Some((predecessor, group));
                            }
                        } else if p > q {
                            // The predecessor has greater barycenter
                            return Some((predecessor, group));
                        }
                    }
                }

                // No violated constraints; add outgoing constraints to the respective incoming
                // list
                for successor in self.outgoing(group).clone() {
                    self.incoming(successor).insert(0, group);
                    let successor_incoming_len = self.incoming(successor).len() as i32;
                    if self.groups[successor].incoming_constraints_count == successor_incoming_len {
                        active_groups.push(successor);
                    }
                }
            }
        }

        // No violated constraints found
        None
    }

    fn handle_violated_constraint(
        &mut self,
        g: &LGraphArena,
        first_node_group: usize,
        second_node_group: usize,
        node_groups: &mut Vec<usize>,
    ) {
        // Create a new vertex from the two constrain-violating vertices; this also automatically
        // calculates the new vertex's barycenter value
        let new_node_group = self.merge(g, first_node_group, second_node_group);

        // Iterate through the vertices. Remove the old vertices. Insert the new one according to
        // the barycenter value, thereby keeping the list sorted. Along the way, constraint
        // relationships will be updated
        let new_bary = self.barycenter_of(g, new_node_group);
        let mut already_inserted = false;
        let mut i = 0;
        while i < node_groups.len() {
            let node_group = node_groups[i];

            if node_group == first_node_group || node_group == second_node_group {
                // Remove the two node groups with constraint violation from the list
                node_groups.remove(i);
                continue;
            } else if !already_inserted
                && self.barycenter_of(g, node_group).expect("a barycenter")
                    > new_bary.expect("a barycenter")
            {
                // If we haven't inserted the new node group into the list already, do that now
                // (ListIterator.previous() and add(): the node group is visited again)
                node_groups.insert(i, new_node_group);
                already_inserted = true;
                i += 1;
                continue;
            } else if self.groups[node_group].has_outgoing_constraints() {
                // Check if the vertex has any constraints with the former two vertices
                let outgoing = self.outgoing(node_group);
                let first_node_group_constraint = remove_first(outgoing, first_node_group);
                let second_node_group_constraint = remove_first(outgoing, second_node_group);

                if first_node_group_constraint || second_node_group_constraint {
                    self.outgoing(node_group).push(new_node_group);
                    self.groups[new_node_group].incoming_constraints_count += 1;
                }
            }
            i += 1;
        }

        // If we haven't inserted the new node group already, add it to the end
        if !already_inserted {
            node_groups.push(new_node_group);
        }
    }

    /// `new ConstraintGroup(nodeGroup1, nodeGroup2)`.
    fn merge(&mut self, g: &LGraphArena, node_group1: usize, node_group2: usize) -> usize {
        let mut nodes = self.groups[node_group1].nodes.clone();
        nodes.extend(self.groups[node_group2].nodes.iter().copied());
        let mut group = ConstraintGroup {
            summed_weight: 0.0,
            degree: 0,
            nodes,
            outgoing_constraints: None,
            incoming_constraints: None,
            incoming_constraints_count: 0,
        };

        // Add constraints, taking care not to add any constraints to vertex1 or vertex2 and to
        // decrement the incoming constraints count of those that are successors to both
        if let Some(out1) = self.groups[node_group1].outgoing_constraints.clone() {
            let mut outgoing = out1;
            remove_first(&mut outgoing, node_group2);

            if let Some(out2) = self.groups[node_group2].outgoing_constraints.clone() {
                for candidate in out2 {
                    if candidate == node_group1 {
                        continue;
                    } else if outgoing.contains(&candidate) {
                        self.groups[candidate].incoming_constraints_count -= 1;
                    } else {
                        outgoing.push(candidate);
                    }
                }
            }
            group.outgoing_constraints = Some(outgoing);
        } else if let Some(out2) = self.groups[node_group2].outgoing_constraints.clone() {
            let mut outgoing = out2;
            remove_first(&mut outgoing, node_group1);
            group.outgoing_constraints = Some(outgoing);
        }

        group.summed_weight =
            self.groups[node_group1].summed_weight + self.groups[node_group2].summed_weight;
        group.degree = self.groups[node_group1].degree + self.groups[node_group2].degree;

        let b1 = self.barycenter_of(g, node_group1);
        let b2 = self.barycenter_of(g, node_group2);
        let summed_weight = group.summed_weight;
        let degree = group.degree;
        self.groups.push(group);
        let index = self.groups.len() - 1;

        if degree > 0 {
            self.set_barycenter(g, index, Some(summed_weight / degree as f64));
        } else if let (Some(b1), Some(b2)) = (b1, b2) {
            self.set_barycenter(g, index, Some((b1 + b2) / 2.0));
        } else if b1.is_some() {
            self.set_barycenter(g, index, b1);
        } else if b2.is_some() {
            self.set_barycenter(g, index, b2);
        }
        index
    }

    fn set_barycenter(&mut self, g: &LGraphArena, group: usize, barycenter: Option<f64>) {
        for node in self.groups[group].nodes.clone() {
            self.state_of_mut(g, node).barycenter = barycenter;
        }
    }

    /// `getBarycenter()`: the barycenter of the group's first node.
    fn barycenter_of(&self, g: &LGraphArena, group: usize) -> Option<f64> {
        self.state_of(g, self.groups[group].nodes[0]).barycenter
    }

    fn group_of(&self, g: &LGraphArena, node: NodeId) -> usize {
        self.constraint_groups[layer_id(g, node)][g[node].id as usize]
    }
}

fn layer_id(g: &LGraphArena, node: NodeId) -> usize {
    g[g[node].layer.expect("a node in a layer")].id as usize
}

fn index_of(position: Option<usize>) -> i64 {
    position.map_or(-1, |p| p as i64)
}

fn remove_first(list: &mut Vec<usize>, item: usize) -> bool {
    match list.iter().position(|&x| x == item) {
        Some(i) => {
            list.remove(i);
            true
        }
        None => false,
    }
}
