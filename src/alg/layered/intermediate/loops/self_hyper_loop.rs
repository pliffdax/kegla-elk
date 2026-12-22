// Copyright (c) 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// loops/SelfHyperLoop.java. Changes: an element of its SelfLoopHolder (see self_loop_holder.rs),
// which is not stored in it; ports and edges are indices into the holder's. The HashSet of edges
// is GWT's, keyed by each edge's identity hash, drawn where Java hashes the edge. So far the
// structural part, which SelfLoopPreProcessor builds (slice S2), computePortsPerSide with the
// loop type, which SelfLoopPortRestorer needs (slice S4), and the leftmost and rightmost ports,
// occupied port sides and routing slots, which SelfLoopRouter sets (slice S6). setRoutingSlot,
// which also raises the holder's slot count, is SelfLoopHolder::set_routing_slot (the holder
// owns the loop). The loop carries the identity hash Object.hashCode() gives it (it is a key of
// RoutingSlotAssigner's HashMaps).

use crate::alg::layered::graph::{LGraphArena, NodeId};
use crate::alg::layered::intermediate::loops::self_hyper_loop_labels::SelfHyperLoopLabels;
use crate::alg::layered::intermediate::loops::self_loop_edge::SelfLoopEdge;
use crate::alg::layered::intermediate::loops::self_loop_port::SelfLoopPort;
use crate::alg::layered::intermediate::loops::self_loop_type::SelfLoopType;
use crate::core::options::port_side::PortSide;
use crate::java::lang::object::{IdentityHash, IdentityKey};
use crate::java::util::{EnumSet, HashSet, JavaEnum};

/// `SelfHyperLoop`: self loops of one node that share ports, routed together.
#[derive(Debug, Default)]
pub struct SelfHyperLoop {
    /// The holder's self loop ports of this loop, in the order they joined it.
    sl_ports: Vec<usize>,
    /// The holder's self loop edges of this loop.
    sl_edges: HashSet<IdentityKey<usize>>,
    sl_labels: Option<SelfHyperLoopLabels>,
    self_loop_type: Option<SelfLoopType>,
    /// `slPortsBySide`: an ArrayListMultimap, whose keys (a GWT HashMap of identity-hashed enum
    /// constants) iterate in the order they were first put.
    sl_ports_by_side: Option<Vec<(PortSide, Vec<usize>)>>,
    /// `leftmostPort`: an index into the holder's ports.
    leftmost_port: Option<usize>,
    /// `rightmostPort`.
    rightmost_port: Option<usize>,
    /// `occupiedPortSides`.
    occupied_port_sides: EnumSet<PortSide>,
    /// `routingSlot`, by the port side's ordinal.
    pub(crate) routing_slot: [i32; 5],
    /// `$H`, drawn at the first `hashCode()` call.
    pub(crate) hash: IdentityHash,
}

impl SelfHyperLoop {
    /// `computePortsPerSide()`: groups the loop's ports by side and derives the loop type. The
    /// ports are the holder's (`ports`).
    pub fn compute_ports_per_side(&mut self, g: &LGraphArena, ports: &[SelfLoopPort]) {
        let mut by_side: Vec<(PortSide, Vec<usize>)> = Vec::new();
        for &sl_port in &self.sl_ports {
            let port_side = g[ports[sl_port].l_port()].side;
            match by_side.iter_mut().find(|(s, _)| *s == port_side) {
                Some((_, list)) => list.push(sl_port),
                None => by_side.push((port_side, vec![sl_port])),
            }
        }
        let mut sides = EnumSet::none_of();
        for (side, _) in &by_side {
            sides.add(*side);
        }
        self.self_loop_type = SelfLoopType::from_port_sides(&sides);
        self.sl_ports_by_side = Some(by_side);
    }

    /// `getSelfLoopType()`.
    pub fn self_loop_type(&self) -> Option<SelfLoopType> {
        self.self_loop_type
    }

    /// `getSLPortsBySide().keySet()`, in the multimap's order.
    pub fn sl_port_sides(&self) -> Vec<PortSide> {
        self.sl_ports_by_side
            .as_ref()
            .expect("ports per side computed")
            .iter()
            .map(|(s, _)| *s)
            .collect()
    }

