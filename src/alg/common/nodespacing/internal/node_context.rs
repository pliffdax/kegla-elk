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
// internal/NodeContext.java. Changes: the node is an LGraph node adapter and every method takes
// the layered graph; the cells live in the context's `CellSystem`; the `TreeMultimap` of port
// contexts is `PortContexts` (one list per side, kept in the comparator's order, sides in
// ordinal order); the `EnumMap`s are arrays by ordinal. The parent graph argument, which the
// constructor does not read, is left out. `getProperty` of an `EnumSet` default stores it on the
// node, and the spacings with `ElkPadding` and `ElkMargin` defaults on the graph, as Java's
// `MapPropertyHolder` stores a `Cloneable` default it returns (GWT's `ElkReflect` clones
// `EnumSet` too).

use std::cmp::Ordering;

use super::port_context::PortContext;
use crate::alg::common::nodespacing::cellsystem::cell::{CellId, CellSystem};
use crate::alg::common::nodespacing::cellsystem::container_area::ContainerArea;
use crate::alg::common::nodespacing::cellsystem::strip_container_cell::Strip;
use crate::alg::layered::graph::l_graph_adapters::LNodeAdapter;
use crate::alg::layered::graph::LGraphArena;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::node_label_placement::NodeLabelPlacement;
use crate::core::options::port_alignment::PortAlignment;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_label_placement::PortLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::core::util::individual_spacings;
use crate::error::{class, ElkError};
use crate::java::util::{EnumSet, JavaEnum};

/// The number of `NodeLabelLocation` constants, `UNDEFINED` included.
const NODE_LABEL_LOCATIONS: usize = 22;

/// `TreeMultimap.create(NodeContext::comparePortSides, NodeContext::comparePortContexts)`: the
/// port contexts by side; a side's contexts in the order of `comparePortContexts`, sides in
/// ordinal order.
#[derive(Debug, Default)]
pub struct PortContexts {
    by_side: [Vec<PortContext>; 5],
}

impl PortContexts {
    /// `put(side, portContext)`: inserts the context where the comparator puts it (a context
    /// comparing equal to one already there is not added, as in a `TreeSet`).
    pub fn put(&mut self, g: &LGraphArena, side: PortSide, port_context: PortContext) {
        let list = &mut self.by_side[side.ordinal()];
        let mut index = list.len();
        for (i, existing) in list.iter().enumerate() {
            match NodeContext::compare_port_contexts(g, existing, &port_context) {
                Ordering::Less => {}
                Ordering::Equal => return,
                Ordering::Greater => {
                    index = i;
                    break;
                }
            }
        }
        list.insert(index, port_context);
    }

    /// `get(side)`.
    pub fn get(&self, side: PortSide) -> &[PortContext] {
        &self.by_side[side.ordinal()]
    }

    /// `get(side)`, to change the contexts.
    pub fn get_mut(&mut self, side: PortSide) -> &mut [PortContext] {
        &mut self.by_side[side.ordinal()]
    }

    /// `values()`: every context, side by side in ordinal order.
    pub fn values(&self) -> impl Iterator<Item = &PortContext> {
        self.by_side.iter().flatten()
    }

    /// `values()`, to change the contexts.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut PortContext> {
        self.by_side.iter_mut().flatten()
    }
}

