// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/
// AbstractBarycenterPortDistributor.java. Changes: the two subclasses are a `kind` whose
// `calculatePortRanks(node, rankSum, type)` is in their own files; `float` is `f64` (GWT never
// rounds to single precision); the IInitializable methods are called by GraphInfoHolder in
// ELK's order; the port list is sorted as a copy and written back, as GWT's Collections.sort
// does.

use super::layer_total_port_distributor;
use super::node_relative_port_distributor;
use crate::alg::layered::graph::{LGraphArena, NodeId, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::port_type::PortType;
use crate::core::options::port_side::PortSide;
use crate::java::lang::{double, math};
use crate::java::util::{sort, JavaEnum};

/// The subclass of the distributor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarycenterPortDistributorKind {
    /// `NodeRelativePortDistributor`.
    NodeRelative,
    /// `LayerTotalPortDistributor`.
    LayerTotal,
}

/// `AbstractBarycenterPortDistributor`: sorts the ports of each node by the barycenter of the
/// ports they connect to.
#[derive(Debug)]
pub struct AbstractBarycenterPortDistributor {
    kind: BarycenterPortDistributorKind,
    port_ranks: Vec<f64>,
    min_barycenter: f64,
    max_barycenter: f64,
    node_positions: Vec<Vec<i32>>,
    port_barycenter: Vec<f64>,
    in_layer_ports: Vec<PortId>,
    n_ports: i32,
}

impl AbstractBarycenterPortDistributor {
    /// The subclass constructor `new …PortDistributor(numLayers)`.
    pub fn new(kind: BarycenterPortDistributorKind, num_layers: usize) -> Self {
        AbstractBarycenterPortDistributor {
            kind,
            port_ranks: Vec::new(),
            min_barycenter: 0.0,
            max_barycenter: 0.0,
            node_positions: vec![Vec::new(); num_layers],
            port_barycenter: Vec::new(),
            in_layer_ports: Vec::new(),
            n_ports: 0,
        }
    }

    /// `getPortRanks()`.
    pub fn port_ranks(&self) -> &[f64] {
        &self.port_ranks
    }

    /// `getPortRanks()`, for the subclasses that fill it.
    pub(crate) fn port_ranks_mut(&mut self) -> &mut [f64] {
        &mut self.port_ranks
    }

    /// `distributePortsWhileSweeping(nodeOrder, currentIndex, isForwardSweep)`.
    pub fn distribute_ports_while_sweeping(
        &mut self,
        g: &mut LGraphArena,
        node_order: &[Vec<NodeId>],
        current_index: usize,
        is_forward_sweep: bool,
    ) -> bool {
        self.update_node_positions(g, node_order, current_index);
        let free_layer = &node_order[current_index];
        let side = if is_forward_sweep {
            PortSide::West
        } else {
            PortSide::East
        };

        if is_not_first_layer(node_order.len(), current_index, is_forward_sweep) {
            let fixed_layer = if is_forward_sweep {
                &node_order[current_index - 1]
            } else {
                &node_order[current_index + 1]
            };
            self.calculate_port_ranks(g, fixed_layer, port_type_for(is_forward_sweep));
            for &node in free_layer {
                self.distribute_ports(g, node, side);
            }

            self.calculate_port_ranks(g, free_layer, port_type_for(!is_forward_sweep));
            for &node in fixed_layer {
                if g[node].nested_graph.is_none() {
                    self.distribute_ports(g, node, side.opposed());
                }
            }
        } else {
            for &node in free_layer {
                self.distribute_ports(g, node, side);
            }
        }

        // Barycenter port distributor can not be used with always improving crossing
        // minimization heuristics which do not need to count.
        false
    }

    /// `calculatePortRanks(layer, portType)`.
    pub fn calculate_port_ranks(&mut self, g: &LGraphArena, layer: &[NodeId], port_type: PortType) {
        let mut consumed_rank = 0.0;
        for &node in layer {
            consumed_rank += self.calculate_node_port_ranks(g, node, consumed_rank, port_type);
        }
    }

    /// `calculatePortRanks(node, rankSum, type)`, the subclass's.
    fn calculate_node_port_ranks(
        &mut self,
        g: &LGraphArena,
        node: NodeId,
        rank_sum: f64,
        port_type: PortType,
    ) -> f64 {
        match self.kind {
            BarycenterPortDistributorKind::NodeRelative => {
                node_relative_port_distributor::calculate_port_ranks(
                    self, g, node, rank_sum, port_type,
                )
            }
            BarycenterPortDistributorKind::LayerTotal => {
                layer_total_port_distributor::calculate_port_ranks(
                    self, g, node, rank_sum, port_type,
                )
            }
        }
    }

