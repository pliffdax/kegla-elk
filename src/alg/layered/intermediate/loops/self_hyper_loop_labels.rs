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
// loops/SelfHyperLoopLabels.java. Changes: the constructor takes the holder's node instead of
// the hyper loop; the alignment reference port is an index into the holder's ports; label
// management (applyLabelManagement) is not ported, since a label manager is never set from JSON
// (the label placer rejects one as unsupported).

use crate::alg::layered::graph::{l_graph_util, LGraphArena, LabelId, NodeId};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::math::kvector::KVector;
use crate::core::options::direction::Direction;
use crate::core::options::port_side::PortSide;
use crate::java::lang::math;
use crate::java_enum;

java_enum! {
    /// `SelfHyperLoopLabels.Alignment`.
    pub enum Alignment {
        Center = "CENTER",
        Left = "LEFT",
        Right = "RIGHT",
        Top = "TOP",
    }
}

/// `SelfHyperLoopLabels`: the labels of a self hyper loop, placed as one block.
#[derive(Debug)]
pub struct SelfHyperLoopLabels {
    /// An ID that can be used arbitrarily.
    pub id: i32,
    /// The labels represented by this instance.
    l_labels: Vec<LabelId>,
    /// The size required to place all labels.
    size: KVector,
    /// The position of our bounding box's top left corner.
    position: KVector,
    /// The graph's layout direction.
    layout_direction: Direction,
    /// Space to leave between adjacent labels.
    label_label_spacing: f64,
    /// The side the label is placed on.
    side: Option<PortSide>,
    /// The label's alignment.
    alignment: Option<Alignment>,
    /// The port any non-center alignment is relative to (an index into the holder's ports).
    alignment_reference_sl_port: Option<usize>,
}

impl SelfHyperLoopLabels {
    /// `new SelfHyperLoopLabels(slLoop)`, for a hyper loop of `l_node`'s holder.
    pub fn new(g: &LGraphArena, l_node: NodeId) -> Self {
        // Initialize our properties from the graph
        let graph = g.node_graph(l_node).expect("a node in a graph");
        let layout_direction = g[graph].props.get(LayeredOptions::DIRECTION);
        let label_label_spacing = l_graph_util::get_individual_or_inherited(
            g,
            l_node,
            LayeredOptions::SPACING_LABEL_LABEL,
        )
        .expect("a label-label spacing");
        SelfHyperLoopLabels {
            id: 0,
            l_labels: Vec::new(),
            size: KVector::default(),
            position: KVector::default(),
            layout_direction,
            label_label_spacing,
            side: None,
            alignment: None,
            alignment_reference_sl_port: None,
        }
    }

    /// `addLLabels(newLLabels)`.
    pub fn add_l_labels(&mut self, g: &LGraphArena, new_l_labels: &[LabelId]) {
        for &new_l_label in new_l_labels {
            self.l_labels.push(new_l_label);
            self.update_size(g, new_l_label);
        }
    }

    /// `getLLabels()`.
    pub fn l_labels(&self) -> &[LabelId] {
        &self.l_labels
    }

    /// `updateSize(newLLabel)`: grows the size by the label just added.
    fn update_size(&mut self, g: &LGraphArena, new_l_label: LabelId) {
        let new_l_label_size = g[new_l_label].size;

        if self.layout_direction.is_horizontal() {
            // The labels will be stacked vertically
            self.size.x = math::max(self.size.x, new_l_label_size.x);
            self.size.y += new_l_label_size.y;

            // Add a label-label spacing if we already had labels
            if self.l_labels.len() > 1 {
                self.size.y += self.label_label_spacing;
            }
        } else {
            // The labels will be stacked horizontally
            self.size.x += new_l_label_size.x;
            self.size.y = math::max(self.size.y, new_l_label_size.y);

            // Add a label-label spacing if we already had labels
            if self.l_labels.len() > 1 {
                self.size.x += self.label_label_spacing;
            }
        }
    }

    /// `getSize()`.
    pub fn size(&self) -> KVector {
        self.size
    }

    /// `getPosition()`.
    pub fn position(&self) -> KVector {
        self.position
    }

    /// `getPosition()`, to change it.
    pub fn position_mut(&mut self) -> &mut KVector {
        &mut self.position
    }

    /// `getSide()`.
    pub fn side(&self) -> Option<PortSide> {
        self.side
    }

    /// `setSide(side)`.
    pub fn set_side(&mut self, side: PortSide) {
        self.side = Some(side);
    }

    /// `getAlignment()`.
    pub fn alignment(&self) -> Option<Alignment> {
        self.alignment
    }

    /// `setAlignment(alignment)`.
    pub fn set_alignment(&mut self, alignment: Alignment) {
        self.alignment = Some(alignment);
    }

    /// `getAlignmentReferenceSLPort()`: an index into the holder's ports.
    pub fn alignment_reference_sl_port(&self) -> Option<usize> {
        self.alignment_reference_sl_port
    }

    /// `setAlignmentReferenceSLPort(alignmentReferenceSLPort)`.
    pub fn set_alignment_reference_sl_port(&mut self, alignment_reference_sl_port: Option<usize>) {
        self.alignment_reference_sl_port = alignment_reference_sl_port;
    }

    /// `applyPlacement(offset)`: places the labels in the computed box, offset by `offset`.
    pub fn apply_placement(&self, g: &mut LGraphArena, offset: KVector) {
        if self.layout_direction.is_horizontal() {
            self.apply_placement_for_horizontal_layout(g, offset);
        } else {
            self.apply_placement_vertical_for_vertical_layout(g, offset);
        }
    }

    /// `applyPlacementForHorizontalLayout(offset)`.
    fn apply_placement_for_horizontal_layout(&self, g: &mut LGraphArena, offset: KVector) {
        let x = self.position.x;
        let mut y = self.position.y;

        for &l_label in &self.l_labels {
            let label_size = g[l_label].size;
            let label_pos = &mut g[l_label].pos;

            // X coordinate depends on alignment and / or side
            if self.alignment == Some(Alignment::Left) || self.side == Some(PortSide::East) {
                label_pos.x = x;
            } else if self.alignment == Some(Alignment::Right) || self.side == Some(PortSide::West)
            {
                label_pos.x = x + self.size.x - label_size.x;
            } else {
                // Alignment is center
                label_pos.x = x + (self.size.x - label_size.x) / 2.0;
            }

            label_pos.y = y;
            label_pos.add(offset);

            y += label_size.y + self.label_label_spacing;
        }
    }

    /// `applyPlacementVerticalForVerticalLayout(offset)`.
    fn apply_placement_vertical_for_vertical_layout(&self, g: &mut LGraphArena, offset: KVector) {
        let mut x = self.position.x;
        let y = self.position.y;

        for &l_label in &self.l_labels {
            let label_size = g[l_label].size;
            let label_pos = &mut g[l_label].pos;

            label_pos.x = x;

            // We always top-align, except for the northern side
            if self.side == Some(PortSide::North) {
                label_pos.y = y + self.size.y - label_size.y;
            } else {
                label_pos.y = y;
            }

            label_pos.add(offset);

            x += label_size.x + self.label_label_spacing;
        }
    }
}
