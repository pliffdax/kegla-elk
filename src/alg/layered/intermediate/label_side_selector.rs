// Copyright (c) 2012, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// LabelSideSelector.java. Changes: functions on the arena; the progress monitor is left out; the
// ArrayDeque of dummy nodes and the queue of end label lists are VecDeques; the overloads of
// applyLabelSide have their own names (apply_label_side_to_dummy, _to_edge, _to_labels).

use std::collections::VecDeque;

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, LabelId, NodeId, NodeType, Origin};
use crate::alg::layered::intermediate::end_label_preprocessor;
use crate::alg::layered::options::edge_label_side_selection::EdgeLabelSideSelection;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::label_side::LabelSide;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;

/// `LabelSideSelector`: decides for each edge label whether it goes above or below its edge.
#[derive(Debug, Default)]
pub struct LabelSideSelector;

impl ILayoutProcessor for LabelSideSelector {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let mode = g[layered_graph]
            .props
            .get(LayeredOptions::EDGE_LABELS_SIDE_SELECTION);

        // Calculate all label sides depending on the given strategy
        match mode {
            EdgeLabelSideSelection::AlwaysUp => same_side(g, layered_graph, LabelSide::Above),
            EdgeLabelSideSelection::AlwaysDown => same_side(g, layered_graph, LabelSide::Below),
            EdgeLabelSideSelection::DirectionUp => {
                based_on_direction(g, layered_graph, LabelSide::Above);
            }
            EdgeLabelSideSelection::DirectionDown => {
                based_on_direction(g, layered_graph, LabelSide::Below);
            }
            EdgeLabelSideSelection::SmartUp => smart(g, layered_graph, LabelSide::Above),
            EdgeLabelSideSelection::SmartDown => smart(g, layered_graph, LabelSide::Below),
        }

        Ok(())
    }
}

/// The nodes of each layer, in order.
fn layers_of(g: &LGraphArena, graph: GraphId) -> Vec<Vec<NodeId>> {
    g[graph]
        .layers
        .iter()
        .map(|&layer| g[layer].nodes.clone())
        .collect()
}

// Simple Placement Strategies

/// `sameSide(graph, labelSide)`.
fn same_side(g: &mut LGraphArena, graph: GraphId, label_side: LabelSide) {
    for layer in layers_of(g, graph) {
        for node in layer {
            if g[node].node_type == NodeType::Label {
                apply_label_side_to_dummy(g, node, label_side);
            }

            for edge in g.node_outgoing_edges(node) {
                apply_label_side_to_edge(g, edge, label_side);
            }
        }
    }
}

/// `basedOnDirection(graph, sideForRightwardEdges)`.
fn based_on_direction(g: &mut LGraphArena, graph: GraphId, side_for_rightward_edges: LabelSide) {
    for layer in layers_of(g, graph) {
        for node in layer {
            if g[node].node_type == NodeType::Label {
                let side = if does_label_dummy_edge_point_right(g, node) {
                    side_for_rightward_edges
                } else {
                    side_for_rightward_edges.opposite()
                };
                apply_label_side_to_dummy(g, node, side);
            }

            for edge in g.node_outgoing_edges(node) {
                let side = if does_edge_point_right(g, edge) {
                    side_for_rightward_edges
                } else {
                    side_for_rightward_edges.opposite()
                };
                apply_label_side_to_edge(g, edge, side);
            }
        }
    }
}

// Smart Placement Strategy

