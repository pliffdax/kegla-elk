// Copyright (c) 2016, 2018 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/counting/
// CrossingsCounter.java. Changes: the port positions array, which Java shares by reference
// between counters, is an `IntArray` (`Rc<RefCell<Vec<i32>>>`); crossing counts are JavaScript
// numbers (`f64`) as elkjs computes them, never converted to an integer (docs/evidence/flow/
// elk-oob, section 5, S2): `rank(..)` can be NaN when a position read from `portPositions` lies
// past the tree; the `TreeSet` ordered by position is a sorted vector into which a port is
// inserted unless a port with an equal position is there (TreeSet's rule); the `ends` deque is
// used as a stack (`push`/`pop`), as in Java.

use std::cell::RefCell;
use std::rc::Rc;

use super::binary_indexed_tree::BinaryIndexedTree;
use super::cross_min_util;
use crate::alg::layered::graph::{EdgeId, LGraphArena, NodeId, NodeType, Origin, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::options::port_side::PortSide;
use crate::java::util::sort;

/// An `int[]` shared by reference between several objects, as Java shares arrays.
pub type IntArray = Rc<RefCell<Vec<i32>>>;

/// `new int[n]`, shared.
pub fn new_int_array(n: usize) -> IntArray {
    Rc::new(RefCell::new(vec![0; n]))
}

const INDEXING_SIDE: PortSide = PortSide::West;
const STACK_SIDE: PortSide = PortSide::East;

/// `CrossingsCounter`: counts crossings between two layers, in a layer, or of two ports or
/// nodes in both orders, with a binary indexed tree over port positions.
#[derive(Debug)]
pub struct CrossingsCounter {
    port_positions: IntArray,
    index_tree: Option<BinaryIndexedTree>,
    ends: Vec<i32>,
    node_cardinalities: Vec<i32>,
}

impl CrossingsCounter {
    /// `new CrossingsCounter(portPositions)`.
    pub fn new(port_positions: IntArray) -> Self {
        CrossingsCounter {
            port_positions,
            index_tree: None,
            ends: Vec::new(),
            node_cardinalities: Vec::new(),
        }
    }

    fn tree(&mut self) -> &mut BinaryIndexedTree {
        self.index_tree
            .as_mut()
            .expect("CrossingsCounter: the index tree is initialized first")
    }

    /// `countCrossingsBetweenLayers(leftLayerNodes, rightLayerNodes)`.
    pub fn count_crossings_between_layers(
        &mut self,
        g: &LGraphArena,
        left_layer_nodes: &[NodeId],
        right_layer_nodes: &[NodeId],
    ) -> f64 {
        let ports =
            self.init_port_positions_counter_clockwise(g, left_layer_nodes, right_layer_nodes);
        self.index_tree = Some(BinaryIndexedTree::new(ports.len()));
        self.count_crossings_on_ports(g, &ports)
    }

    /// `countInLayerCrossingsOnSide(nodes, side)`.
    pub fn count_in_layer_crossings_on_side(
        &mut self,
        g: &LGraphArena,
        nodes: &[NodeId],
        side: PortSide,
    ) -> f64 {
        let ports = self.init_port_positions_for_in_layer_crossings(g, nodes, side);
        self.count_in_layer_crossings_on_ports(g, &ports)
    }

    /// `countNorthSouthPortCrossingsInLayer(layer)`.
    pub fn count_north_south_port_crossings_in_layer(
        &mut self,
        g: &LGraphArena,
        layer: &[NodeId],
    ) -> f64 {
        let ports = self.init_positions_for_north_south_counting(g, layer);
        self.index_tree = Some(BinaryIndexedTree::new(ports.len()));
        self.count_north_south_crossings_on_ports(g, &ports)
    }

    /// `countCrossingsBetweenPortsInBothOrders(upperPort, lowerPort)`: the crossings of the
    /// edges of the two ports in their order and switched.
    pub fn count_crossings_between_ports_in_both_orders(
        &mut self,
        g: &LGraphArena,
        upper_port: PortId,
        lower_port: PortId,
    ) -> (f64, f64) {
        let mut ports = self.connected_ports_sorted_by_position(g, upper_port, lower_port);
        let upper_lower_crossings = self.count_crossings_on_ports(g, &ports);
        // Since we might add endpositions of ports which are not in the ports list, we need to
        // explicitly clear the index tree.
        self.tree().clear();
        self.switch_ports(g, upper_port, lower_port);
        {
            let positions = self.port_positions.borrow();
            sort(&mut ports, |&a, &b| {
                let pa = positions[g[a].id as usize];
                let pb = positions[g[b].id as usize];
                pa.cmp(&pb) as i32
            });
        }
        let lower_upper_crossings = self.count_crossings_on_ports(g, &ports);
        self.tree().clear();
        self.switch_ports(g, lower_port, upper_port);
        (upper_lower_crossings, lower_upper_crossings)
    }

    /// `countInLayerCrossingsBetweenNodesInBothOrders(upperNode, lowerNode, side)`.
    pub fn count_in_layer_crossings_between_nodes_in_both_orders(
        &mut self,
        g: &LGraphArena,
        upper_node: NodeId,
        lower_node: NodeId,
        side: PortSide,
    ) -> (f64, f64) {
        let mut ports =
            self.connected_in_layer_ports_sorted_by_position(g, upper_node, lower_node, side);
        let upper_lower_crossings = self.count_in_layer_crossings_on_ports(g, &ports);
        self.switch_nodes(g, upper_node, lower_node, side);
        // Since we might add endpositions of ports which are not in the ports list, we need to
        // explicitly clear the index tree.
        self.tree().clear();
        {
            let positions = self.port_positions.borrow();
            sort(&mut ports, |&a, &b| {
                let pa = positions[g[a].id as usize];
                let pb = positions[g[b].id as usize];
                pa.cmp(&pb) as i32
            });
        }
        let lower_upper_crossings = self.count_in_layer_crossings_on_ports(g, &ports);
        self.switch_nodes(g, lower_node, upper_node, side);
        self.tree().clear();
        (upper_lower_crossings, lower_upper_crossings)
    }

    /// `initForCountingBetween(leftLayerNodes, rightLayerNodes)`.
    pub fn init_for_counting_between(
        &mut self,
        g: &LGraphArena,
        left_layer_nodes: &[NodeId],
        right_layer_nodes: &[NodeId],
    ) {
        let ports =
            self.init_port_positions_counter_clockwise(g, left_layer_nodes, right_layer_nodes);
        self.index_tree = Some(BinaryIndexedTree::new(ports.len()));
    }

    /// `initPortPositionsForInLayerCrossings(nodes, side)`.
    pub fn init_port_positions_for_in_layer_crossings(
        &mut self,
        g: &LGraphArena,
        nodes: &[NodeId],
        side: PortSide,
    ) -> Vec<PortId> {
        let mut ports = Vec::new();
        self.init_positions(g, nodes, &mut ports, side, true, true);
        self.index_tree = Some(BinaryIndexedTree::new(ports.len()));
        ports
    }

    /// `switchPorts(topPort, bottomPort)`.
    pub fn switch_ports(&mut self, g: &LGraphArena, top_port: PortId, bottom_port: PortId) {
        let mut positions = self.port_positions.borrow_mut();
        let top = g[top_port].id as usize;
        let bottom = g[bottom_port].id as usize;
        let top_port_pos = positions[top];
        positions[top] = positions[bottom];
        positions[bottom] = top_port_pos;
    }

    /// `switchNodes(wasUpperNode, wasLowerNode, side)`.
    pub fn switch_nodes(
        &mut self,
        g: &LGraphArena,
        was_upper_node: NodeId,
        was_lower_node: NodeId,
        side: PortSide,
    ) {
        let mut positions = self.port_positions.borrow_mut();
        let ports = cross_min_util::in_north_south_east_west_order(g, was_upper_node, side);
        for port in ports {
            let i = g[port].id as usize;
            positions[i] += self.node_cardinalities[g[was_lower_node].id as usize];
        }
        let ports = cross_min_util::in_north_south_east_west_order(g, was_lower_node, side);
        for port in ports {
            let i = g[port].id as usize;
            positions[i] -= self.node_cardinalities[g[was_upper_node].id as usize];
        }
    }

    fn connected_in_layer_ports_sorted_by_position(
        &self,
        g: &LGraphArena,
        upper_node: NodeId,
        lower_node: NodeId,
        side: PortSide,
    ) -> Vec<PortId> {
        let mut ports: Vec<PortId> = Vec::new();
        for node in [upper_node, lower_node] {
            for port in cross_min_util::in_north_south_east_west_order(g, node, side) {
                for edge in g.port_connected_edges(port) {
                    if !g.edge_is_self_loop(edge) {
                        self.tree_set_add(g, &mut ports, port);
                        if is_in_layer(g, edge) {
                            self.tree_set_add(g, &mut ports, other_end_of(g, edge, port));
                        }
                    }
                }
            }
        }
        ports
    }

    fn connected_ports_sorted_by_position(
        &self,
        g: &LGraphArena,
        upper_port: PortId,
        lower_port: PortId,
    ) -> Vec<PortId> {
        let mut ports: Vec<PortId> = Vec::new();
        for port in [upper_port, lower_port] {
            self.tree_set_add(g, &mut ports, port);
            for edge in g.port_connected_edges(port) {
                if !is_port_self_loop(g, edge) {
                    self.tree_set_add(g, &mut ports, other_end_of(g, edge, port));
                }
            }
        }
        ports
    }

    /// `TreeSet.add` with the comparator by position: the port is inserted at its place unless a
    /// port with the same position is there already.
    fn tree_set_add(&self, g: &LGraphArena, set: &mut Vec<PortId>, port: PortId) {
        let key = self.position_of(g, port);
        let mut low = 0;
        let mut high = set.len();
        while low < high {
            let mid = (low + high) / 2;
            let p = self.position_of(g, set[mid]);
            if p < key {
                low = mid + 1;
            } else if p > key {
                high = mid;
            } else {
                return;
            }
        }
        set.insert(low, port);
    }

    fn count_crossings_on_ports(&mut self, g: &LGraphArena, ports: &[PortId]) -> f64 {
        let mut crossings = 0.0;
        for &port in ports {
            let position = self.position_of(g, port);
            self.tree().remove_all(position);
            // First get crossings for all edges.
            for edge in g.port_connected_edges(port) {
                let end_position = self.position_of(g, other_end_of(g, edge, port));
                if end_position > self.position_of(g, port) {
                    crossings += self.tree().rank(end_position);
                    self.ends.push(end_position);
                }
            }
            // Then add end points.
            while let Some(end) = self.ends.pop() {
                self.tree().add(end);
            }
        }
        crossings
    }

    fn count_in_layer_crossings_on_ports(&mut self, g: &LGraphArena, ports: &[PortId]) -> f64 {
        let mut crossings = 0.0;
        for &port in ports {
            let position = self.position_of(g, port);
            self.tree().remove_all(position);
            let mut num_between_layer_edges = 0;
            for edge in g.port_connected_edges(port) {
                if is_in_layer(g, edge) {
                    let end_position = self.position_of(g, other_end_of(g, edge, port));
                    if end_position > self.position_of(g, port) {
                        crossings += self.tree().rank(end_position);
                        self.ends.push(end_position);
                    }
                } else {
                    num_between_layer_edges += 1;
                }
            }
            crossings += self.tree().size() * num_between_layer_edges as f64;
            while let Some(end) = self.ends.pop() {
                self.tree().add(end);
            }
        }
        crossings
    }

    fn count_north_south_crossings_on_ports(&mut self, g: &LGraphArena, ports: &[PortId]) -> f64 {
        let mut crossings = 0.0;
        let mut targets_and_degrees: Vec<(PortId, i32)> = Vec::new();

        for &port in ports {
            let position = self.position_of(g, port);
            self.tree().remove_all(position);
            targets_and_degrees.clear();

            let node = g[port].owner.expect("a port of a node");
            match g[node].node_type {
                NodeType::Normal => {
                    let dummy = g[port]
                        .props
                        .get_opt(InternalProperties::PORT_DUMMY)
                        .expect("a north/south port with a dummy");
                    // western and eastern
                    for &p in &g[dummy].ports {
                        targets_and_degrees.push((p, g.port_degree(p) as i32));
                    }
                }
                NodeType::LongEdge => {
                    // add an edge to the dummy's other port
                    if let Some(&p) = g[node].ports.iter().find(|&&p| p != port) {
                        targets_and_degrees.push((p, g.port_degree(p) as i32));
                    }
                }
                NodeType::NorthSouthPort => {
                    let dummy_port = match g[port].props.get_opt(InternalProperties::ORIGIN) {
                        Some(Origin::LPort(p)) => p,
                        _ => panic!("a north/south port dummy's port has a port as its origin"),
                    };
                    targets_and_degrees.push((dummy_port, g.port_degree(port) as i32));
                }
                _ => {}
            }

            for &(target, degree) in &targets_and_degrees {
                let end_position = self.position_of(g, target);
                if end_position > self.position_of(g, port) {
                    crossings += self.tree().rank(end_position) * degree as f64;
                    self.ends.push(end_position);
                }
            }

            while let Some(end) = self.ends.pop() {
                self.tree().add(end);
            }
        }

        crossings
    }

    fn init_positions(
        &mut self,
        g: &LGraphArena,
        nodes: &[NodeId],
        ports: &mut Vec<PortId>,
        side: PortSide,
        top_down: bool,
        get_cardinalities: bool,
    ) {
        let mut num_ports = ports.len() as i32;
        if get_cardinalities {
            self.node_cardinalities = vec![0; nodes.len()];
        }
        let mut positions = self.port_positions.borrow_mut();
        let mut i = start(nodes, top_down);
        while end(i, top_down, nodes) {
            let node = nodes[i as usize];
            let node_ports = get_ports(g, node, side, top_down);
            if get_cardinalities {
                self.node_cardinalities[g[node].id as usize] = node_ports.len() as i32;
            }
            for &port in &node_ports {
                positions[g[port].id as usize] = num_ports;
                num_ports += 1;
            }
            ports.extend(node_ports);
            i += step(top_down);
        }
    }

    fn init_port_positions_counter_clockwise(
        &mut self,
        g: &LGraphArena,
        left_layer_nodes: &[NodeId],
        right_layer_nodes: &[NodeId],
    ) -> Vec<PortId> {
        let mut ports = Vec::new();
        self.init_positions(g, left_layer_nodes, &mut ports, PortSide::East, true, false);
        self.init_positions(
            g,
            right_layer_nodes,
            &mut ports,
            PortSide::West,
            false,
            false,
        );
        ports
    }

    fn init_positions_for_north_south_counting(
        &mut self,
        g: &LGraphArena,
        nodes: &[NodeId],
    ) -> Vec<PortId> {
        let mut ports = Vec::new();
        let mut stack: Vec<NodeId> = Vec::new();
        let mut last_layout_unit: Option<NodeId> = None;
        let mut index = 0;
        for &current in nodes {
            if is_layout_unit_changed(g, last_layout_unit, current) {
                index = self.empty_stack(g, &mut stack, &mut ports, STACK_SIDE, index);
            }
            if g[current]
                .props
                .has(InternalProperties::IN_LAYER_LAYOUT_UNIT)
            {
                last_layout_unit = g[current]
                    .props
                    .get_opt(InternalProperties::IN_LAYER_LAYOUT_UNIT);
            }
            match g[current].node_type {
                NodeType::Normal => {
                    for p in north_south_ports_with_incident_edges(g, current, PortSide::North) {
                        self.port_positions.borrow_mut()[g[p].id as usize] = index;
                        index += 1;
                        ports.push(p);
                    }
                    index = self.empty_stack(g, &mut stack, &mut ports, STACK_SIDE, index);
                    for p in north_south_ports_with_incident_edges(g, current, PortSide::South) {
                        self.port_positions.borrow_mut()[g[p].id as usize] = index;
                        index += 1;
                        ports.push(p);
                    }
                }
                NodeType::NorthSouthPort => {
                    let indexing = g.node_port_side_view_ports(current, INDEXING_SIDE);
                    if let Some(&p) = indexing.first() {
                        self.port_positions.borrow_mut()[g[p].id as usize] = index;
                        index += 1;
                        ports.push(p);
                    }
                    if !g.node_port_side_view_ports(current, STACK_SIDE).is_empty() {
                        stack.push(current);
                    }
                }
                NodeType::LongEdge => {
                    for p in g.node_port_side_view_ports(current, PortSide::West) {
                        self.port_positions.borrow_mut()[g[p].id as usize] = index;
                        index += 1;
                        ports.push(p);
                    }
                    for _ in g.node_port_side_view_ports(current, PortSide::East) {
                        stack.push(current);
                    }
                }
                _ => {} // nothing to do here
            }
        }
        self.empty_stack(g, &mut stack, &mut ports, STACK_SIDE, index);
        ports
    }

    fn empty_stack(
        &mut self,
        g: &LGraphArena,
        stack: &mut Vec<NodeId>,
        ports: &mut Vec<PortId>,
        side: PortSide,
        start_index: i32,
    ) -> i32 {
        let mut index = start_index;
        while let Some(dummy) = stack.pop() {
            let p = g.node_port_side_view_ports(dummy, side)[0];
            self.port_positions.borrow_mut()[g[p].id as usize] = index;
            index += 1;
            ports.push(p);
        }
        index
    }

    fn position_of(&self, g: &LGraphArena, port: PortId) -> i32 {
        self.port_positions.borrow()[g[port].id as usize]
    }
}

fn get_ports(g: &LGraphArena, node: NodeId, side: PortSide, top_down: bool) -> Vec<PortId> {
    let mut ports = g.node_port_side_view_ports(node, side);
    if side == PortSide::East {
        if !top_down {
            ports.reverse();
        }
    } else if top_down {
        ports.reverse();
    }
    ports
}

fn north_south_ports_with_incident_edges(
    g: &LGraphArena,
    node: NodeId,
    side: PortSide,
) -> Vec<PortId> {
    g.node_port_side_view_ports(node, side)
        .into_iter()
        .filter(|&p| g[p].props.has(InternalProperties::PORT_DUMMY))
        .collect()
}

fn start(nodes: &[NodeId], top_down: bool) -> i32 {
    if top_down {
        0
    } else {
        nodes.len() as i32 - 1
    }
}

fn end(i: i32, top_down: bool, nodes: &[NodeId]) -> bool {
    if top_down {
        i < nodes.len() as i32
    } else {
        i >= 0
    }
}

fn step(top_down: bool) -> i32 {
    if top_down {
        1
    } else {
        -1
    }
}

/// `isInLayer(edge)`: both ends in one layer.
pub(crate) fn is_in_layer(g: &LGraphArena, edge: EdgeId) -> bool {
    let source_layer = g[g[g[edge].source.expect("a source")].owner.expect("a node")].layer;
    let target_layer = g[g[g[edge].target.expect("a target")].owner.expect("a node")].layer;
    source_layer == target_layer
}

/// `otherEndOf(edge, fromPort)`.
pub(crate) fn other_end_of(g: &LGraphArena, edge: EdgeId, from_port: PortId) -> PortId {
    if Some(from_port) == g[edge].source {
        g[edge].target.expect("a target")
    } else {
        g[edge].source.expect("a source")
    }
}

fn is_port_self_loop(g: &LGraphArena, edge: EdgeId) -> bool {
    g[edge].source == g[edge].target
}

fn is_layout_unit_changed(g: &LGraphArena, last_unit: Option<NodeId>, node: NodeId) -> bool {
    let Some(last_unit) = last_unit else {
        return false;
    };
    if last_unit == node || !g[node].props.has(InternalProperties::IN_LAYER_LAYOUT_UNIT) {
        return false;
    }
    let unit = g[node]
        .props
        .get_opt(InternalProperties::IN_LAYER_LAYOUT_UNIT);
    unit != Some(last_unit)
}
