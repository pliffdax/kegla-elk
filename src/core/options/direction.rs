// Copyright (c) 2009, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/Direction.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the ported code calls.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.Direction`.
    pub enum Direction {
        Undefined = "UNDEFINED",
        Right = "RIGHT",
        Left = "LEFT",
        Down = "DOWN",
        Up = "UP",
    }
}

impl Direction {
    /// `isHorizontal()`.
    pub fn is_horizontal(self) -> bool {
        self == Direction::Left || self == Direction::Right
    }

    /// `isVertical()`.
    pub fn is_vertical(self) -> bool {
        self == Direction::Up || self == Direction::Down
    }
}