/// `smart(graph, defaultSide)`.
fn smart(g: &mut LGraphArena, graph: GraphId, default_side: LabelSide) {
    // We will collect consecutive runs of certain dummy nodes while we iterate through layers
    let mut dummy_node_queue: VecDeque<NodeId> = VecDeque::new();

    for layer in layers_of(g, graph) {
        // The first call to any method
        let mut top_group = true;
        let mut label_dummies_in_queue = 0;

        for node in layer {
            match g[node].node_type {
                NodeType::Label | NodeType::LongEdge => {
                    if g[node].node_type == NodeType::Label {
                        label_dummies_in_queue += 1;
                        // Intended fall-through to add the label dummy to the queue
                    }
                    dummy_node_queue.push_back(node);
                }

                node_type => {
                    if node_type == NodeType::Normal {
                        smart_for_regular_node(g, node, default_side);

                        // Intended fall-through to handle the most recent dummy node run, if any
                    }

                    // Empty dummy node queue
                    if !dummy_node_queue.is_empty() {
                        smart_for_consecutive_dummy_node_run(
                            g,
                            &mut dummy_node_queue,
                            label_dummies_in_queue,
                            top_group,
                            false,
                            default_side,
                        );
                    }

                    // Reset things
                    top_group = false;
                    label_dummies_in_queue = 0;
                }
            }
        }

        // Do stuff with the nodes in the queue
        if !dummy_node_queue.is_empty() {
            smart_for_consecutive_dummy_node_run(
                g,
                &mut dummy_node_queue,
                label_dummies_in_queue,
                top_group,
                true,
                default_side,
            );
        }
    }
}

/// `smartForConsecutiveDummyNodeRun(dummyNodes, labelDummyCount, topGroup, bottomGroup,
/// defaultSide)`.
fn smart_for_consecutive_dummy_node_run(
    g: &mut LGraphArena,
    dummy_nodes: &mut VecDeque<NodeId>,
    label_dummy_count: i32,
    top_group: bool,
    bottom_group: bool,
    default_side: LabelSide,
) {
    // We distinguish a number of special cases whose rules seem rather complicated.
    let first = *dummy_nodes.front().expect("a dummy node");
    let last = *dummy_nodes.back().expect("a dummy node");
    if top_group
        && (!bottom_group || dummy_nodes.len() > 1)
        && label_dummy_count == 1
        && g[first].node_type == NodeType::Label
    {
        // The current run of dummy nodes is at the top of the layer, has only a single label
        // dummy, and that label dummy is at the top of the run; select the ABOVE side to ensure
        // that its edge doesn't get too long
        apply_label_side_to_dummy(g, first, LabelSide::Above);
    } else if bottom_group
        && (!top_group || dummy_nodes.len() > 1)
        && label_dummy_count == 1
        && g[last].node_type == NodeType::Label
    {
        // Symmetric to the previous case, only at the bottom of the layer
        apply_label_side_to_dummy(g, last, LabelSide::Below);
    } else if dummy_nodes.len() == 2 {
        // There's only a run of two edges, so place the label of the first above its edge, and
        // the label of the second below its edge
        let first = dummy_nodes.pop_front().expect("two dummy nodes");
        apply_label_side_to_dummy(g, first, LabelSide::Above);
        let second = dummy_nodes.pop_front().expect("two dummy nodes");
        apply_label_side_to_dummy(g, second, LabelSide::Below);
    } else {
        // Not one of the special cases above. Iterate over the dummy nodes and assign the default
        // label side, except if we find two consecutive label dummies that connect the same nodes
        // (tight loops that can happen in control flow diagrams)
        let nodes: Vec<NodeId> = dummy_nodes.iter().copied().collect();
        apply_for_dummy_node_run_with_simple_loops(g, &nodes, label_dummy_count, default_side);
    }

    // Ensure the list is cleared
    dummy_nodes.clear();
}

