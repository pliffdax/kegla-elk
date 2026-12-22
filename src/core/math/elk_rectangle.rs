// Copyright (c) 2014, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/math/ElkRectangle.java.
// Changes: a Copy value type, so `new ElkRectangle(rect)` is a plain copy; only the methods the
// ported code calls (the constructors, setRect, union, move, getMaxX/Y); toString, equals, hashCode,
// the corner getters and intersects are left out.

use crate::java::lang::math;

/// `ElkRectangle`: a rectangle given by its upper left corner, width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ElkRectangle {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ElkRectangle {
    /// `new ElkRectangle(x, y, w, h)`.
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        ElkRectangle {
            x,
            y,
            width: w,
            height: h,
        }
    }

    /// `setRect(nx, ny, nw, nh)`.
    pub fn set_rect(&mut self, nx: f64, ny: f64, nw: f64, nh: f64) {
        self.x = nx;
        self.y = ny;
        self.width = nw;
        self.height = nh;
    }

    /// `union(other)`: the smallest rectangle containing this one and `other`.
    pub fn union(&mut self, other: &ElkRectangle) {
        let mut x1 = math::min(self.x, other.x);
        let mut y1 = math::min(self.y, other.y);
        let mut x2 = math::max(self.x + self.width, other.x + other.width);
        let mut y2 = math::max(self.y + self.height, other.y + other.height);
        if x2 < x1 {
            std::mem::swap(&mut x1, &mut x2);
        }
        if y2 < y1 {
            std::mem::swap(&mut y1, &mut y2);
        }
        self.set_rect(x1, y1, x2 - x1, y2 - y1);
    }

    /// `move(offset)` (`move` is a Rust keyword).
    pub fn move_by(&mut self, offset: crate::core::math::kvector::KVector) {
        self.x += offset.x;
        self.y += offset.y;
    }

    /// `getMaxX()`.
    pub fn max_x(&self) -> f64 {
        self.x + self.width
    }

    /// `getMaxY()`.
    pub fn max_y(&self) -> f64 {
        self.y + self.height
    }
}