/// `NodeContext`: everything the size calculation knows about one node.
#[derive(Debug)]
pub struct NodeContext {
    /// `node`.
    pub node: LNodeAdapter,
    /// `nodeSize`: the size computed for the node, applied at the end.
    pub node_size: KVector,
    pub treat_as_compound_node: bool,
    pub size_constraints: EnumSet<SizeConstraint>,
    pub size_options: EnumSet<SizeOptions>,
    pub port_constraints: PortConstraints,
    pub port_labels_placement: EnumSet<PortLabelPlacement>,
    pub port_labels_treat_as_group: bool,
    pub node_label_placement: EnumSet<NodeLabelPlacement>,
    pub node_labels_padding: Spacing,
    pub node_label_spacing: f64,
    pub label_label_spacing: f64,
    pub label_cell_spacing: f64,
    pub port_port_spacing: f64,
    pub port_label_spacing_horizontal: f64,
    pub port_label_spacing_vertical: f64,
    pub surrounding_port_margins: Spacing,
    pub topdown_layout: bool,
    /// `portContexts`.
    pub port_contexts: PortContexts,
    /// The cells of this node.
    pub cells: CellSystem,
    /// `nodeContainer`: the vertical strip of the north port labels, the middle row and the south
    /// port labels.
    pub node_container: CellId,
    /// `nodeContainerMiddleRow`: west port labels, inside node labels, east port labels.
    pub node_container_middle_row: CellId,
    /// `insideNodeLabelContainer`.
    pub inside_node_label_container: Option<CellId>,
    /// `insidePortLabelCells`, by side ordinal.
    pub inside_port_label_cells: [Option<CellId>; 5],
    /// `outsideNodeLabelContainers`, by side ordinal.
    pub outside_node_label_containers: [Option<CellId>; 5],
    /// `nodeLabelCells`, by `NodeLabelLocation` ordinal.
    pub node_label_cells: [Option<CellId>; NODE_LABEL_LOCATIONS],
}

impl NodeContext {
    /// `new NodeContext(parentGraph, node)`: reads the node's options and builds the node's
    /// container cells.
    pub fn new(g: &mut LGraphArena, node: LNodeAdapter) -> Result<NodeContext, ElkError> {
        let node_size = node.get_size(g);

        // Compound node
        let topdown_layout = node.props(g).get(CoreOptions::TOPDOWN_LAYOUT);
        let treat_as_compound_node =
            node.is_compound_node(g) || node.props(g).get(CoreOptions::INSIDE_SELF_LOOPS_ACTIVATE);

        // Core size settings
        let size_constraints = *node
            .props_mut(g)
            .get_mut(CoreOptions::NODE_SIZE_CONSTRAINTS);
        let size_options = *node.props_mut(g).get_mut(CoreOptions::NODE_SIZE_OPTIONS);

        // Port settings
        let port_constraints = node.props(g).get(CoreOptions::PORT_CONSTRAINTS);
        let port_labels_placement = *node
            .props_mut(g)
            .get_mut(CoreOptions::PORT_LABELS_PLACEMENT);
        if !PortLabelPlacement::is_valid(&port_labels_placement) {
            return Err(ElkError::java(
                class::UNSUPPORTED_CONFIGURATION_EXCEPTION,
                format!(
                    "Invalid port label placement: {}",
                    port_labels_placement.to_java_string()
                ),
            ));
        }
        let port_labels_treat_as_group = node.props(g).get(CoreOptions::PORT_LABELS_TREAT_AS_GROUP);

        // Node label settings
        let node_label_placement = *node
            .props_mut(g)
            .get_mut(CoreOptions::NODE_LABELS_PLACEMENT);
        if !NodeLabelPlacement::is_valid(&node_label_placement) {
            return Err(ElkError::java(
                class::UNSUPPORTED_CONFIGURATION_EXCEPTION,
                format!(
                    "Invalid node label placement: {}",
                    node_label_placement.to_java_string()
                ),
            ));
        }
        let node_labels_padding = individual_spacings::get_individual_or_inherited_cloneable(
            g,
            &node,
            CoreOptions::NODE_LABELS_PADDING,
        );

        // Spacings
        let node_label_spacing = individual_spacings::get_individual_or_inherited(
            g,
            &node,
            CoreOptions::SPACING_LABEL_NODE,
        );
        let label_label_spacing = individual_spacings::get_individual_or_inherited(
            g,
            &node,
            CoreOptions::SPACING_LABEL_LABEL,
        );
        let port_port_spacing = individual_spacings::get_individual_or_inherited(
            g,
            &node,
            CoreOptions::SPACING_PORT_PORT,
        );
        let port_label_spacing_horizontal = individual_spacings::get_individual_or_inherited(
            g,
            &node,
            CoreOptions::SPACING_LABEL_PORT_HORIZONTAL,
        );
        let port_label_spacing_vertical = individual_spacings::get_individual_or_inherited(
            g,
            &node,
            CoreOptions::SPACING_LABEL_PORT_VERTICAL,
        );
        let surrounding_port_margins = individual_spacings::get_individual_or_inherited_cloneable(
            g,
            &node,
            CoreOptions::SPACING_PORTS_SURROUNDING,
        );

        let label_cell_spacing = 2.0 * label_label_spacing;

        // Create main cell containers
        let symmetry = !size_options.contains(SizeOptions::Asymmetrical);
        let mut cells = CellSystem::default();
        let node_container = cells.new_strip_container_cell(Strip::Vertical, symmetry, 0.0);
        let node_container_middle_row =
            cells.new_strip_container_cell(Strip::Horizontal, symmetry, 0.0);
        cells.strip_set_cell(
            node_container,
            ContainerArea::Center,
            node_container_middle_row,
        );

        Ok(NodeContext {
            node,
            node_size,
            treat_as_compound_node,
            size_constraints,
            size_options,
            port_constraints,
            port_labels_placement,
            port_labels_treat_as_group,
            node_label_placement,
            node_labels_padding,
            node_label_spacing,
            label_label_spacing,
            label_cell_spacing,
            port_port_spacing,
            port_label_spacing_horizontal,
            port_label_spacing_vertical,
            surrounding_port_margins,
            topdown_layout,
            port_contexts: PortContexts::default(),
            cells,
            node_container,
            node_container_middle_row,
            inside_node_label_container: None,
            inside_port_label_cells: [None; 5],
            outside_node_label_containers: [None; 5],
            node_label_cells: [None; NODE_LABEL_LOCATIONS],
        })
    }

