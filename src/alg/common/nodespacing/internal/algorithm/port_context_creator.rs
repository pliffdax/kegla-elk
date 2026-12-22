// Copyright (c) 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// internal/algorithm/PortContextCreator.java. Changes: functions taking the layered graph and
// the node context.

use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::common::nodespacing::internal::port_context::PortContext;
use crate::alg::layered::graph::l_graph_adapters::LPortAdapter;
use crate::alg::layered::graph::LGraphArena;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;

/// `createPortContexts(nodeContext, ignoreInsidePortLabels)`: a context for each port, which
/// gets its volatile id from the order of the node's ports.
pub fn create_port_contexts(
    g: &mut LGraphArena,
    node_context: &mut NodeContext,
    ignore_inside_port_labels: bool,
) -> Result<(), ElkError> {
    // Whether we need to create port label cells
    let im_port_labels = !ignore_inside_port_labels
        || !node_context
            .port_labels_placement
            .contains(PortLabelPlacement::Inside);

    // Iterate over all ports and create a port context for them
    let mut volatile_id = 0;
    for port in node_context.node.get_ports(g) {
        if port.get_side(g) == PortSide::Undefined {
            return Err(ElkError::illegal_argument(
                "Label and node size calculator can only be used with ports that have port sides assigned.",
            ));
        }

        port.set_volatile_id(g, volatile_id);
        volatile_id += 1;
        create_port_context(g, node_context, port, im_port_labels);
    }
    Ok(())
}

/// `createPortContext(nodeContext, port, imPortLabels)`.
fn create_port_context(
    g: &mut LGraphArena,
    node_context: &mut NodeContext,
    port: LPortAdapter,
    im_port_labels: bool,
) {
    let mut port_context = PortContext::new(
        g,
        &node_context.port_labels_placement,
        node_context.treat_as_compound_node,
        port,
    );

    // If we have port labels, create a label cell for them
    if im_port_labels && !PortLabelPlacement::is_fixed(&node_context.port_labels_placement) {
        let cell = node_context
            .cells
            .new_label_cell(node_context.label_label_spacing);
        port_context.port_label_cell = Some(cell);
        for label in port.get_labels(g) {
            node_context.cells.label_cell_add_label(g, cell, label);
        }
    }

    // Java puts the context into the map before the label cell is set; the cell is a field of
    // the context, so the order makes no difference.
    let side = port.get_side(g);
    node_context.port_contexts.put(g, side, port_context);
}
