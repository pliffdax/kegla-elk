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
// cellsystem/GridContainerCell.java. Changes: the cell's own fields as a kind of the arena's
// cell (see cell.rs), its methods on the arena; a row of `null` (every row) is `None`.

use super::cell::{CellId, CellKind, CellSystem};
use super::container_area::ContainerArea;
use crate::core::math::elk_rectangle::ElkRectangle;
use crate::core::math::kvector::KVector;
use crate::java::lang::math;
use crate::java::util::JavaEnum;

const ROWS: usize = 3;
const COLUMNS: usize = ROWS;

/// `GridContainerCell`: a three by three grid of cells.
#[derive(Debug)]
pub struct GridContainerCell {
    gap: f64,
    tabular: bool,
    symmetrical: bool,
    /// `cells[row][column]`, by `ContainerArea` ordinal.
    cells: [[Option<CellId>; COLUMNS]; ROWS],
    center_cell_minimum_size: Option<KVector>,
    only_center_cell_contributes_to_minimum_size: bool,
    center_cell_rect: ElkRectangle,
}

impl CellSystem {
    /// `new GridContainerCell(tabular, symmetrical, gap)`.
    pub fn new_grid_container_cell(
        &mut self,
        tabular: bool,
        symmetrical: bool,
        gap: f64,
    ) -> CellId {
        self.add(CellKind::Grid(GridContainerCell {
            gap,
            tabular,
            symmetrical,
            cells: [[None; COLUMNS]; ROWS],
            center_cell_minimum_size: None,
            only_center_cell_contributes_to_minimum_size: false,
            center_cell_rect: ElkRectangle::default(),
        }))
    }

    fn grid(&self, id: CellId) -> &GridContainerCell {
        match &self.cell(id).kind {
            CellKind::Grid(c) => c,
            _ => unreachable!("not a grid container cell"),
        }
    }

    fn grid_mut(&mut self, id: CellId) -> &mut GridContainerCell {
        match &mut self.cell_mut(id).kind {
            CellKind::Grid(c) => c,
            _ => unreachable!("not a grid container cell"),
        }
    }

    /// `GridContainerCell.getGap()`.
    pub fn grid_gap(&self, id: CellId) -> f64 {
        self.grid(id).gap
    }

    /// `GridContainerCell.getCell(row, col)`.
    pub fn grid_get_cell(
        &self,
        id: CellId,
        row: ContainerArea,
        col: ContainerArea,
    ) -> Option<CellId> {
        self.grid(id).cells[row.ordinal()][col.ordinal()]
    }

    /// `GridContainerCell.setCell(row, col, cell)`.
    pub fn grid_set_cell(
        &mut self,
        id: CellId,
        row: ContainerArea,
        col: ContainerArea,
        cell: CellId,
    ) {
        self.grid_mut(id).cells[row.ordinal()][col.ordinal()] = Some(cell);
    }

    /// `setCenterCellMinimumSize(minimumSize)`: a copy.
    pub fn grid_set_center_cell_minimum_size(&mut self, id: CellId, minimum_size: KVector) {
        self.grid_mut(id).center_cell_minimum_size = Some(minimum_size);
    }

    /// `setOnlyCenterCellContributesToMinimumSize(contribution)`.
    pub fn grid_set_only_center_cell_contributes_to_minimum_size(
        &mut self,
        id: CellId,
        contribution: bool,
    ) {
        self.grid_mut(id)
            .only_center_cell_contributes_to_minimum_size = contribution;
    }

    /// `getCenterCellRectangle()`: a copy.
    pub fn grid_center_cell_rectangle(&self, id: CellId) -> ElkRectangle {
        self.grid(id).center_cell_rect
    }

    /// `GridContainerCell.getMinimumWidth()`.
    pub(super) fn grid_minimum_width(&self, id: CellId) -> f64 {
        let grid = self.grid(id);
        let mut width = 0.0;

        if grid.only_center_cell_contributes_to_minimum_size {
            if let Some(size) = grid.center_cell_minimum_size {
                width = size.x;
            } else if let Some(center) = grid.cells[1][1] {
                width = self.get_minimum_width(center);
            }
        } else if grid.tabular {
            width = self.sum_with_gaps(id, self.min_column_widths(id, None, true));
        } else {
            // Go over each row and find the widest one
            for &area in ContainerArea::VALUES {
                width = math::max(
                    width,
                    self.sum_with_gaps(id, self.min_column_widths(id, Some(area), true)),
                );
            }
        }

        if width > 0.0 {
            width + self.padding(id).left + self.padding(id).right
        } else {
            0.0
        }
    }