/// `applyForDummyNodeRunWithSimpleLoops(dummyNodes, labelDummyCount, defaultSide)`.
fn apply_for_dummy_node_run_with_simple_loops(
    g: &mut LGraphArena,
    dummy_nodes: &[NodeId],
    _label_dummy_count: i32,
    default_side: LabelSide,
) {
    // We keep track of runs of consecutive label dummy nodes that connect the same two nodes
    let mut label_dummy_run: Vec<NodeId> = Vec::with_capacity(dummy_nodes.len());
    let mut prev_long_edge_source: Option<NodeId> = None;
    let mut prev_long_edge_target: Option<NodeId> = None;

    for &current_dummy in dummy_nodes {
        // Check if we are continuing a previous run
        let curr_long_edge_source = get_long_edge_end_node(g, current_dummy, true);
        let curr_long_edge_target = get_long_edge_end_node(g, current_dummy, false);

        if prev_long_edge_source != curr_long_edge_source
            || prev_long_edge_target != curr_long_edge_target
        {
            // We're starting a new run
            apply_label_sides_to_label_dummy_run(g, &mut label_dummy_run, default_side);

            prev_long_edge_source = curr_long_edge_source;
            prev_long_edge_target = curr_long_edge_target;
        }

        label_dummy_run.push(current_dummy);
    }

    // Assign label sides to whatever dummy nodes are left
    apply_label_sides_to_label_dummy_run(g, &mut label_dummy_run, default_side);
}

/// `getLongEdgeEndNode(labelDummy, source)`.
fn get_long_edge_end_node(g: &LGraphArena, label_dummy: NodeId, source: bool) -> Option<NodeId> {
    let end_port = if source {
        g[label_dummy]
            .props
            .get_opt(InternalProperties::LONG_EDGE_SOURCE)
    } else {
        g[label_dummy]
            .props
            .get_opt(InternalProperties::LONG_EDGE_TARGET)
    };

    end_port.map(|p| g[p].owner.expect("a port of a node"))
}

/// `applyLabelSidesToLabelDummyRun(labelDummyRun, defaultSide)`.
fn apply_label_sides_to_label_dummy_run(
    g: &mut LGraphArena,
    label_dummy_run: &mut Vec<NodeId>,
    default_side: LabelSide,
) {
    if !label_dummy_run.is_empty() {
        // If the list contains exactly two label dummies, we place labels differently
        if label_dummy_run.len() == 2 {
            apply_label_side_to_dummy(g, label_dummy_run[0], LabelSide::Above);
            apply_label_side_to_dummy(g, label_dummy_run[1], LabelSide::Below);
        } else {
            for &dummy_node in label_dummy_run.iter() {
                apply_label_side_to_dummy(g, dummy_node, default_side);
            }
        }

        label_dummy_run.clear();
    }
}

/// `smartForRegularNode(node, defaultSide)`.
fn smart_for_regular_node(g: &mut LGraphArena, node: NodeId, default_side: LabelSide) {
    // Iterate over the node's list of ports on each side. Remember the ones that have edges
    // connected to them and make the label side decision based on how many such ports there are
    let mut end_label_queue: VecDeque<Vec<LabelId>> = VecDeque::with_capacity(g[node].ports.len());
    let mut current_port_side: Option<PortSide> = None;

    // This is where we assume that the list of ports is properly sorted
    for port in g[node].ports.clone() {
        if Some(g[port].side) != current_port_side {
            if !end_label_queue.is_empty() {
                smart_for_regular_node_port_end_labels(
                    g,
                    &mut end_label_queue,
                    current_port_side,
                    default_side,
                );
            }

            end_label_queue.clear();
            current_port_side = Some(g[port].side);
        }

        // Possibly add the port's end labels to our queue, if it has any
        if let Some(port_end_labels) = end_label_preprocessor::gather_labels(g, port) {
            end_label_queue.push_back(port_end_labels);
        }
    }

    // Clear remaining ports
    if !end_label_queue.is_empty() {
        smart_for_regular_node_port_end_labels(
            g,
            &mut end_label_queue,
            current_port_side,
            default_side,
        );
    }
}