    /// `distributePorts(node, side)`.
    fn distribute_ports(&mut self, g: &mut LGraphArena, node: NodeId, side: PortSide) {
        if !g[node]
            .props
            .get(LayeredOptions::PORT_CONSTRAINTS)
            .is_order_fixed()
        {
            // the order of ports on the given side is important
            self.distribute_ports_of(g, node, side);
            self.distribute_ports_of(g, node, PortSide::South);
            self.distribute_ports_of(g, node, PortSide::North);
            // sort the ports by considering the side, type, and barycenter values
            self.sort_ports(g, node);
        }
    }

    /// `distributePorts(node, ports)` with `ports = node.getPorts(side)`.
    fn distribute_ports_of(&mut self, g: &LGraphArena, node: NodeId, side: PortSide) {
        self.in_layer_ports.clear();
        let ports: Vec<PortId> = g[node]
            .ports
            .iter()
            .copied()
            .filter(|&p| g[p].side == side)
            .collect();
        self.iterate_ports_and_collect_in_layer_ports(g, node, &ports);
        if !self.in_layer_ports.is_empty() {
            self.calculate_in_layer_ports_barycenter_values(g, node);
        }
    }

    fn iterate_ports_and_collect_in_layer_ports(
        &mut self,
        g: &LGraphArena,
        node: NodeId,
        ports: &[PortId],
    ) {
        self.min_barycenter = 0.0;
        self.max_barycenter = 0.0;

        // a float value large enough to ensure that barycenters of south ports work fine
        let layer = g[node].layer.expect("a node in a layer");
        let absurdly_large_float = (2 * g[layer].nodes.len() + 1) as f64;
        // calculate barycenter values for the ports of the node
        'port_iteration: for &port in ports {
            let north_south_port =
                g[port].side == PortSide::North || g[port].side == PortSide::South;
            let mut sum = 0.0;
            if north_south_port {
                // Find the port dummy that represents the port
                let Some(port_dummy) = g[port].props.get_opt(InternalProperties::PORT_DUMMY) else {
                    continue;
                };
                sum += self.deal_with_north_south_ports(g, absurdly_large_float, port, port_dummy);
            } else {
                // add up all ranks of connected ports
                for &outgoing_edge in &g[port].outgoing_edges {
                    let connected_port = g[outgoing_edge].target.expect("a target");
                    if g[g[connected_port].owner.expect("a node")].layer == g[node].layer {
                        self.in_layer_ports.push(port);
                        continue 'port_iteration;
                    } else {
                        // outgoing edges go to the subsequent layer and are seen clockwise
                        sum += self.port_ranks[g[connected_port].id as usize];
                    }
                }

                for &incoming_edge in &g[port].incoming_edges {
                    let connected_port = g[incoming_edge].source.expect("a source");
                    if g[g[connected_port].owner.expect("a node")].layer == g[node].layer {
                        self.in_layer_ports.push(port);
                        continue 'port_iteration;
                    } else {
                        // incoming edges go to the preceding layer and are seen
                        // counter-clockwise
                        sum -= self.port_ranks[g[connected_port].id as usize];
                    }
                }
            }

            let degree = g.port_degree(port);
            if degree > 0 {
                let id = g[port].id as usize;
                self.port_barycenter[id] = sum / degree as f64;
                self.min_barycenter = math::min(self.min_barycenter, self.port_barycenter[id]);
                self.max_barycenter = math::max(self.max_barycenter, self.port_barycenter[id]);
            } else if north_south_port {
                // For moving dummy-less ports to the sides of the node
                self.port_barycenter[g[port].id as usize] = sum;
            }
        }
    }

    fn calculate_in_layer_ports_barycenter_values(&mut self, g: &LGraphArena, node: NodeId) {
        // go through the list of in-layer ports and calculate their barycenter values
        let node_index_in_layer = self.position_of(g, node) + 1;
        let layer = g[node].layer.expect("a node in a layer");
        let layer_size = g[layer].nodes.len() as i32 + 1;
        for &in_layer_port in &self.in_layer_ports.clone() {
            // add the indices of all connected in-layer ports
            let mut sum = 0;
            let mut in_layer_connections = 0;
            for connected_port in g.port_connected_ports(in_layer_port) {
                let connected_node = g[connected_port].owner.expect("a node");
                if g[connected_node].layer == g[node].layer {
                    sum += self.position_of(g, connected_node) + 1;
                    in_layer_connections += 1;
                }
            }

            // the port's barycenter value is the mean index of connected nodes
            let barycenter = sum as f64 / in_layer_connections as f64;

            // set the in-layer port's rank
            let port_side = g[in_layer_port].side;
            let id = g[in_layer_port].id as usize;
            if port_side == PortSide::East {
                if barycenter < node_index_in_layer as f64 {
                    // take a low value in order to have the port above
                    self.port_barycenter[id] = self.min_barycenter - barycenter;
                } else {
                    // take a high value in order to have the port below
                    self.port_barycenter[id] =
                        self.max_barycenter + (layer_size as f64 - barycenter);
                }
            } else if port_side == PortSide::West {
                if barycenter < node_index_in_layer as f64 {
                    // take a high value in order to have the port above
                    self.port_barycenter[id] = self.max_barycenter + barycenter;
                } else {
                    // take a low value in order to have the port below
                    self.port_barycenter[id] =
                        self.min_barycenter - (layer_size as f64 - barycenter);
                }
            }
        }
    }

    fn deal_with_north_south_ports(
        &self,
        g: &LGraphArena,
        absurdly_large_float: f64,
        port: PortId,
        port_dummy: NodeId,
    ) -> f64 {
        // Find out if it's an input port, an output port, or both
        let mut input = false;
        let mut output = false;
        for &port_dummy_port in &g[port_dummy].ports {
            if g[port_dummy_port].props.get_opt(InternalProperties::ORIGIN)
                == Some(crate::alg::layered::graph::Origin::LPort(port))
            {
                if !g[port_dummy_port].outgoing_edges.is_empty() {
                    output = true;
                } else if !g[port_dummy_port].incoming_edges.is_empty() {
                    input = true;
                }
            }
        }

        let mut sum = 0.0;
        if input && input ^ output {
            // It's an input port
            sum = if g[port].side == PortSide::North {
                (-self.position_of(g, port_dummy)) as f64
            } else {
                absurdly_large_float - self.position_of(g, port_dummy) as f64
            };
        } else if output && input ^ output {
            // It's an output port
            sum = self.position_of(g, port_dummy) as f64 + 1.0;
        } else if input && output {
            // It's both, an input and an output port; it must thus be placed in the middle
            sum = if g[port].side == PortSide::North {
                0.0
            } else {
                absurdly_large_float / 2.0
            };
        }
        sum
    }

    fn position_of(&self, g: &LGraphArena, node: NodeId) -> i32 {
        let layer = g[node].layer.expect("a node in a layer");
        self.node_positions[g[layer].id as usize][g[node].id as usize]
    }

    fn update_node_positions(
        &mut self,
        g: &LGraphArena,
        node_order: &[Vec<NodeId>],
        current_index: usize,
    ) {
        let layer = &node_order[current_index];
        for (i, &node) in layer.iter().enumerate() {
            let l = g[node].layer.expect("a node in a layer");
            self.node_positions[g[l].id as usize][g[node].id as usize] = i as i32;
        }
    }

    /// `sortPorts(node)`: by side, then by barycenter (ports without one first).
    fn sort_ports(&self, g: &mut LGraphArena, node: NodeId) {
        let mut ports = g[node].ports.clone();
        {
            let g: &LGraphArena = g;
            sort(&mut ports, |&port1, &port2| {
                let side1 = g[port1].side;
                let side2 = g[port2].side;
                if side1 != side2 {
                    side1.ordinal() as i32 - side2.ordinal() as i32
                } else {
                    let port1_bary = self.port_barycenter[g[port1].id as usize];
                    let port2_bary = self.port_barycenter[g[port2].id as usize];
                    if port1_bary == 0.0 && port2_bary == 0.0 {
                        0
                    } else if port1_bary == 0.0 {
                        -1
                    } else if port2_bary == 0.0 {
                        1
                    } else {
                        double::compare(port1_bary, port2_bary)
                    }
                }
            });
        }
        g[node].ports = ports;
    }

    /// `initAtLayerLevel(l, nodeOrder)`.
    pub fn init_at_layer_level(&mut self, l: usize, layer_len: usize) {
        self.node_positions[l] = vec![0; layer_len];
    }

    /// `initAtNodeLevel(l, n, nodeOrder)`.
    pub fn init_at_node_level(&mut self, g: &mut LGraphArena, l: usize, n: usize, node: NodeId) {
        g[node].id = n as i32;
        self.node_positions[l][n] = n as i32;
    }

    /// `initAtPortLevel(l, n, p, nodeOrder)`.
    pub fn init_at_port_level(&mut self, g: &mut LGraphArena, port: PortId) {
        g[port].id = self.n_ports;
        self.n_ports += 1;
    }

    /// `initAfterTraversal()`.
    pub fn init_after_traversal(&mut self) {
        self.port_ranks = vec![0.0; self.n_ports as usize];
        self.port_barycenter = vec![0.0; self.n_ports as usize];
    }
}

fn is_not_first_layer(length: usize, current_index: usize, is_forward_sweep: bool) -> bool {
    if is_forward_sweep {
        current_index != 0
    } else {
        current_index != length - 1
    }
}

fn port_type_for(is_forward_sweep: bool) -> PortType {
    if is_forward_sweep {
        PortType::Output
    } else {
        PortType::Input
    }
}
