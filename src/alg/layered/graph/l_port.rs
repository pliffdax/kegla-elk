// Copyright (c) 2010, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/LPort.java.
// Changes: an arena element (see l_graph.rs); methods that change other elements (setNode) and
// iterators over other elements (getConnectedPorts) are methods of the arena returning vectors;
// the port carries its id in the corpus's trace.

use super::l_graph::{LGraphArena, LabelId, NodeId, PortId};
use super::l_node::remove_first;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::core::options::port_side::PortSide;
use crate::graph::properties::Properties;
use crate::java::lang::object::{IdentityHash, IdentityKey};
use crate::trace::dump::{ElementKind, TraceId};

use super::l_graph::EdgeId;

/// `LPort`.
#[derive(Debug)]
pub struct LPort {
    pub id: i32,
    pub props: Properties,
    pub hash: IdentityHash,
    /// `getPosition()`, relative to the node.
    pub pos: KVector,
    pub size: KVector,
    /// `getNode()`.
    pub owner: Option<NodeId>,
    /// `getSide()`.
    pub side: PortSide,
    /// `getAnchor()`, relative to the port.
    pub anchor: KVector,
    /// `isExplicitlySuppliedPortAnchor()`.
    pub explicitly_supplied_port_anchor: bool,
    /// `getMargin()`.
    pub margin: Spacing,
    pub labels: Vec<LabelId>,
    pub incoming_edges: Vec<EdgeId>,
    pub outgoing_edges: Vec<EdgeId>,
    /// `isConnectedToExternalNodes()`.
    pub connected_to_external_nodes: bool,
    /// The element's id in the corpus's trace (`crate::trace::dump::TraceId`).
    pub trace_id: TraceId,
}

impl LGraphArena {
    /// `new LPort()`.
    pub fn new_port(&mut self) -> PortId {
        let id = PortId(self.ports.len() as u32);
        let trace_id = self.new_trace_id(ElementKind::Port);
        self.ports.push(LPort {
            id: 0,
            props: Properties::default(),
            hash: IdentityHash::default(),
            pos: KVector::default(),
            size: KVector::default(),
            owner: None,
            side: PortSide::Undefined,
            anchor: KVector::default(),
            explicitly_supplied_port_anchor: false,
            margin: Spacing::default(),
            labels: Vec::new(),
            incoming_edges: Vec::new(),
            outgoing_edges: Vec::new(),
            connected_to_external_nodes: true,
            trace_id,
        });
        id
    }

    /// `LPort.setNode(node)`: moves the port to the end of `node`'s ports.
    pub fn port_set_node(&mut self, port: PortId, node: Option<NodeId>) {
        if let Some(old) = self[port].owner {
            remove_first(&mut self[old].ports, port);
        }
        self[port].owner = node;
        if let Some(new) = node {
            self[new].ports.push(port);
        }
    }

    /// `LPort.setSide(side)`: also moves the anchor to the middle of that side, unless the
    /// anchor was given explicitly.
    pub fn port_set_side(&mut self, port: PortId, side: PortSide) {
        let p = &mut self[port];
        p.side = side;
        if !p.explicitly_supplied_port_anchor {
            match side {
                PortSide::North => {
                    p.anchor.x = p.size.x / 2.0;
                    p.anchor.y = 0.0;
                }
                PortSide::East => {
                    p.anchor.x = p.size.x;
                    p.anchor.y = p.size.y / 2.0;
                }
                PortSide::South => {
                    p.anchor.x = p.size.x / 2.0;
                    p.anchor.y = p.size.y;
                }
                PortSide::West => {
                    p.anchor.x = 0.0;
                    p.anchor.y = p.size.y / 2.0;
                }
                PortSide::Undefined => {}
            }
        }
    }

    /// `LPort.getAbsoluteAnchor()`: node position + port position + anchor.
    pub fn port_absolute_anchor(&self, port: PortId) -> KVector {
        let p = &self[port];
        let node = p.owner.expect("a port of a node");
        KVector::sum(&[self[node].pos, p.pos, p.anchor])
    }

    /// `LPort.getIndex()`: the port's position in its node's ports, or `-1`.
    pub fn port_index(&self, port: PortId) -> i32 {
        match self[port].owner {
            None => -1,
            Some(n) => self[n]
                .ports
                .iter()
                .position(|&p| p == port)
                .map_or(-1, |i| i as i32),
        }
    }

    /// `LPort.getDegree()`.
    pub fn port_degree(&self, port: PortId) -> usize {
        self[port].incoming_edges.len() + self[port].outgoing_edges.len()
    }

    /// `LPort.getPredecessorPorts()`: the source of each incoming edge.
    pub fn port_predecessor_ports(&self, port: PortId) -> Vec<PortId> {
        self[port]
            .incoming_edges
            .iter()
            .filter_map(|&e| self[e].source)
            .collect()
    }

    /// `LPort.getSuccessorPorts()`: the target of each outgoing edge.
    pub fn port_successor_ports(&self, port: PortId) -> Vec<PortId> {
        self[port]
            .outgoing_edges
            .iter()
            .filter_map(|&e| self[e].target)
            .collect()
    }

    /// `LPort.getConnectedPorts()`: predecessors, then successors.
    pub fn port_connected_ports(&self, port: PortId) -> Vec<PortId> {
        let mut v = self.port_predecessor_ports(port);
        v.extend(self.port_successor_ports(port));
        v
    }

    /// `LPort.getConnectedEdges()`: incoming, then outgoing edges.
    pub fn port_connected_edges(&self, port: PortId) -> Vec<EdgeId> {
        let mut v = self[port].incoming_edges.clone();
        v.extend(self[port].outgoing_edges.iter().copied());
        v
    }

    /// `LPort.getNetFlow()`: incoming minus outgoing edges.
    pub fn port_net_flow(&self, port: PortId) -> i32 {
        self[port].incoming_edges.len() as i32 - self[port].outgoing_edges.len() as i32
    }

    /// `hashCode()`, inherited from `Object`: the port as a key of a GWT hash container, drawing
    /// its `$H` on the first call.
    pub fn port_key(&self, port: PortId) -> IdentityKey<PortId> {
        IdentityKey::new(self[port].hash.get(&self.hashes), port)
    }
}
