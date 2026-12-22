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
// cellsystem/LabelCell.java. Changes: the cell's own fields as a kind of the arena's cell (see
// cell.rs), its methods on the arena; the labels are LGraph label adapters, so adding a label
// and applying the layout take the layered graph; the constructors without a node label location
// are `new_label_cell` (`new LabelCell(gap)`, horizontal layout mode) and
// `new_label_cell_with_mode` (`new LabelCell(gap, horizontalLayoutMode)`, EndLabelPreprocessor's).

use super::cell::{CellId, CellKind, CellSystem};
use super::horizontal_label_alignment::HorizontalLabelAlignment;
use super::vertical_label_alignment::VerticalLabelAlignment;
use crate::alg::common::nodespacing::internal::node_label_location::NodeLabelLocation;
use crate::alg::layered::graph::l_graph_adapters::LLabelAdapter;
use crate::alg::layered::graph::LGraphArena;
use crate::core::math::kvector::KVector;
use crate::java::lang::math;

/// `LabelCell`: a cell holding labels, stacked vertically (horizontal layout mode) or placed
/// side by side.
#[derive(Debug)]
pub struct LabelCell {
    horizontal_layout_mode: bool,
    horizontal_alignment: HorizontalLabelAlignment,
    vertical_alignment: VerticalLabelAlignment,
    gap: f64,
    labels: Vec<LLabelAdapter>,
    minimum_content_area_size: KVector,
}

impl CellSystem {
    /// `new LabelCell(gap)`: horizontal layout mode, centred.
    pub fn new_label_cell(&mut self, gap: f64) -> CellId {
        self.add(CellKind::Label(LabelCell {
            horizontal_layout_mode: true,
            horizontal_alignment: HorizontalLabelAlignment::Center,
            vertical_alignment: VerticalLabelAlignment::Center,
            gap,
            labels: Vec::with_capacity(2),
            minimum_content_area_size: KVector::default(),
        }))
    }

    /// `new LabelCell(gap, horizontalLayoutMode)`: centred.
    pub fn new_label_cell_with_mode(&mut self, gap: f64, horizontal_layout_mode: bool) -> CellId {
        self.add(CellKind::Label(LabelCell {
            horizontal_layout_mode,
            horizontal_alignment: HorizontalLabelAlignment::Center,
            vertical_alignment: VerticalLabelAlignment::Center,
            gap,
            labels: Vec::with_capacity(2),
            minimum_content_area_size: KVector::default(),
        }))
    }

    /// `new LabelCell(gap, nodeLabelLocation, horizontalLayoutMode)`: aligned as the location
    /// says.
    pub fn new_label_cell_at(
        &mut self,
        gap: f64,
        node_label_location: NodeLabelLocation,
        horizontal_layout_mode: bool,
    ) -> CellId {
        self.add(CellKind::Label(LabelCell {
            horizontal_layout_mode,
            horizontal_alignment: node_label_location
                .horizontal_alignment()
                .expect("a defined node label location (Java: null alignment)"),
            vertical_alignment: node_label_location
                .vertical_alignment()
                .expect("a defined node label location (Java: null alignment)"),
            gap,
            labels: Vec::with_capacity(2),
            minimum_content_area_size: KVector::default(),
        }))
    }

    fn label_cell(&self, id: CellId) -> &LabelCell {
        match &self.cell(id).kind {
            CellKind::Label(c) => c,
            _ => unreachable!("not a label cell"),
        }
    }

    fn label_cell_mut(&mut self, id: CellId) -> &mut LabelCell {
        match &mut self.cell_mut(id).kind {
            CellKind::Label(c) => c,
            _ => unreachable!("not a label cell"),
        }
    }

    /// `setHorizontalAlignment(alignment)`.
    pub fn label_cell_set_horizontal_alignment(
        &mut self,
        id: CellId,
        alignment: HorizontalLabelAlignment,
    ) {
        self.label_cell_mut(id).horizontal_alignment = alignment;
    }

    /// `setVerticalAlignment(alignment)`.
    pub fn label_cell_set_vertical_alignment(
        &mut self,
        id: CellId,
        alignment: VerticalLabelAlignment,
    ) {
        self.label_cell_mut(id).vertical_alignment = alignment;
    }

    /// `getLabels()`.
    pub fn label_cell_labels(&self, id: CellId) -> &[LLabelAdapter] {
        &self.label_cell(id).labels
    }

    /// `getLabels()`, the list itself, to change it without recomputing the cell's size (as
    /// `EndLabelSorter` does).
    pub fn label_cell_labels_mut(&mut self, id: CellId) -> &mut Vec<LLabelAdapter> {
        &mut self.label_cell_mut(id).labels
    }

    /// `LabelCell.getMinimumWidth()`.
    pub(super) fn label_minimum_width(&self, id: CellId) -> f64 {
        let padding = self.padding(id);
        self.label_cell(id).minimum_content_area_size.x + padding.left + padding.right
    }

