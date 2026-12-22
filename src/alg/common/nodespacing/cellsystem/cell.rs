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
// cellsystem/Cell.java. Changes: the cells of one node live in an arena (`CellSystem`) and are
// named by `CellId`, since containers and the node context share them; `Cell`'s fields are the
// arena entry's, the subclass's are its `CellKind`, and the abstract methods dispatch on the
// kind to the subclass files.

use super::atomic_cell::AtomicCell;
use super::grid_container_cell::GridContainerCell;
use super::label_cell::LabelCell;
use super::strip_container_cell::StripContainerCell;
use crate::core::math::elk_rectangle::ElkRectangle;
use crate::core::math::spacing::Spacing;

/// A cell of a node's cell system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellId(pub usize);

/// What kind of cell an entry is: the Java subclass and its fields.
#[derive(Debug)]
pub enum CellKind {
    Atomic(AtomicCell),
    Label(LabelCell),
    Strip(StripContainerCell),
    Grid(GridContainerCell),
}

/// `Cell`: the fields every cell has.
#[derive(Debug)]
pub struct Cell {
    /// `padding`.
    padding: Spacing,
    /// `cellRectangle`.
    cell_rectangle: ElkRectangle,
    contributes_to_minimum_width: bool,
    contributes_to_minimum_height: bool,
    pub kind: CellKind,
}

/// Every cell of one node context.
#[derive(Debug, Default)]
pub struct CellSystem {
    cells: Vec<Cell>,
}

impl CellSystem {
    /// `new <Cell>(...)`: a new cell of the kind, with no padding and an empty rectangle.
    pub fn add(&mut self, kind: CellKind) -> CellId {
        let id = CellId(self.cells.len());
        self.cells.push(Cell {
            padding: Spacing::default(),
            cell_rectangle: ElkRectangle::default(),
            contributes_to_minimum_width: false,
            contributes_to_minimum_height: false,
            kind,
        });
        id
    }

    pub fn cell(&self, id: CellId) -> &Cell {
        &self.cells[id.0]
    }

    pub fn cell_mut(&mut self, id: CellId) -> &mut Cell {
        &mut self.cells[id.0]
    }

    /// `getPadding()`.
    pub fn padding(&self, id: CellId) -> &Spacing {
        &self.cells[id.0].padding
    }

    /// `getPadding()`, to change it.
    pub fn padding_mut(&mut self, id: CellId) -> &mut Spacing {
        &mut self.cells[id.0].padding
    }

    /// `getCellRectangle()`.
    pub fn cell_rectangle(&self, id: CellId) -> &ElkRectangle {
        &self.cells[id.0].cell_rectangle
    }

    /// `getCellRectangle()`, to change it.
    pub fn cell_rectangle_mut(&mut self, id: CellId) -> &mut ElkRectangle {
        &mut self.cells[id.0].cell_rectangle
    }

    /// `isContributingToMinimumWidth()`.
    pub fn is_contributing_to_minimum_width(&self, id: CellId) -> bool {
        self.cells[id.0].contributes_to_minimum_width
    }

    /// `setContributesToMinimumWidth(contributes)`.
    pub fn set_contributes_to_minimum_width(&mut self, id: CellId, contributes: bool) {
        self.cells[id.0].contributes_to_minimum_width = contributes;
    }

    /// `isContributingToMinimumHeight()`.
    pub fn is_contributing_to_minimum_height(&self, id: CellId) -> bool {
        self.cells[id.0].contributes_to_minimum_height
    }

    /// `setContributesToMinimumHeight(contributes)`.
    pub fn set_contributes_to_minimum_height(&mut self, id: CellId, contributes: bool) {
        self.cells[id.0].contributes_to_minimum_height = contributes;
    }

    /// `getMinimumWidth()`: the width the cell needs, padding included.
    pub fn get_minimum_width(&self, id: CellId) -> f64 {
        match &self.cells[id.0].kind {
            CellKind::Atomic(_) => self.atomic_minimum_width(id),
            CellKind::Label(_) => self.label_minimum_width(id),
            CellKind::Strip(_) => self.strip_minimum_width(id),
            CellKind::Grid(_) => self.grid_minimum_width(id),
        }
    }

    /// `getMinimumHeight()`: the height the cell needs, padding included.
    pub fn get_minimum_height(&self, id: CellId) -> f64 {
        match &self.cells[id.0].kind {
            CellKind::Atomic(_) => self.atomic_minimum_height(id),
            CellKind::Label(_) => self.label_minimum_height(id),
            CellKind::Strip(_) => self.strip_minimum_height(id),
            CellKind::Grid(_) => self.grid_minimum_height(id),
        }
    }
}
