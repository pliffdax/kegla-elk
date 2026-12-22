// Copyright (c) 2017, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// NodeLabelAndSizeCalculator.java. Changes: functions taking the layered graph and the LGraph
// adapters (the one adapter implementation the ported code uses); a Java exception is an
// `Err`. `computeInsideNodeLabelPadding` has no caller in the ported code and is left out.

use crate::alg::common::nodespacing::internal::algorithm::{
    cell_system_configurator, horizontal_port_placement_size_calculator,
    inside_port_label_cell_creator, label_placer, node_label_and_size_utilities,
    node_label_cell_creator, node_size_calculator, port_context_creator,
    port_label_placement_calculator, port_placement_calculator,
    vertical_port_placement_size_calculator,
};
use crate::alg::common::nodespacing::internal::node_context::NodeContext;
use crate::alg::layered::graph::l_graph_adapters::{LGraphAdapter, LNodeAdapter};
use crate::alg::layered::graph::LGraphArena;
use crate::core::math::kvector::KVector;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::direction::Direction;
use crate::error::ElkError;

/// `process(graph)`: sizes every node the adapter gives and places its ports and labels.
pub fn process(g: &mut LGraphArena, graph: &mut LGraphAdapter) -> Result<(), ElkError> {
    // Process all of the graph's direct children
    for node in graph.get_nodes(g) {
        process_node(g, Some(graph), node, true, false)?;
    }
    Ok(())
}

/// `process(graph, node, applyStuff, ignoreInsidePortLabels)`: the node's size; with
/// `apply_stuff`, the size, port positions and label positions are applied to the node.
pub fn process_node(
    g: &mut LGraphArena,
    graph: Option<&LGraphAdapter>,
    node: LNodeAdapter,
    apply_stuff: bool,
    ignore_inside_port_labels: bool,
) -> Result<KVector, ElkError> {
    // Note that, upon Miro's request, each phase of the algorithm was given a code name in the
    // first version of this code. We happily carry on fulfilling this request in this, the
    // second version.

    // PREPARATORY PREPARATIONS
    let mut node_context = NodeContext::new(g, node)?;
    port_context_creator::create_port_contexts(g, &mut node_context, ignore_inside_port_labels)?;

    // PHASE 1: WONDEROUS WATERFOWL
    let mut horizontal_layout_mode = true;
    // If the graph is null, no layout direction is specified, or the layout direction is set to
    // undefined, use horizontal layout mode (which yields vertically stacked labels).
    if let Some(graph) = graph {
        if graph.props(g).has(CoreOptions::DIRECTION) {
            let layout_direction = graph.props(g).get(CoreOptions::DIRECTION);
            horizontal_layout_mode =
                layout_direction == Direction::Undefined || layout_direction.is_horizontal();
        }
    }
    node_label_cell_creator::create_node_label_cells(
        g,
        &mut node_context,
        false,
        horizontal_layout_mode,
    );
    inside_port_label_cell_creator::create_inside_port_label_cells(&mut node_context);

    // PHASE 2: DEFECTIVE DUCK
    node_label_and_size_utilities::setup_minimum_client_area_size(g, &mut node_context);
    node_label_and_size_utilities::setup_node_padding_for_ports_with_offset(g, &mut node_context);

    // PHASE 3: SALVAGEABLE SWAN
    horizontal_port_placement_size_calculator::calculate_horizontal_port_placement_size(
        g,
        &mut node_context,
    );
    vertical_port_placement_size_calculator::calculate_vertical_port_placement_size(
        g,
        &mut node_context,
    );

    // PHASE 4: DAMNABLE DUCKLING
    cell_system_configurator::configure_cell_system_size_contributions(&mut node_context);

    // PHASE 5: DUCK AND COVER
    node_size_calculator::set_node_width(g, &mut node_context);

    port_placement_calculator::place_horizontal_ports(g, &mut node_context);
    port_label_placement_calculator::place_horizontal_port_labels(g, &mut node_context);

    // PHASE 6: GIGANTIC GOOSE
    cell_system_configurator::update_vertical_inside_port_label_cell_padding(&mut node_context);
    node_size_calculator::set_node_height(g, &mut node_context);

    if !apply_stuff {
        return Ok(node_context.node_size);
    }

    node_label_and_size_utilities::offset_southern_ports_by_node_size(&mut node_context);

    port_placement_calculator::place_vertical_ports(g, &mut node_context);
    port_label_placement_calculator::place_vertical_port_labels(g, &mut node_context);

    // PHASE 7: THANKSGIVING
    label_placer::place_labels(g, &mut node_context);
    node_label_and_size_utilities::set_node_padding(g, &node_context);
    node_label_and_size_utilities::apply_stuff(g, &node_context);

    // Return the size
    Ok(node_context.node_size)
}
