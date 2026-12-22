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
// loops/SelfLoopPort.java. Changes: an element of its SelfLoopHolder (see self_loop_holder.rs);
// the self loop edges are indices into the holder's edges.

use crate::alg::layered::graph::{LGraphArena, PortId};

/// `SelfLoopPort`: a port of a node with self loops, and the self loops at it.
#[derive(Debug)]
pub struct SelfLoopPort {
    l_port: PortId,
    had_only_self_loops: bool,
    /// The holder's self loop edges that end here.
    pub(crate) incoming_sl_edges: Vec<usize>,
    /// The holder's self loop edges that start here.
    pub(crate) outgoing_sl_edges: Vec<usize>,
    is_hidden: bool,
}

impl SelfLoopPort {
    /// `new SelfLoopPort(lPort)`: remembers whether the port has only self loops.
    pub(crate) fn new(g: &LGraphArena, l_port: PortId) -> Self {
        // Check if the port is only incident to self loops
        let had_only_self_loops = g
            .port_connected_edges(l_port)
            .into_iter()
            .all(|edge| g.edge_is_self_loop(edge));
        SelfLoopPort {
            l_port,
            had_only_self_loops,
            incoming_sl_edges: Vec::new(),
            outgoing_sl_edges: Vec::new(),
            is_hidden: false,
        }
    }

    /// `getLPort()`.
    pub fn l_port(&self) -> PortId {
        self.l_port
    }

    /// `hadOnlySelfLoops()`.
    pub fn had_only_self_loops(&self) -> bool {
        self.had_only_self_loops
    }

    /// `isHidden()`.
    pub fn is_hidden(&self) -> bool {
        self.is_hidden
    }

    /// `setHidden(hidden)`.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.is_hidden = hidden;
    }

    /// `getIncomingSLEdges()`.
    pub fn incoming_sl_edges(&self) -> &[usize] {
        &self.incoming_sl_edges
    }

    /// `getOutgoingSLEdges()`.
    pub fn outgoing_sl_edges(&self) -> &[usize] {
        &self.outgoing_sl_edges
    }

    /// `getSLNetFlow()`.
    pub fn sl_net_flow(&self) -> i32 {
        self.incoming_sl_edges.len() as i32 - self.outgoing_sl_edges.len() as i32
    }
}