    /// `GridContainerCell.getMinimumHeight()`.
    pub(super) fn grid_minimum_height(&self, id: CellId) -> f64 {
        let grid = self.grid(id);
        let height;

        if grid.only_center_cell_contributes_to_minimum_size {
            if let Some(size) = grid.center_cell_minimum_size {
                height = size.y;
            } else if let Some(center) = grid.cells[1][1] {
                height = self.get_minimum_height(center);
            } else {
                height = 0.0;
            }
        } else {
            height = self.sum_with_gaps(id, self.min_row_heights(id, true));
        }

        if height > 0.0 {
            height + self.padding(id).top + self.padding(id).bottom
        } else {
            0.0
        }
    }

    /// `GridContainerCell.layoutChildrenHorizontally()`.
    pub(super) fn grid_layout_children_horizontally(&mut self, id: CellId) {
        if self.grid(id).tabular {
            let col_widths = self.min_column_widths(id, None, false);
            for &row in ContainerArea::VALUES {
                self.apply_widths_to_row(id, row, col_widths);
            }
        } else {
            for &row in ContainerArea::VALUES {
                let col_widths = self.min_column_widths(id, Some(row), false);
                self.apply_widths_to_row(id, row, col_widths);
            }
        }
    }

    /// `GridContainerCell.layoutChildrenVertically()`.
    pub(super) fn grid_layout_children_vertically(&mut self, id: CellId) {
        let cell_rectangle = *self.cell_rectangle(id);
        let cell_padding = *self.padding(id);
        let gap = self.grid(id).gap;

        let mut row_heights = self.min_row_heights(id, false);

        // Top and bottom rows
        self.apply_height_to_row(
            id,
            ContainerArea::Begin,
            cell_rectangle.y + cell_padding.top,
            row_heights,
        );
        self.apply_height_to_row(
            id,
            ContainerArea::End,
            cell_rectangle.y + cell_rectangle.height - cell_padding.bottom - row_heights[2],
            row_heights,
        );

        // The center row gets whatever space is left
        let mut free_content_area_height =
            cell_rectangle.height - cell_padding.top - cell_padding.bottom;
        if row_heights[0] > 0.0 {
            row_heights[0] += gap;
            free_content_area_height -= row_heights[0];
        }
        if row_heights[2] > 0.0 {
            row_heights[2] += gap;
            free_content_area_height -= row_heights[2];
        }

        // Remember the center cell's rectangle
        {
            let grid = self.grid_mut(id);
            grid.center_cell_rect.height = math::max(0.0, free_content_area_height);
            grid.center_cell_rect.y = cell_rectangle.y
                + cell_padding.top
                + (grid.center_cell_rect.height - free_content_area_height) / 2.0;
        }

        row_heights[1] = math::max(row_heights[1], free_content_area_height);
        self.apply_height_to_row(
            id,
            ContainerArea::Center,
            cell_rectangle.y + cell_padding.top + row_heights[0]
                - (row_heights[1] - free_content_area_height) / 2.0,
            row_heights,
        );
    }

    /// `minColumnWidths(row, respectContributionFlag)`: of one row, or of every row (`None`).
    fn min_column_widths(
        &self,
        id: CellId,
        row: Option<ContainerArea>,
        respect_contribution_flag: bool,
    ) -> [f64; 3] {
        let mut col_widths = [
            self.min_width_of_column(id, ContainerArea::Begin, row, respect_contribution_flag),
            self.min_width_of_column(id, ContainerArea::Center, row, respect_contribution_flag),
            self.min_width_of_column(id, ContainerArea::End, row, respect_contribution_flag),
        ];
        if self.grid(id).symmetrical {
            col_widths[0] = math::max(col_widths[0], col_widths[2]);
            col_widths[2] = col_widths[0];
        }
        col_widths
    }

    /// `minWidthOfColumn(column, row, respectContributionFlag)`.
    fn min_width_of_column(
        &self,
        id: CellId,
        column: ContainerArea,
        row: Option<ContainerArea>,
        respect_contribution_flag: bool,
    ) -> f64 {
        let grid = self.grid(id);
        let mut max_min_width = 0.0;
        match row {
            None => {
                for row_index in 0..ROWS {
                    max_min_width = math::max(
                        max_min_width,
                        self.min_width_of_cell(
                            grid.cells[row_index][column.ordinal()],
                            respect_contribution_flag,
                        ),
                    );
                }
            }
            Some(row) => {
                max_min_width = self.min_width_of_cell(
                    grid.cells[row.ordinal()][column.ordinal()],
                    respect_contribution_flag,
                );
            }
        }

        if column == ContainerArea::Center {
            if let Some(size) = grid.center_cell_minimum_size {
                max_min_width = math::max(max_min_width, size.x);
            }
        }

        max_min_width
    }