    /// `insidePortLabelCells.get(side)`.
    pub fn inside_port_label_cell(&self, side: PortSide) -> CellId {
        self.inside_port_label_cells[side.ordinal()].expect("an inside port label cell")
    }

    /// `outsideNodeLabelContainers.get(side)`.
    pub fn outside_node_label_container(&self, side: PortSide) -> CellId {
        self.outside_node_label_containers[side.ordinal()].expect("an outside node label container")
    }

    /// `insideNodeLabelContainer`.
    pub fn inside_node_label_container(&self) -> CellId {
        self.inside_node_label_container
            .expect("the inside node label container")
    }

    /// `applyNodeSize()`.
    pub fn apply_node_size(&self, g: &mut LGraphArena) {
        self.node.set_size(g, self.node_size);
    }

    /// `getPortAlignment(portSide)`: the node's alignment for the side if it has one, else its
    /// default alignment.
    pub fn get_port_alignment(&self, g: &LGraphArena, port_side: PortSide) -> PortAlignment {
        let props = self.node.props(g);
        let alignment = match port_side {
            PortSide::North => props.get_opt(CoreOptions::PORT_ALIGNMENT_NORTH),
            PortSide::South => props.get_opt(CoreOptions::PORT_ALIGNMENT_SOUTH),
            PortSide::East => props.get_opt(CoreOptions::PORT_ALIGNMENT_EAST),
            PortSide::West => props.get_opt(CoreOptions::PORT_ALIGNMENT_WEST),
            PortSide::Undefined => None,
        };
        alignment.unwrap_or_else(|| props.get(CoreOptions::PORT_ALIGNMENT_DEFAULT))
    }

    /// `comparePortSides(portSide1, portSide2)`: by ordinal.
    pub fn compare_port_sides(port_side1: PortSide, port_side2: PortSide) -> Ordering {
        port_side1.ordinal().cmp(&port_side2.ordinal())
    }

    /// `comparePortContexts(portContext1, portContext2)`: by side, then clockwise by the ports'
    /// volatile ids (ascending on the northern and eastern side, descending on the others).
    pub fn compare_port_contexts(
        g: &LGraphArena,
        port_context1: &PortContext,
        port_context2: &PortContext,
    ) -> Ordering {
        let side1 = port_context1.port.get_side(g);
        let port_side_comparison = Self::compare_port_sides(side1, port_context2.port.get_side(g));
        if port_side_comparison != Ordering::Equal {
            return port_side_comparison;
        }

        let id1 = port_context1.port.get_volatile_id(g);
        let id2 = port_context2.port.get_volatile_id(g);
        match side1 {
            PortSide::North | PortSide::East => id1.cmp(&id2),
            PortSide::South | PortSide::West => id2.cmp(&id1),
            PortSide::Undefined => Ordering::Equal,
        }
    }
}
