// Copyright (c) 2017, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// internal/PortContext.java. Changes: the parent node context is not kept (the constructor
// takes what it reads from it, and nothing else reads it); the port label cell is a cell of the
// node context's cell system; the port is an LGraph port adapter.

use crate::alg::common::nodespacing::cellsystem::cell::CellId;
use crate::alg::layered::graph::l_graph_adapters::LPortAdapter;
use crate::alg::layered::graph::LGraphArena;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::java::util::EnumSet;

/// `PortContext`: what the size calculation keeps about one port.
#[derive(Debug)]
pub struct PortContext {
    /// `port`.
    pub port: LPortAdapter,
    /// `portPosition`: the position computed for the port, applied at the end.
    pub port_position: KVector,
    /// `labelsNextToPort`: whether the port's labels are placed next to it, not beside it.
    pub labels_next_to_port: bool,
    /// `portMargin`: the space around the port its labels need.
    pub port_margin: Spacing,
    /// `portLabelCell`.
    pub port_label_cell: Option<CellId>,
}

impl PortContext {
    /// `new PortContext(parentNodeContext, port)`, with the parent's port label placement and
    /// whether it is treated as a compound node.
    pub fn new(
        g: &LGraphArena,
        port_labels_placement: &EnumSet<PortLabelPlacement>,
        treat_as_compound_node: bool,
        port: LPortAdapter,
    ) -> Self {
        let port_position = port.get_position(g);

        // Check if this port's labels should be placed next to the port
        let port_labels_next_to_port =
            port_labels_placement.contains(PortLabelPlacement::NextToPortIfPossible);

        let labels_next_to_port = if port_labels_placement.contains(PortLabelPlacement::Inside) {
            // (port labels inside the node)
            if treat_as_compound_node {
                port_labels_next_to_port && !port.has_compound_connections(g)
            } else {
                true
            }
        } else if port_labels_placement.contains(PortLabelPlacement::Outside) {
            if port_labels_next_to_port {
                !(!port.get_incoming_edges(g).is_empty() || !port.get_outgoing_edges(g).is_empty())
            } else {
                false
            }
        } else {
            // Fixed port label placement
            false
        };

        PortContext {
            port,
            port_position,
            labels_next_to_port,
            port_margin: Spacing::default(),
            port_label_cell: None,
        }
    }

    /// `applyPortPosition()`.
    pub fn apply_port_position(&self, g: &mut LGraphArena) {
        self.port.set_position(g, self.port_position);
    }
}
