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
// loops/SelfLoopHolder.java. Changes: the holder owns its self loop ports, edges and hyper loops
// in vectors, and they refer to each other by index there (Java's objects refer to each other
// directly); the node's property holds it as a shared reference (SelfLoopHolderRef), as Java
// holds the object. The LinkedHashMap of ports is keyed by each port's identity hash, drawn
// where Java hashes the port. needsSelfLoopProcessing short-circuits as anyMatch does.
// SelfHyperLoop.setRoutingSlot is set_routing_slot here, since it changes the holder's count.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::alg::layered::graph::{LGraphArena, NodeId, NodeType, PortId};
use crate::alg::layered::intermediate::loops::self_hyper_loop::SelfHyperLoop;
use crate::alg::layered::intermediate::loops::self_loop_edge::SelfLoopEdge;
use crate::alg::layered::intermediate::loops::self_loop_port::SelfLoopPort;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::options::port_side::PortSide;
use crate::java::lang::math;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{JavaEnum, LinkedHashMap};

/// The value of `InternalProperties.SELF_LOOP_HOLDER`: the holder, shared by reference.
pub type SelfLoopHolderRef = Rc<RefCell<SelfLoopHolder>>;

const UNVISITED: i32 = 0;
const VISITED: i32 = 1;

/// `SelfLoopHolder`: the self loops of one node, taken out of the graph while the node is laid
/// out without them.
#[derive(Debug)]
pub struct SelfLoopHolder {
    l_node: NodeId,
    sl_hyper_loops: Vec<SelfHyperLoop>,
    /// `slPorts`: each port with self loops, to its index in `ports`, in insertion order.
    sl_port_map: LinkedHashMap<IdentityKey<PortId>, usize>,
    /// The `SelfLoopPort` objects.
    ports: Vec<SelfLoopPort>,
    /// The `SelfLoopEdge` objects, in construction order.
    edges: Vec<SelfLoopEdge>,
    are_ports_hidden: bool,
    routing_slot_count: [i32; 5],
}

impl SelfLoopHolder {
    fn new(node: NodeId) -> Self {
        SelfLoopHolder {
            l_node: node,
            sl_hyper_loops: Vec::new(),
            sl_port_map: LinkedHashMap::new(),
            ports: Vec::new(),
            edges: Vec::new(),
            are_ports_hidden: false,
            routing_slot_count: [0; 5],
        }
    }

    /// `install(lNode)`: creates the holder of the node, sets it as the node's
    /// `SELF_LOOP_HOLDER` and gathers the node's self loops into hyper loops.
    pub fn install(g: &mut LGraphArena, l_node: NodeId) -> SelfLoopHolderRef {
        let holder = Rc::new(RefCell::new(SelfLoopHolder::new(l_node)));
        g[l_node]
            .props
            .set(InternalProperties::SELF_LOOP_HOLDER, Rc::clone(&holder));

        holder.borrow_mut().initialize(g);

        holder
    }

    /// `needsSelfLoopProcessing(lNode)`: a normal node with an outgoing self loop.
    pub fn needs_self_loop_processing(g: &LGraphArena, l_node: NodeId) -> bool {
        if g[l_node].node_type != NodeType::Normal {
            return false;
        }

        g.node_outgoing_edges(l_node)
            .into_iter()
            .any(|edge| g.edge_is_self_loop(edge))
    }

    /// `initialize()`.
    fn initialize(&mut self, g: &mut LGraphArena) {
        // Create self loop edges and ports for every self loop
        for l_edge in g.node_outgoing_edges(self.l_node) {
            if g.edge_is_self_loop(l_edge) {
                let source = self.self_loop_port_for(g, g[l_edge].source.expect("a source"));
                let target = self.self_loop_port_for(g, g[l_edge].target.expect("a target"));
                let index = self.edges.len();
                self.edges.push(SelfLoopEdge::new(l_edge, source, target));
                self.ports[source].outgoing_sl_edges.push(index);
                self.ports[target].incoming_sl_edges.push(index);
            }
        }

        // Reset port IDs for the BFS we're about to run
        for &sl_port in self.sl_port_map.values() {
            let l_port = self.ports[sl_port].l_port();
            g[l_port].id = UNVISITED;
        }

        // Run BFS at every port to gather the edges into hyperloops
        let sl_ports: Vec<usize> = self.sl_port_map.values().copied().collect();
        for sl_port in sl_ports {
            if g[self.ports[sl_port].l_port()].id == UNVISITED {
                let sl_loop = self.initialize_hyper_loop(g, sl_port);
                self.sl_hyper_loops.push(sl_loop);
            }
        }
    }

