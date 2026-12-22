// Copyright (c) 2009, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/PortSide.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the ported code calls.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.PortSide`.
    pub enum PortSide {
        Undefined = "UNDEFINED",
        North = "NORTH",
        East = "EAST",
        South = "SOUTH",
        West = "WEST",
    }
}

use super::direction::Direction;

impl PortSide {
    /// `opposed()`.
    pub fn opposed(self) -> PortSide {
        match self {
            PortSide::North => PortSide::South,
            PortSide::East => PortSide::West,
            PortSide::South => PortSide::North,
            PortSide::West => PortSide::East,
            PortSide::Undefined => PortSide::Undefined,
        }
    }

    /// `right()`: the next side clockwise.
    pub fn right(self) -> PortSide {
        match self {
            PortSide::North => PortSide::East,
            PortSide::East => PortSide::South,
            PortSide::South => PortSide::West,
            PortSide::West => PortSide::North,
            PortSide::Undefined => PortSide::Undefined,
        }
    }

    /// `left()`: the next side counter-clockwise.
    pub fn left(self) -> PortSide {
        match self {
            PortSide::North => PortSide::West,
            PortSide::East => PortSide::North,
            PortSide::South => PortSide::East,
            PortSide::West => PortSide::South,
            PortSide::Undefined => PortSide::Undefined,
        }
    }

    /// `PortSide.fromDirection(direction)`.
    pub fn from_direction(direction: Direction) -> PortSide {
        match direction {
            Direction::Up => PortSide::North,
            Direction::Right => PortSide::East,
            Direction::Down => PortSide::South,
            Direction::Left => PortSide::West,
            Direction::Undefined => PortSide::Undefined,
        }
    }
}
