// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// LabelAndNodeSizeProcessor.java. Changes: the arena (see l_graph.rs); the port label box is an
// `ElkRectangle` value (`None` for no labels); the stream over a layer's external port dummies
// is a loop. `getProperty` of the graph's `GRAPH_PROPERTIES` and `PORT_LABELS_PLACEMENT` stores
// the default, as Java does for a `Cloneable` default.

use crate::alg::common::nodespacing::node_dimension_calculation;
use crate::alg::layered::graph::l_graph_adapters;
use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, NodeType, PortId};
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::math::elk_rectangle::ElkRectangle;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::math;
use crate::java::util::EnumSet;

/// `LabelAndNodeSizeProcessor`: calculates node sizes, places ports, and places node and port
/// labels, on the normal nodes; external port dummies get their labels placed for the margins.
#[derive(Debug, Default)]
pub struct LabelAndNodeSizeProcessor;

impl ILayoutProcessor for LabelAndNodeSizeProcessor {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let mut adapter = l_graph_adapters::adapt(layered_graph, true, true, |g, node| {
            g[node].node_type == NodeType::Normal
        });
        node_dimension_calculation::calculate_label_and_node_sizes(g, &mut adapter)?;

        // If the graph has external ports, we need to treat labels of external port dummies a bit
        // differently, which is the reason why we haven't handed them to the label and node size
        // processing code
        if g[layered_graph]
            .props
            .get_mut(InternalProperties::GRAPH_PROPERTIES)
            .contains(GraphProperties::ExternalPorts)
        {
            let port_label_placement = *g[layered_graph]
                .props
                .get_mut(LayeredOptions::PORT_LABELS_PLACEMENT);
            let place_next_to_port =
                port_label_placement.contains(PortLabelPlacement::NextToPortIfPossible);
            let treat_as_group = g[layered_graph]
                .props
                .get(LayeredOptions::PORT_LABELS_TREAT_AS_GROUP);

            for layer in g[layered_graph].layers.clone() {
                for dummy in g[layer].nodes.clone() {
                    if g[dummy].node_type == NodeType::ExternalPort {
                        place_external_port_dummy_labels(
                            g,
                            dummy,
                            &port_label_placement,
                            place_next_to_port,
                            treat_as_group,
                        );
                    }
                }
            }
        }

        Ok(())
    }
}