    /// `selfLoopPortFor(lport)`: the port's self loop port, made on first use.
    fn self_loop_port_for(&mut self, g: &LGraphArena, lport: PortId) -> usize {
        if !self.sl_port_map.contains_key(&g.port_key(lport)) {
            let index = self.ports.len();
            self.ports.push(SelfLoopPort::new(g, lport));
            self.sl_port_map.insert(g.port_key(lport), index);
        }

        *self
            .sl_port_map
            .get(&g.port_key(lport))
            .expect("a self loop port")
    }

    /// `initializeHyperLoop(slPort)`: the hyper loop of every self loop reachable from the port.
    fn initialize_hyper_loop(&mut self, g: &mut LGraphArena, sl_port: usize) -> SelfHyperLoop {
        let mut sl_loop = SelfHyperLoop::new();
        let this = self.sl_hyper_loops.len();

        // Run a BFS starting at the port
        let mut bfs_queue: VecDeque<usize> = VecDeque::new();
        bfs_queue.push_back(sl_port);

        while let Some(current_sl_port) = bfs_queue.pop_front() {
            let l_port = self.ports[current_sl_port].l_port();
            g[l_port].id = VISITED;

            // Add each outgoing edge to our hyper loop
            for sl_edge in self.ports[current_sl_port].outgoing_sl_edges.clone() {
                sl_loop.add_self_loop_edge(this, sl_edge, &mut self.edges, g, self.l_node);

                let sl_target_port = self.edges[sl_edge].sl_target();
                if g[self.ports[sl_target_port].l_port()].id == UNVISITED {
                    bfs_queue.push_back(sl_target_port);
                }
            }

            // Add each incoming edge to our hyper loop
            for sl_edge in self.ports[current_sl_port].incoming_sl_edges.clone() {
                sl_loop.add_self_loop_edge(this, sl_edge, &mut self.edges, g, self.l_node);

                let sl_source_port = self.edges[sl_edge].sl_source();
                if g[self.ports[sl_source_port].l_port()].id == UNVISITED {
                    bfs_queue.push_back(sl_source_port);
                }
            }
        }

        sl_loop
    }

    /// `getLNode()`.
    pub fn l_node(&self) -> NodeId {
        self.l_node
    }

    /// `getSLHyperLoops()`.
    pub fn sl_hyper_loops(&self) -> &[SelfHyperLoop] {
        &self.sl_hyper_loops
    }

    /// `getSLHyperLoops()`, for changing the loops, with the holder's ports.
    pub fn sl_hyper_loops_and_ports_mut(&mut self) -> (&mut [SelfHyperLoop], &mut [SelfLoopPort]) {
        (&mut self.sl_hyper_loops, &mut self.ports)
    }

    /// `getSLPortMap().get(lPort)`: the index into [`ports`](Self::ports) of the port's self loop
    /// port, if it has one.
    pub fn sl_port_map_get(&self, key: &IdentityKey<PortId>) -> Option<usize> {
        self.sl_port_map.get(key).copied()
    }

    /// `getSLPortMap().values()`: indices into [`ports`](Self::ports), in insertion order.
    pub fn sl_port_map_values(&self) -> Vec<usize> {
        self.sl_port_map.values().copied().collect()
    }

    /// The self loop ports, by index.
    pub fn ports(&self) -> &[SelfLoopPort] {
        &self.ports
    }

    /// The self loop ports, by index, for changing them.
    pub fn ports_mut(&mut self) -> &mut [SelfLoopPort] {
        &mut self.ports
    }

    /// The self loop edges, by index.
    pub fn edges(&self) -> &[SelfLoopEdge] {
        &self.edges
    }

    /// `arePortsHidden()`.
    pub fn are_ports_hidden(&self) -> bool {
        self.are_ports_hidden
    }

    /// `setPortsHidden(hidden)`.
    pub fn set_ports_hidden(&mut self, hidden: bool) {
        self.are_ports_hidden = hidden;
    }

    /// `getRoutingSlotCount()`.
    pub fn routing_slot_count(&mut self) -> &mut [i32; 5] {
        &mut self.routing_slot_count
    }

    /// `getSLHyperLoops()`, for changing the loops.
    pub fn sl_hyper_loops_mut(&mut self) -> &mut [SelfHyperLoop] {
        &mut self.sl_hyper_loops
    }

    /// `slLoop.setRoutingSlot(portSide, slot)` of the loop with index `sl_loop`: sets the slot
    /// and raises the holder's slot count on that side.
    pub fn set_routing_slot(&mut self, sl_loop: usize, port_side: PortSide, slot: i32) {
        self.sl_hyper_loops[sl_loop].routing_slot[port_side.ordinal()] = slot;

        let slot_count = &mut self.routing_slot_count;
        slot_count[port_side.ordinal()] = math::max_int(slot_count[port_side.ordinal()], slot + 1);
    }
}