    /// `LabelCell.getMinimumHeight()`.
    pub(super) fn label_minimum_height(&self, id: CellId) -> f64 {
        let padding = self.padding(id);
        self.label_cell(id).minimum_content_area_size.y + padding.top + padding.bottom
    }

    /// `addLabel(label)`: adds the label and grows the minimum content area for it.
    pub fn label_cell_add_label(&mut self, g: &LGraphArena, id: CellId, label: LLabelAdapter) {
        let cell = self.label_cell_mut(id);
        cell.labels.push(label);

        let label_size = label.get_size(g);
        if cell.horizontal_layout_mode {
            cell.minimum_content_area_size.x =
                math::max(cell.minimum_content_area_size.x, label_size.x);
            cell.minimum_content_area_size.y += label_size.y;

            // If we already had labels, we need to add space for the gap
            if cell.labels.len() > 1 {
                cell.minimum_content_area_size.y += cell.gap;
            }
        } else {
            cell.minimum_content_area_size.x += label_size.x;
            cell.minimum_content_area_size.y =
                math::max(cell.minimum_content_area_size.y, label_size.y);

            // If we already had labels, we need to add space for the gap
            if cell.labels.len() > 1 {
                cell.minimum_content_area_size.x += cell.gap;
            }
        }
    }

    /// `hasLabels()`.
    pub fn label_cell_has_labels(&self, id: CellId) -> bool {
        !self.label_cell(id).labels.is_empty()
    }

    /// `applyLabelLayout()`: places the labels in the cell's rectangle.
    pub fn label_cell_apply_label_layout(&self, g: &mut LGraphArena, id: CellId) {
        if self.label_cell(id).horizontal_layout_mode {
            self.apply_horizontal_mode_label_layout(g, id);
        } else {
            self.apply_vertical_mode_label_layout(g, id);
        }
    }

    /// `applyHorizontalModeLabelLayout()`.
    fn apply_horizontal_mode_label_layout(&self, g: &mut LGraphArena, id: CellId) {
        let cell = self.label_cell(id);
        let cell_rect = *self.cell_rectangle(id);
        let cell_padding = *self.padding(id);

        // Initial y coordinate
        let mut y_pos = cell_rect.y;
        if cell.vertical_alignment == VerticalLabelAlignment::Center {
            y_pos += (cell_rect.height - cell.minimum_content_area_size.y) / 2.0;
        } else if cell.vertical_alignment == VerticalLabelAlignment::Bottom {
            y_pos += cell_rect.height - cell.minimum_content_area_size.y;
        }

        // Place the labels
        for &label in &cell.labels {
            let label_size = label.get_size(g);
            let mut label_pos = KVector::default();

            // Y coordinate
            label_pos.y = y_pos;
            y_pos += label_size.y + cell.gap;

            // X coordinate
            match cell.horizontal_alignment {
                HorizontalLabelAlignment::Left => {
                    label_pos.x = cell_rect.x + cell_padding.left;
                }
                HorizontalLabelAlignment::Center => {
                    label_pos.x =
                        cell_rect.x + cell_padding.left + (cell_rect.width - label_size.x) / 2.0;
                }
                HorizontalLabelAlignment::Right => {
                    label_pos.x = cell_rect.x + cell_rect.width - cell_padding.right - label_size.x;
                }
            }

            label.set_position(g, label_pos);
        }
    }

    /// `applyVerticalModeLabelLayout()`.
    fn apply_vertical_mode_label_layout(&self, g: &mut LGraphArena, id: CellId) {
        let cell = self.label_cell(id);
        let cell_rect = *self.cell_rectangle(id);
        let cell_padding = *self.padding(id);

        // Initial x coordinate
        let mut x_pos = cell_rect.x;
        if cell.horizontal_alignment == HorizontalLabelAlignment::Center {
            x_pos += (cell_rect.width - cell.minimum_content_area_size.x) / 2.0;
        } else if cell.horizontal_alignment == HorizontalLabelAlignment::Right {
            x_pos += cell_rect.width - cell.minimum_content_area_size.x;
        }

        // Place the labels
        for &label in &cell.labels {
            let label_size = label.get_size(g);
            let mut label_pos = KVector::default();

            // X coordinate
            label_pos.x = x_pos;
            x_pos += label_size.x + cell.gap;

            // Y coordinate
            match cell.vertical_alignment {
                VerticalLabelAlignment::Top => {
                    label_pos.y = cell_rect.y + cell_padding.top;
                }
                VerticalLabelAlignment::Center => {
                    label_pos.y =
                        cell_rect.y + cell_padding.top + (cell_rect.height - label_size.y) / 2.0;
                }
                VerticalLabelAlignment::Bottom => {
                    label_pos.y =
                        cell_rect.y + cell_rect.height - cell_padding.bottom - label_size.y;
                }
            }

            label.set_position(g, label_pos);
        }
    }
}
