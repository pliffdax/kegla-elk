// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/counting/
// CrossMinUtil.java. Changes: the view (a sublist, reversed with Guava's Lists.reverse) is
// returned as a copy of the ports in that order; no caller changes the port list while it
// iterates the view.

use crate::alg::layered::graph::{LGraphArena, NodeId, PortId};
use crate::core::options::port_side::PortSide;

/// `inNorthSouthEastWestOrder(node, side)`: the node's ports of the side, clockwise for north and
/// east, counter-clockwise for south and west.
pub fn in_north_south_east_west_order(
    g: &LGraphArena,
    node: NodeId,
    side: PortSide,
) -> Vec<PortId> {
    match side {
        PortSide::East | PortSide::North => g.node_port_side_view_ports(node, side),
        PortSide::South | PortSide::West => {
            let mut ports = g.node_port_side_view_ports(node, side);
            ports.reverse();
            ports
        }
        PortSide::Undefined => Vec::new(),
    }
}