/// `smartForRegularNodePortEndLabels(endLabelQueue, portSide, defaultSide)`.
fn smart_for_regular_node_port_end_labels(
    g: &mut LGraphArena,
    end_label_queue: &mut VecDeque<Vec<LabelId>>,
    port_side: Option<PortSide>,
    default_side: LabelSide,
) {
    if end_label_queue.len() == 2 {
        // What we're going to do depends on which port side we are traversing...
        let first = end_label_queue.pop_front().expect("two label lists");
        let second = end_label_queue.pop_front().expect("two label lists");
        if port_side == Some(PortSide::North) || port_side == Some(PortSide::East) {
            apply_label_side_to_labels(g, &first, LabelSide::Above);
            apply_label_side_to_labels(g, &second, LabelSide::Below);
        } else {
            apply_label_side_to_labels(g, &first, LabelSide::Below);
            apply_label_side_to_labels(g, &second, LabelSide::Above);
        }
    } else {
        for label_list in end_label_queue.iter() {
            apply_label_side_to_labels(g, label_list, default_side);
        }
    }
}

// Helper Methods

/// `applyLabelSide(labelDummy, side)`: the side of a label dummy's labels; moves its ports when
/// the labels are not below the edge.
fn apply_label_side_to_dummy(g: &mut LGraphArena, label_dummy: NodeId, side: LabelSide) {
    // This method only does things to label dummy nodes
    if g[label_dummy].node_type == NodeType::Label {
        let effective_side = if g.node_is_inline_edge_label(label_dummy) {
            LabelSide::Inline
        } else {
            side
        };

        g[label_dummy]
            .props
            .set(InternalProperties::LABEL_SIDE, effective_side);

        // If the label is not below the edge, the ports need to be moved
        if effective_side != LabelSide::Below {
            let Some(Origin::LEdge(origin_edge)) =
                g[label_dummy].props.get_opt(InternalProperties::ORIGIN)
            else {
                panic!("java.lang.ClassCastException: a label dummy's origin is not an edge");
            };
            let thickness = g[origin_edge].props.get(LayeredOptions::EDGE_THICKNESS);

            // The new port position depends on the new placement
            let mut port_pos = 0.0;
            if effective_side == LabelSide::Above {
                port_pos = g[label_dummy].size.y - (thickness / 2.0).ceil();
            } else if effective_side == LabelSide::Inline {
                // The label dummy has a superfluous label-edge spacing
                let graph = g.node_graph(label_dummy).expect("a node in a graph");
                let edge_label_spacing = g[graph].props.get(LayeredOptions::SPACING_EDGE_LABEL);
                port_pos = (g[label_dummy].size.y - edge_label_spacing - thickness).ceil() / 2.0;
                g[label_dummy].size.y -= edge_label_spacing;
                g[label_dummy].size.y -= thickness;
            }

            for port in g[label_dummy].ports.clone() {
                g[port].pos.y = port_pos;
            }
        }
    }
}

/// `applyLabelSide(edge, side)`: the side of each of the edge's labels.
fn apply_label_side_to_edge(g: &mut LGraphArena, edge: EdgeId, side: LabelSide) {
    for label in g[edge].labels.clone() {
        g[label].props.set(InternalProperties::LABEL_SIDE, side);
    }
}

/// `applyLabelSide(labels, side)`.
fn apply_label_side_to_labels(g: &mut LGraphArena, labels: &[LabelId], side: LabelSide) {
    for &label in labels {
        g[label].props.set(InternalProperties::LABEL_SIDE, side);
    }
}

/// `doesEdgePointRight(edge)`.
fn does_edge_point_right(g: &LGraphArena, edge: EdgeId) -> bool {
    // cds: This method formerly used a much more complicated implementation that took the
    // original long edge source and target into account. However, this short implementation
    // should be quite enough...
    !g[edge].props.get(InternalProperties::REVERSED)
}

/// `doesEdgePointRight(labelDummy)`.
fn does_label_dummy_edge_point_right(g: &LGraphArena, label_dummy: NodeId) -> bool {
    // Find incoming and outgoing edge
    let incoming = g.node_incoming_edges(label_dummy)[0];
    let outgoing = g.node_outgoing_edges(label_dummy)[0];

    does_edge_point_right(g, incoming) || does_edge_point_right(g, outgoing)
}