/// `placeExternalPortDummyLabels(dummy, graphPortLabelPlacement, placeNextToPortIfPossible,
/// treatAsGroup)`: places the labels of the external port dummy so that the node margins
/// computed later leave room for them.
fn place_external_port_dummy_labels(
    g: &mut LGraphArena,
    dummy: NodeId,
    graph_port_label_placement: &EnumSet<PortLabelPlacement>,
    place_next_to_port_if_possible: bool,
    treat_as_group: bool,
) {
    let label_port_spacing_horizontal = g[dummy]
        .props
        .get(LayeredOptions::SPACING_LABEL_PORT_HORIZONTAL);
    let label_port_spacing_vertical = g[dummy]
        .props
        .get(LayeredOptions::SPACING_LABEL_PORT_VERTICAL);
    let label_label_spacing = g[dummy].props.get(LayeredOptions::SPACING_LABEL_LABEL);

    let dummy_size = g[dummy].size;

    // External port dummies have exactly one port (see ElkGraphImporter)
    let dummy_port = g[dummy].ports[0];
    let dummy_port_pos = g[dummy_port].pos;

    let Some(mut port_label_box) = compute_port_label_box(g, dummy_port, label_label_spacing)
    else {
        return;
    };

    // Determine the position of the box
    // TODO We could handle FIXED here as well
    if graph_port_label_placement.contains(PortLabelPlacement::Inside) {
        // (port label placement has to support this case first, though)
        match g[dummy].props.get(InternalProperties::EXT_PORT_SIDE) {
            PortSide::North => {
                port_label_box.x = (dummy_size.x - port_label_box.width) / 2.0 - dummy_port_pos.x;
                port_label_box.y = label_port_spacing_vertical;
            }
            PortSide::South => {
                port_label_box.x = (dummy_size.x - port_label_box.width) / 2.0 - dummy_port_pos.x;
                port_label_box.y = -label_port_spacing_vertical - port_label_box.height;
            }
            PortSide::East => {
                if label_next_to_port(g, dummy_port, true, place_next_to_port_if_possible) {
                    let label_height = if treat_as_group {
                        port_label_box.height
                    } else {
                        g[g[dummy_port].labels[0]].size.y
                    };
                    port_label_box.y = (dummy_size.y - label_height) / 2.0 - dummy_port_pos.y;
                } else {
                    port_label_box.y =
                        dummy_size.y + label_port_spacing_vertical - dummy_port_pos.y;
                }
                port_label_box.x = -label_port_spacing_horizontal - port_label_box.width;
            }
            PortSide::West => {
                if label_next_to_port(g, dummy_port, true, place_next_to_port_if_possible) {
                    let label_height = if treat_as_group {
                        port_label_box.height
                    } else {
                        g[g[dummy_port].labels[0]].size.y
                    };
                    port_label_box.y = (dummy_size.y - label_height) / 2.0 - dummy_port_pos.y;
                } else {
                    port_label_box.y =
                        dummy_size.y + label_port_spacing_vertical - dummy_port_pos.y;
                }
                port_label_box.x = label_port_spacing_horizontal;
            }
            PortSide::Undefined => {}
        }
    } else if graph_port_label_placement.contains(PortLabelPlacement::Outside) {
        match g[dummy].props.get(InternalProperties::EXT_PORT_SIDE) {
            PortSide::North | PortSide::South => {
                port_label_box.x = dummy_port_pos.x + label_port_spacing_horizontal;
            }
            PortSide::East | PortSide::West => {
                if label_next_to_port(g, dummy_port, false, place_next_to_port_if_possible) {
                    let label_height = if treat_as_group {
                        port_label_box.height
                    } else {
                        g[g[dummy_port].labels[0]].size.y
                    };
                    port_label_box.y = (dummy_size.y - label_height) / 2.0 - dummy_port_pos.y;
                } else {
                    port_label_box.y = dummy_port_pos.y + label_port_spacing_vertical;
                }
            }
            PortSide::Undefined => {}
        }
    }

    // Place the labels
    let mut current_y = port_label_box.y;
    for label in g[dummy_port].labels.clone() {
        let label_pos = &mut g[label].pos;
        label_pos.x = port_label_box.x;
        label_pos.y = current_y;

        current_y += g[label].size.y + label_label_spacing;
    }
}

/// `computePortLabelBox(dummyPort, labelLabelSpacing)`: the space the labels need, `None` if
/// there are none.
fn compute_port_label_box(
    g: &LGraphArena,
    dummy_port: PortId,
    label_label_spacing: f64,
) -> Option<ElkRectangle> {
    if g[dummy_port].labels.is_empty() {
        return None;
    }

    let mut result = ElkRectangle::default();
    for &label in &g[dummy_port].labels {
        let label_size = g[label].size;
        result.width = math::max(result.width, label_size.x);
        result.height += label_size.y;
    }
    result.height += (g[dummy_port].labels.len() as i32 - 1) as f64 * label_label_spacing;
    Some(result)
}

/// `labelNextToPort(dummyPort, insideLabels, placeNextToPortIfPossible)`: whether the port's
/// labels go next to it rather than below it.
fn label_next_to_port(
    g: &LGraphArena,
    dummy_port: PortId,
    inside_labels: bool,
    place_next_to_port_if_possible: bool,
) -> bool {
    if !place_next_to_port_if_possible {
        false
    } else if inside_labels {
        g[dummy_port].incoming_edges.is_empty() && g[dummy_port].outgoing_edges.is_empty()
    } else {
        !g[dummy_port].connected_to_external_nodes
    }
}
