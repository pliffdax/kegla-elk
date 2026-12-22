// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// NodeMarginCalculator.java. Changes: methods taking the layered graph; the adapter is an
// LGraph adapter (the one adapter implementation the ported code uses). `getProperty` of the
// node's `PORT_LABELS_PLACEMENT` stores the default, as Java does for a `Cloneable` default.

use crate::alg::layered::graph::l_graph_adapters::{
    LEdgeAdapter, LGraphAdapter, LLabelAdapter, LNodeAdapter, LPortAdapter,
};
use crate::alg::layered::graph::LGraphArena;
use crate::core::math::elk_rectangle::ElkRectangle;
use crate::core::math::kvector::KVector;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::java::lang::math;

/// `NodeMarginCalculator`: sets each node's margins to the space its labels, ports, port labels
/// and (if included) edge end labels take around it.
#[derive(Debug)]
pub struct NodeMarginCalculator {
    include_labels: bool,
    include_ports: bool,
    include_port_labels: bool,
    include_edge_head_tail_labels: bool,
    adapter: LGraphAdapter,
}

impl NodeMarginCalculator {
    /// `new NodeMarginCalculator(adapter)`: everything included.
    pub(crate) fn new(adapter: LGraphAdapter) -> Self {
        NodeMarginCalculator {
            include_labels: true,
            include_ports: true,
            include_port_labels: true,
            include_edge_head_tail_labels: true,
            adapter,
        }
    }

    /// `excludeLabels()`.
    pub fn exclude_labels(mut self) -> Self {
        self.include_labels = false;
        self
    }

    /// `excludePorts()`.
    pub fn exclude_ports(mut self) -> Self {
        self.include_ports = false;
        self
    }

    /// `excludePortLabels()`.
    pub fn exclude_port_labels(mut self) -> Self {
        self.include_port_labels = false;
        self
    }

    /// `excludeEdgeHeadTailLabels()`.
    pub fn exclude_edge_head_tail_labels(mut self) -> Self {
        self.include_edge_head_tail_labels = false;
        self
    }

    /// `process()`: every node of the adapter.
    pub fn process(&mut self, g: &mut LGraphArena) {
        let spacing = self.adapter.props(g).get(CoreOptions::SPACING_LABEL_NODE);

        // Iterate through all nodes
        for node in self.adapter.get_nodes(g) {
            self.process_node_with_spacing(g, node, spacing);
        }
    }

    /// `processNode(node)`.
    pub fn process_node(&mut self, g: &mut LGraphArena, node: LNodeAdapter) {
        let spacing = self.adapter.props(g).get(CoreOptions::SPACING_LABEL_NODE);
        self.process_node_with_spacing(g, node, spacing);
    }

    /// `processNode(node, labelSpacing)`.
    fn process_node_with_spacing(
        &self,
        g: &mut LGraphArena,
        node: LNodeAdapter,
        label_spacing: f64,
    ) {
        // This will be our bounding box. We'll start with one that's the same size as our node,
        // and at the same position.
        let node_position = node.get_position(g);
        let node_size = node.get_size(g);
        let mut bounding_box =
            ElkRectangle::new(node_position.x, node_position.y, node_size.x, node_size.y);

        // We'll reuse this rectangle as our box for elements to add to the bounding box
        let mut element_box = ElkRectangle::default();

        // Put the node's labels into the bounding box
        if self.include_labels {
            for label in node.get_labels(g) {
                element_box.x = label.get_position(g).x + node.get_position(g).x;
                element_box.y = label.get_position(g).y + node.get_position(g).y;
                element_box.width = label.get_size(g).x;
                element_box.height = label.get_size(g).y;

                bounding_box.union(&element_box);
            }
        }

        // Do the same for ports and their labels
        for port in node.get_ports(g) {
            // Calculate the port's upper left corner's x and y coordinate
            let port_x = port.get_position(g).x + node.get_position(g).x;
            let port_y = port.get_position(g).y + node.get_position(g).y;

            // The port itself
            if self.include_ports {
                element_box.x = port_x;
                element_box.y = port_y;
                element_box.width = port.get_size(g).x;
                element_box.height = port.get_size(g).y;

                bounding_box.union(&element_box);
            }

            // The port's labels
            if self.include_port_labels {
                for label in port.get_labels(g) {
                    element_box.x = label.get_position(g).x + port_x;
                    element_box.y = label.get_position(g).y + port_y;
                    element_box.width = label.get_size(g).x;
                    element_box.height = label.get_size(g).y;

                    bounding_box.union(&element_box);
                }
            }

            // End labels of edges connected to the port
            if self.include_edge_head_tail_labels {
                let mut required_port_label_space = KVector::new(-label_spacing, -label_spacing);

                // TODO: maybe leave space for manually placed ports
                if node
                    .props_mut(g)
                    .get_mut(CoreOptions::PORT_LABELS_PLACEMENT)
                    .contains(PortLabelPlacement::Outside)
                {
                    for label in port.get_labels(g) {
                        required_port_label_space.x += label.get_size(g).x + label_spacing;
                        required_port_label_space.y += label.get_size(g).y + label_spacing;
                    }
                }

                required_port_label_space.x = math::max(required_port_label_space.x, 0.0);
                required_port_label_space.y = math::max(required_port_label_space.y, 0.0);

                let outgoing = port.get_outgoing_edges(g);
                let incoming = port.get_incoming_edges(g);
                self.process_edge_head_tail_labels(
                    g,
                    &mut bounding_box,
                    &outgoing,
                    &incoming,
                    &node,
                    Some(&port),
                    required_port_label_space,
                    label_spacing,
                );
            }
        }

        // Process end labels of edges directly connected to the node
        if self.include_edge_head_tail_labels {
            let outgoing = node.get_outgoing_edges();
            let incoming = node.get_incoming_edges();
            self.process_edge_head_tail_labels(
                g,
                &mut bounding_box,
                &outgoing,
                &incoming,
                &node,
                None,
                KVector::default(),
                label_spacing,
            );
        }

        // Reset the margin (guard against very small double precision errors which can cause the
        // results to be small negative values, which doesn't make sense -- see #616)
        let node_position = node.get_position(g);
        let node_size = node.get_size(g);
        let mut margin = node.get_margin(g);
        margin.top = math::max(0.0, node_position.y - bounding_box.y);
        margin.bottom = math::max(
            0.0,
            bounding_box.y + bounding_box.height - (node_position.y + node_size.y),
        );
        margin.left = math::max(0.0, node_position.x - bounding_box.x);
        margin.right = math::max(
            0.0,
            bounding_box.x + bounding_box.width - (node_position.x + node_size.x),
        );
        node.set_margin(g, &margin);
    }