    /// `getSLPortsBySide(portSide)`: empty if the loop has no port on that side.
    pub fn sl_ports_by_side(&self, port_side: PortSide) -> Vec<usize> {
        self.sl_ports_by_side
            .as_ref()
            .expect("ports per side computed")
            .iter()
            .find(|(s, _)| *s == port_side)
            .map(|(_, l)| l.clone())
            .unwrap_or_default()
    }

    /// `hasSLPortsOnSide(portSide)`.
    pub fn has_sl_ports_on_side(&self, port_side: PortSide) -> bool {
        self.sl_ports_by_side
            .as_ref()
            .expect("ports per side computed")
            .iter()
            .any(|(s, _)| *s == port_side)
    }

    /// `getLeftmostPort()`: an index into the holder's ports.
    pub fn leftmost_port(&self) -> Option<usize> {
        self.leftmost_port
    }

    /// `setLeftmostPort(leftmostPort)`.
    pub fn set_leftmost_port(&mut self, leftmost_port: usize) {
        self.leftmost_port = Some(leftmost_port);
    }

    /// `getRightmostPort()`.
    pub fn rightmost_port(&self) -> Option<usize> {
        self.rightmost_port
    }

    /// `setRightmostPort(rightmostPort)`.
    pub fn set_rightmost_port(&mut self, rightmost_port: usize) {
        self.rightmost_port = Some(rightmost_port);
    }

    /// `getOccupiedPortSides()`.
    pub fn occupied_port_sides(&self) -> &EnumSet<PortSide> {
        &self.occupied_port_sides
    }

    /// `getOccupiedPortSides()`, to add to it.
    pub fn occupied_port_sides_mut(&mut self) -> &mut EnumSet<PortSide> {
        &mut self.occupied_port_sides
    }

    /// `getRoutingSlot(portSide)`.
    pub fn routing_slot(&self, port_side: PortSide) -> i32 {
        self.routing_slot[port_side.ordinal()]
    }

    /// `getSLLabels()`, to change the labels' placement.
    pub fn sl_labels_mut(&mut self) -> Option<&mut SelfHyperLoopLabels> {
        self.sl_labels.as_mut()
    }

    /// `getSLPorts()`, for changing the order (PortSideAssigner sorts it in place).
    pub fn sl_ports_mut(&mut self) -> &mut Vec<usize> {
        &mut self.sl_ports
    }
    /// `new SelfHyperLoop(slHolder)`.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// `addSelfLoopEdge(slEdge)`: adds the edge (`edge`, an index into `sl_edges` of the holder
    /// of `l_node`), its ports and its labels, unless it is part of the loop already. `this` is
    /// the loop's index in the holder.
    pub(crate) fn add_self_loop_edge(
        &mut self,
        this: usize,
        edge: usize,
        sl_edges: &mut [SelfLoopEdge],
        g: &LGraphArena,
        l_node: NodeId,
    ) {
        let key = IdentityKey::new(sl_edges[edge].hash.get(&g.hashes), edge);
        if self.sl_edges.insert(key) {
            sl_edges[edge].set_sl_hyper_loop(this);

            let sl_source = sl_edges[edge].sl_source();
            if !self.sl_ports.contains(&sl_source) {
                self.sl_ports.push(sl_source);
            }

            let sl_target = sl_edges[edge].sl_target();
            if !self.sl_ports.contains(&sl_target) {
                self.sl_ports.push(sl_target);
            }

            // Check if we need to take care of any edge labels
            let l_labels = &g[sl_edges[edge].l_edge()].labels;
            if !l_labels.is_empty() {
                self.sl_labels
                    .get_or_insert_with(|| SelfHyperLoopLabels::new(g, l_node))
                    .add_l_labels(g, l_labels);
            }
        }
    }

    /// `getSLPorts()`: indices into the holder's ports.
    pub fn sl_ports(&self) -> &[usize] {
        &self.sl_ports
    }

    /// `getSLEdges()`: indices into the holder's edges, in the set's iteration order.
    pub fn sl_edges(&self) -> impl Iterator<Item = usize> + '_ {
        self.sl_edges.iter().map(|k| k.object)
    }

    /// `getSLLabels()`.
    pub fn sl_labels(&self) -> Option<&SelfHyperLoopLabels> {
        self.sl_labels.as_ref()
    }
}
