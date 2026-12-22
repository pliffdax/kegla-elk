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
// cellsystem/ContainerCell.java. Changes: methods on the arena (see cell.rs); the abstract
// layout methods dispatch on the cell's kind; a missing cell is `None`.

use super::cell::{CellId, CellKind, CellSystem};

impl CellSystem {
    /// Whether the cell is a `ContainerCell` (`instanceof ContainerCell`).
    pub fn is_container_cell(&self, id: CellId) -> bool {
        matches!(self.cell(id).kind, CellKind::Strip(_) | CellKind::Grid(_))
    }

    /// `layoutChildrenHorizontally()`: sets the horizontal position and width of the children
    /// from this cell's rectangle, then lets container children do the same.
    pub fn layout_children_horizontally(&mut self, id: CellId) {
        match self.cell(id).kind {
            CellKind::Strip(_) => self.strip_layout_children_horizontally(id),
            CellKind::Grid(_) => self.grid_layout_children_horizontally(id),
            _ => unreachable!("not a container cell"),
        }
    }

    /// `layoutChildrenVertically()`.
    pub fn layout_children_vertically(&mut self, id: CellId) {
        match self.cell(id).kind {
            CellKind::Strip(_) => self.strip_layout_children_vertically(id),
            CellKind::Grid(_) => self.grid_layout_children_vertically(id),
            _ => unreachable!("not a container cell"),
        }
    }

    /// `minWidthOfCell(cell, respectContributionFlag)`: 0 for no cell, for a cell that does not
    /// contribute (if asked), and for an atomic cell whose content has no width; else its
    /// minimum width.
    pub(super) fn min_width_of_cell(
        &self,
        cell: Option<CellId>,
        respect_contribution_flag: bool,
    ) -> f64 {
        let Some(cell) = cell else {
            return 0.0;
        };
        if respect_contribution_flag && !self.is_contributing_to_minimum_width(cell) {
            return 0.0;
        }
        if let CellKind::Atomic(atomic) = &self.cell(cell).kind {
            if atomic.minimum_content_area_size.x == 0.0 {
                return 0.0;
            }
        }
        self.get_minimum_width(cell)
    }

    /// `minHeightOfCell(cell, respectContributionFlag)`.
    pub(super) fn min_height_of_cell(
        &self,
        cell: Option<CellId>,
        respect_contribution_flag: bool,
    ) -> f64 {
        let Some(cell) = cell else {
            return 0.0;
        };
        if respect_contribution_flag && !self.is_contributing_to_minimum_height(cell) {
            return 0.0;
        }
        if let CellKind::Atomic(atomic) = &self.cell(cell).kind {
            if atomic.minimum_content_area_size.y == 0.0 {
                return 0.0;
            }
        }
        self.get_minimum_height(cell)
    }

    /// `applyHorizontalLayout(cell, x, width)`.
    pub(super) fn apply_horizontal_layout(&mut self, cell: Option<CellId>, x: f64, width: f64) {
        if let Some(cell) = cell {
            let cell_rect = self.cell_rectangle_mut(cell);
            cell_rect.x = x;
            cell_rect.width = width;
        }
    }

    /// `applyVerticalLayout(cell, y, height)`.
    pub(super) fn apply_vertical_layout(&mut self, cell: Option<CellId>, y: f64, height: f64) {
        if let Some(cell) = cell {
            let cell_rect = self.cell_rectangle_mut(cell);
            cell_rect.y = y;
            cell_rect.height = height;
        }
    }
}
