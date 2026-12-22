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
// cellsystem/AtomicCell.java. Changes: the cell's own field as a kind of the arena's cell (see
// cell.rs), its methods on the arena; setMinimumContentAreaSize has no caller in the ported
// code and is left out.

use super::cell::{CellId, CellKind, CellSystem};
use crate::core::math::kvector::KVector;

/// `AtomicCell`: a cell with a minimum size of its content area and no children.
#[derive(Debug, Default)]
pub struct AtomicCell {
    /// `minimumContentAreaSize`.
    pub minimum_content_area_size: KVector,
}

impl CellSystem {
    /// `new AtomicCell()`.
    pub fn new_atomic_cell(&mut self) -> CellId {
        self.add(CellKind::Atomic(AtomicCell::default()))
    }

    /// The `AtomicCell` with this id.
    pub fn atomic(&self, id: CellId) -> &AtomicCell {
        match &self.cell(id).kind {
            CellKind::Atomic(c) => c,
            _ => unreachable!("not an atomic cell"),
        }
    }

    /// `getMinimumContentAreaSize()`, to change it.
    pub fn minimum_content_area_size_mut(&mut self, id: CellId) -> &mut KVector {
        match &mut self.cell_mut(id).kind {
            CellKind::Atomic(c) => &mut c.minimum_content_area_size,
            _ => unreachable!("not an atomic cell"),
        }
    }

    /// `AtomicCell.getMinimumWidth()`: the content area's minimum width plus padding.
    pub(super) fn atomic_minimum_width(&self, id: CellId) -> f64 {
        let padding = self.padding(id);
        self.atomic(id).minimum_content_area_size.x + padding.left + padding.right
    }

    /// `AtomicCell.getMinimumHeight()`.
    pub(super) fn atomic_minimum_height(&self, id: CellId) -> f64 {
        let padding = self.padding(id);
        self.atomic(id).minimum_content_area_size.y + padding.top + padding.bottom
    }
}