    /// `processEdgeHeadTailLabels(boundingBox, outgoingEdges, incomingEdges, node, port,
    /// portLabelSpace, labelSpacing)`: the tail labels of outgoing and the head labels of
    /// incoming edges.
    #[allow(clippy::too_many_arguments)]
    fn process_edge_head_tail_labels(
        &self,
        g: &LGraphArena,
        bounding_box: &mut ElkRectangle,
        outgoing_edges: &[LEdgeAdapter],
        incoming_edges: &[LEdgeAdapter],
        node: &LNodeAdapter,
        port: Option<&LPortAdapter>,
        port_label_space: KVector,
        label_spacing: f64,
    ) {
        let mut label_box = ElkRectangle::default();

        // For each edge, the tail labels of outgoing edges ...
        for edge in outgoing_edges {
            for label in edge.get_labels(g) {
                if label.props(g).get(CoreOptions::EDGE_LABELS_PLACEMENT)
                    == EdgeLabelPlacement::Tail
                {
                    compute_label_box(
                        g,
                        &mut label_box,
                        label,
                        false,
                        node,
                        port,
                        port_label_space,
                        label_spacing,
                    );
                    bounding_box.union(&label_box);
                }
            }
        }

        // ... and the head label of incoming edges shall be considered
        for edge in incoming_edges {
            for label in edge.get_labels(g) {
                if label.props(g).get(CoreOptions::EDGE_LABELS_PLACEMENT)
                    == EdgeLabelPlacement::Head
                {
                    compute_label_box(
                        g,
                        &mut label_box,
                        label,
                        true,
                        node,
                        port,
                        port_label_space,
                        label_spacing,
                    );
                    bounding_box.union(&label_box);
                }
            }
        }
    }
}

/// `computeLabelBox(labelBox, label, incomingEdge, node, port, portLabelSpace, labelSpacing)`:
/// where an end label goes, beside its port (or the node).
#[allow(clippy::too_many_arguments)]
fn compute_label_box(
    g: &LGraphArena,
    label_box: &mut ElkRectangle,
    label: LLabelAdapter,
    incoming_edge: bool,
    node: &LNodeAdapter,
    port: Option<&LPortAdapter>,
    port_label_space: KVector,
    label_spacing: f64,
) {
    label_box.x = node.get_position(g).x;
    label_box.y = node.get_position(g).y;
    if let Some(port) = port {
        label_box.x += port.get_position(g).x;
        label_box.y += port.get_position(g).y;
    }

    let label_size = label.get_size(g);
    label_box.width = label_size.x;
    label_box.height = label_size.y;

    match port {
        None => {
            // The edge is connected directly to the node
            if incoming_edge {
                // Assume the edge enters the node at its western side
                label_box.x -= label_spacing + label_size.x;
            } else {
                // Assume the edge leaves the node at its eastern side
                label_box.x += node.get_size(g).x + label_spacing;
            }
        }
        Some(port) => {
            let port_size = port.get_size(g);
            match port.get_side(g) {
                PortSide::Undefined | PortSide::East => {
                    label_box.x += port_size.x + label_spacing + port_label_space.x + label_spacing;
                }
                PortSide::West => {
                    label_box.x -=
                        label_spacing + port_label_space.x + label_spacing + label_size.x;
                }
                PortSide::North => {
                    label_box.x += port_size.x + label_spacing;
                    label_box.y -=
                        label_spacing + port_label_space.y + label_spacing + label_size.y;
                }
                PortSide::South => {
                    label_box.x += port_size.x + label_spacing;
                    label_box.y += port_size.y + label_spacing + port_label_space.y + label_spacing;
                }
            }
        }
    }
}
