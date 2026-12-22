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
// loops/SelfLoopType.java. Changes: the constants as a Rust enum with JavaEnum (ordinal order
// kept); `fromPortSides` panics where Java throws IllegalArgumentException (a port without a
// side, which every caller rules out first).

use crate::core::options::port_side::PortSide;
use crate::java::util::EnumSet;
use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.intermediate.loops.SelfLoopType`.
    pub enum SelfLoopType {
        OneSide = "ONE_SIDE",
        TwoSidesCorner = "TWO_SIDES_CORNER",
        TwoSidesOpposing = "TWO_SIDES_OPPOSING",
        ThreeSides = "THREE_SIDES",
        FourSides = "FOUR_SIDES",
    }
}

impl SelfLoopType {
    /// `fromPortSides(portSides)`.
    pub fn from_port_sides(port_sides: &EnumSet<PortSide>) -> Option<SelfLoopType> {
        assert!(
            !port_sides.contains(PortSide::Undefined),
            "Port sides must not contain UNDEFINED"
        );
        match port_sides.len() {
            1 => Some(SelfLoopType::OneSide),
            2 => {
                let east_west =
                    port_sides.contains(PortSide::East) && port_sides.contains(PortSide::West);
                let north_south =
                    port_sides.contains(PortSide::North) && port_sides.contains(PortSide::South);
                if east_west || north_south {
                    Some(SelfLoopType::TwoSidesOpposing)
                } else {
                    Some(SelfLoopType::TwoSidesCorner)
                }
            }
            3 => Some(SelfLoopType::ThreeSides),
            4 => Some(SelfLoopType::FourSides),
            _ => None,
        }
    }
}
