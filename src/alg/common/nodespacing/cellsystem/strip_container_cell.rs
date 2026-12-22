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
// cellsystem/StripContainerCell.java. Changes: the cell's own fields as a kind of the arena's
// cell (see cell.rs), its methods on the arena. The stream maximum of getMinimumWidth and
// getMinimumHeight is a `DoubleSummaryStatistics` maximum, as GWT computes `DoubleStream.max()`:
// `Math.max` from negative infinity, 0 when no cell passes the filter.

use super::cell::{CellId, CellKind, CellSystem};
use super::container_area::ContainerArea;
use crate::java::lang::math;
use crate::java::util::JavaEnum;

/// `StripContainerCell.Strip`: the direction the three cells are laid out in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strip {
    /// The cells are stacked vertically (`VERTICAL`).
    Vertical,
    /// The cells are placed next to each other (`HORIZONTAL`).
    Horizontal,
}

/// `StripContainerCell`: up to three cells in a row or a column.
#[derive(Debug)]
pub struct StripContainerCell {
    container_mode: Strip,
    symmetrical: bool,
    gap: f64,
    /// `cells`, by `ContainerArea` ordinal.
    cells: [Option<CellId>; 3],
}

impl CellSystem {
    /// `new StripContainerCell(mode, symmetrical, gap)`.
    pub fn new_strip_container_cell(&mut self, mode: Strip, symmetrical: bool, gap: f64) -> CellId {
        self.add(CellKind::Strip(StripContainerCell {
            container_mode: mode,
            symmetrical,
            gap,
            cells: [None; 3],
        }))
    }

    fn strip(&self, id: CellId) -> &StripContainerCell {
        match &self.cell(id).kind {
            CellKind::Strip(c) => c,
            _ => unreachable!("not a strip container cell"),
        }
    }

    fn strip_mut(&mut self, id: CellId) -> &mut StripContainerCell {
        match &mut self.cell_mut(id).kind {
            CellKind::Strip(c) => c,
            _ => unreachable!("not a strip container cell"),
        }
    }

    /// `StripContainerCell.getGap()`.
    pub fn strip_gap(&self, id: CellId) -> f64 {
        self.strip(id).gap
    }

    /// `StripContainerCell.getCell(area)`.
    pub fn strip_get_cell(&self, id: CellId, area: ContainerArea) -> Option<CellId> {
        self.strip(id).cells[area.ordinal()]
    }

    /// `StripContainerCell.setCell(area, cell)`.
    pub fn strip_set_cell(&mut self, id: CellId, area: ContainerArea, cell: CellId) {
        self.strip_mut(id).cells[area.ordinal()] = Some(cell);
    }

    /// The largest minimum width (or height) of the cells that contribute to it, 0 if none does.
    fn strip_max_contributing(&self, id: CellId, width: bool) -> f64 {
        let mut count = 0;
        let mut max = f64::NEG_INFINITY;
        for cell in self.strip(id).cells.iter().flatten().copied() {
            let contributes = if width {
                self.is_contributing_to_minimum_width(cell)
            } else {
                self.is_contributing_to_minimum_height(cell)
            };
            if contributes {
                let value = if width {
                    self.get_minimum_width(cell)
                } else {
                    self.get_minimum_height(cell)
                };
                count += 1;
                max = math::max(max, value);
            }
        }
        if count == 0 {
            0.0
        } else {
            max
        }
    }

    /// `StripContainerCell.getMinimumWidth()`.
    pub(super) fn strip_minimum_width(&self, id: CellId) -> f64 {
        let strip = self.strip(id);
        let mut width = 0.0;

        if strip.container_mode == Strip::Vertical {
            // The width is the maximum of the minimum widths of all cells
            width = self.strip_max_contributing(id, true);
        } else {
            // The width is the sum of the minimum widths of all cells, plus gaps
            let cell_widths = self.min_cell_widths(id, true);
            let mut active_cells = 0;
            for cell_width in cell_widths {
                if cell_width > 0.0 {
                    width += cell_width;
                    active_cells += 1;
                }
            }
            if active_cells > 1 {
                width += strip.gap * (active_cells - 1) as f64;
            }
        }

        if width > 0.0 {
            width + self.padding(id).left + self.padding(id).right
        } else {
            0.0
        }
    }

    /// `StripContainerCell.getMinimumHeight()`.
    pub(super) fn strip_minimum_height(&self, id: CellId) -> f64 {
        let strip = self.strip(id);
        let mut height = 0.0;

        if strip.container_mode == Strip::Vertical {
            // The height is the sum of the minimum heights of all cells, plus gaps
            let cell_heights = self.min_cell_heights(id, true);
            let mut active_cells = 0;
            for cell_height in cell_heights {
                if cell_height > 0.0 {
                    height += cell_height;
                    active_cells += 1;
                }
            }
            if active_cells > 1 {
                height += strip.gap * (active_cells - 1) as f64;
            }
        } else {
            // The height is the maximum of the minimum heights of all cells
            height = self.strip_max_contributing(id, false);
        }

        if height > 0.0 {
            height + self.padding(id).top + self.padding(id).bottom
        } else {
            0.0
        }
    }