    /// `minRowHeights(respectContributionFlag)`.
    fn min_row_heights(&self, id: CellId, respect_contribution_flag: bool) -> [f64; 3] {
        let mut row_heights = [
            self.min_height_of_row(id, ContainerArea::Begin, respect_contribution_flag),
            self.min_height_of_row(id, ContainerArea::Center, respect_contribution_flag),
            self.min_height_of_row(id, ContainerArea::End, respect_contribution_flag),
        ];
        if self.grid(id).symmetrical {
            row_heights[0] = math::max(row_heights[0], row_heights[2]);
            row_heights[2] = row_heights[0];
        }
        row_heights
    }

    /// `minHeightOfRow(row, respectContributionFlag)`.
    fn min_height_of_row(
        &self,
        id: CellId,
        row: ContainerArea,
        respect_contribution_flag: bool,
    ) -> f64 {
        let grid = self.grid(id);
        let mut max_min_height = 0.0;
        for column in 0..COLUMNS {
            max_min_height = math::max(
                max_min_height,
                self.min_height_of_cell(
                    grid.cells[row.ordinal()][column],
                    respect_contribution_flag,
                ),
            );
        }

        if row == ContainerArea::Center {
            if let Some(size) = grid.center_cell_minimum_size {
                max_min_height = math::max(max_min_height, size.y);
            }
        }

        max_min_height
    }

    /// `sumWithGaps(values)`: the sum of the positive values and a gap between each two of them.
    fn sum_with_gaps(&self, id: CellId, values: [f64; 3]) -> f64 {
        let mut sum = 0.0;
        let mut active_components = 0;
        for val in values {
            if val > 0.0 {
                sum += val;
                active_components += 1;
            }
        }
        if active_components > 1 {
            sum += self.grid(id).gap * (active_components - 1) as f64;
        }
        sum
    }

    /// `applyWidthsToRow(row, colWidths)`.
    fn apply_widths_to_row(&mut self, id: CellId, row: ContainerArea, mut col_widths: [f64; 3]) {
        let cell_rectangle = *self.cell_rectangle(id);
        let cell_padding = *self.padding(id);
        let gap = self.grid(id).gap;

        // Left and right columns
        self.apply_width_to_column(
            id,
            ContainerArea::Begin,
            cell_rectangle.x + cell_padding.left,
            col_widths,
        );
        self.apply_width_to_column(
            id,
            ContainerArea::End,
            cell_rectangle.x + cell_rectangle.width - cell_padding.right - col_widths[2],
            col_widths,
        );

        // The center column gets whatever space is left
        let mut free_content_area_width =
            cell_rectangle.width - cell_padding.left - cell_padding.right;
        if col_widths[0] > 0.0 {
            col_widths[0] += gap;
            free_content_area_width -= col_widths[0];
        }
        if col_widths[2] > 0.0 {
            col_widths[2] += gap;
            free_content_area_width -= col_widths[2];
        }

        let center_width = math::max(0.0, free_content_area_width);
        col_widths[1] = math::max(col_widths[1], free_content_area_width);
        self.apply_width_to_column(
            id,
            ContainerArea::Center,
            cell_rectangle.x + cell_padding.left + col_widths[0]
                - (col_widths[1] - free_content_area_width) / 2.0,
            col_widths,
        );

        // Remember the center cell's rectangle
        if row == ContainerArea::Center {
            let grid = self.grid_mut(id);
            grid.center_cell_rect.width = center_width;
            grid.center_cell_rect.x = cell_rectangle.x
                + cell_padding.left
                + (center_width - free_content_area_width) / 2.0;
        }
    }

    /// `applyWidthToColumn(column, x, colWidths)`: to the cells of every row of the column.
    fn apply_width_to_column(
        &mut self,
        id: CellId,
        column: ContainerArea,
        x: f64,
        col_widths: [f64; 3],
    ) {
        for row in 0..ROWS {
            let cell = self.grid(id).cells[row][column.ordinal()];
            self.apply_horizontal_layout(cell, x, col_widths[column.ordinal()]);
        }
    }

    /// `applyHeightToRow(row, y, rowHeights)`.
    fn apply_height_to_row(
        &mut self,
        id: CellId,
        row: ContainerArea,
        y: f64,
        row_heights: [f64; 3],
    ) {
        for column in 0..COLUMNS {
            let cell = self.grid(id).cells[row.ordinal()][column];
            self.apply_vertical_layout(cell, y, row_heights[row.ordinal()]);
        }
    }
}
