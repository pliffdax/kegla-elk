// Copyright (c) 2011, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// PortSideProcessor.java. Changes: functions on the arena; the progress monitor is left out.

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;

/// `PortSideProcessor`: makes sure ports have at least a fixed side; input ports go to the west
/// and output ports to the east.
#[derive(Debug, Default)]
pub struct PortSideProcessor;

impl ILayoutProcessor for PortSideProcessor {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // IF USED BEFORE PHASE 1
        // Iterate through the unlayered nodes of the graph
        for node in g[layered_graph].layerless_nodes.clone() {
            process_node(g, node);
        }

        // IF USED BEFORE PHASE 3
        // Iterate through the nodes of all layers
        for layer in g[layered_graph].layers.clone() {
            for node in g[layer].nodes.clone() {
                process_node(g, node);
            }
        }
        Ok(())
    }
}

/// `process(node)`: the ports of one node.
fn process_node(g: &mut LGraphArena, node: NodeId) {
    if g[node]
        .props
        .get(LayeredOptions::PORT_CONSTRAINTS)
        .is_side_fixed()
    {
        // Check whether there are ports with undefined side
        for port in g[node].ports.clone() {
            if g[port].side == PortSide::Undefined {
                set_port_side(g, port);
            }
        }
    } else {
        // Distribute all ports and change constraints to fixed side
        for port in g[node].ports.clone() {
            set_port_side(g, port);
        }
        g[node]
            .props
            .set(LayeredOptions::PORT_CONSTRAINTS, PortConstraints::FixedSide);
    }
}

/// `setPortSide(port)`: input ports on the west side, output ports on the east side (the side
/// of the external port, for a port with a port dummy).
pub fn set_port_side(g: &mut LGraphArena, port: PortId) {
    let port_dummy = g[port].props.get_opt(InternalProperties::PORT_DUMMY);
    if let Some(port_dummy) = port_dummy {
        let side = g[port_dummy].props.get(InternalProperties::EXT_PORT_SIDE);
        g.port_set_side(port, side);
    } else if g.port_net_flow(port) < 0 {
        g.port_set_side(port, PortSide::East);
    } else {
        g.port_set_side(port, PortSide::West);
    }
}