    /// `StripContainerCell.layoutChildrenHorizontally()`.
    pub(super) fn strip_layout_children_horizontally(&mut self, id: CellId) {
        let cell_rectangle = *self.cell_rectangle(id);
        let cell_padding = *self.padding(id);
        let (container_mode, gap, cells) = {
            let s = self.strip(id);
            (s.container_mode, s.gap, s.cells)
        };

        if container_mode == Strip::Vertical {
            // All cells get the same horizontal position and width
            let x_pos = cell_rectangle.x + cell_padding.left;
            let width = cell_rectangle.width - cell_padding.left - cell_padding.right;
            for child_cell in cells {
                self.apply_horizontal_layout(child_cell, x_pos, width);
            }
        } else {
            let mut cell_widths = self.min_cell_widths(id, false);

            // Left and right cells
            self.apply_horizontal_layout(
                cells[0],
                cell_rectangle.x + cell_padding.left,
                cell_widths[0],
            );
            self.apply_horizontal_layout(
                cells[2],
                cell_rectangle.x + cell_rectangle.width - cell_padding.right - cell_widths[2],
                cell_widths[2],
            );

            // The center cell gets whatever space is left
            let mut free_content_area_width =
                cell_rectangle.width - cell_padding.left - cell_padding.right;
            if cell_widths[0] > 0.0 {
                free_content_area_width -= cell_widths[0] + gap;
                cell_widths[0] += gap;
            }
            if cell_widths[2] > 0.0 {
                free_content_area_width -= cell_widths[2] + gap;
            }

            cell_widths[1] = math::max(cell_widths[1], free_content_area_width);
            self.apply_horizontal_layout(
                cells[1],
                cell_rectangle.x + cell_padding.left + cell_widths[0]
                    - (cell_widths[1] - free_content_area_width) / 2.0,
                cell_widths[1],
            );
        }

        // Layout container cells recursively
        for child_cell in cells.into_iter().flatten() {
            if self.is_container_cell(child_cell) {
                self.layout_children_horizontally(child_cell);
            }
        }
    }

    /// `StripContainerCell.layoutChildrenVertically()`.
    pub(super) fn strip_layout_children_vertically(&mut self, id: CellId) {
        let cell_rectangle = *self.cell_rectangle(id);
        let cell_padding = *self.padding(id);
        let (container_mode, gap, cells) = {
            let s = self.strip(id);
            (s.container_mode, s.gap, s.cells)
        };

        if container_mode == Strip::Vertical {
            let mut cell_heights = self.min_cell_heights(id, false);

            // Top and bottom cells
            self.apply_vertical_layout(
                cells[0],
                cell_rectangle.y + cell_padding.top,
                cell_heights[0],
            );
            self.apply_vertical_layout(
                cells[2],
                cell_rectangle.y + cell_rectangle.height - cell_padding.bottom - cell_heights[2],
                cell_heights[2],
            );

            // The center cell gets whatever space is left
            let content_area_height =
                cell_rectangle.height - cell_padding.top - cell_padding.bottom;
            let mut content_area_free_height = content_area_height;
            if cell_heights[0] > 0.0 {
                cell_heights[0] += gap;
                content_area_free_height -= cell_heights[0];
            }
            if cell_heights[2] > 0.0 {
                content_area_free_height -= cell_heights[2] + gap;
            }

            cell_heights[1] = math::max(cell_heights[1], content_area_free_height);
            self.apply_vertical_layout(
                cells[1],
                cell_rectangle.y + cell_padding.top + cell_heights[0]
                    - (cell_heights[1] - content_area_free_height) / 2.0,
                cell_heights[1],
            );
        } else {
            // All cells get the same vertical position and height
            let y_pos = cell_rectangle.y + cell_padding.top;
            let height = cell_rectangle.height - cell_padding.top - cell_padding.bottom;
            for child_cell in cells {
                self.apply_vertical_layout(child_cell, y_pos, height);
            }
        }

        // Layout container cells recursively
        for child_cell in cells.into_iter().flatten() {
            if self.is_container_cell(child_cell) {
                self.layout_children_vertically(child_cell);
            }
        }
    }

    /// `minCellWidths(respectContributionFlag)`: the minimum widths of the three cells, the
    /// outer two made equal if the container is symmetrical.
    fn min_cell_widths(&self, id: CellId, respect_contribution_flag: bool) -> [f64; 3] {
        let strip = self.strip(id);
        let mut cell_widths = [
            self.min_width_of_cell(strip.cells[0], respect_contribution_flag),
            self.min_width_of_cell(strip.cells[1], respect_contribution_flag),
            self.min_width_of_cell(strip.cells[2], respect_contribution_flag),
        ];
        if strip.symmetrical {
            cell_widths[0] = math::max(cell_widths[0], cell_widths[2]);
            cell_widths[2] = cell_widths[0];
        }
        cell_widths
    }

    /// `minCellHeights(respectContributionFlag)`.
    fn min_cell_heights(&self, id: CellId, respect_contribution_flag: bool) -> [f64; 3] {
        let strip = self.strip(id);
        let mut cell_heights = [
            self.min_height_of_cell(strip.cells[0], respect_contribution_flag),
            self.min_height_of_cell(strip.cells[1], respect_contribution_flag),
            self.min_height_of_cell(strip.cells[2], respect_contribution_flag),
        ];
        if strip.symmetrical {
            cell_heights[0] = math::max(cell_heights[0], cell_heights[2]);
            cell_heights[2] = cell_heights[0];
        }
        cell_heights
    }
}
