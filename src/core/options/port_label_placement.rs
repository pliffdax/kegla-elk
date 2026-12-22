// Copyright (c) 2012, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/PortLabelPlacement.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the ported code calls.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.PortLabelPlacement`.
    pub enum PortLabelPlacement {
        Outside = "OUTSIDE",
        Inside = "INSIDE",
        NextToPortIfPossible = "NEXT_TO_PORT_IF_POSSIBLE",
        AlwaysSameSide = "ALWAYS_SAME_SIDE",
        AlwaysOtherSameSide = "ALWAYS_OTHER_SAME_SIDE",
        SpaceEfficient = "SPACE_EFFICIENT",
    }
}

use crate::java::util::EnumSet;

impl PortLabelPlacement {
    /// `PortLabelPlacement.outside()`.
    pub fn outside() -> EnumSet<PortLabelPlacement> {
        EnumSet::of(&[PortLabelPlacement::Outside])
    }

    /// `PortLabelPlacement.isFixed(placement)`.
    pub fn is_fixed(placement: &EnumSet<PortLabelPlacement>) -> bool {
        !placement.contains(PortLabelPlacement::Inside)
            && !placement.contains(PortLabelPlacement::Outside)
    }

    /// `PortLabelPlacement.isValid(placement)`: at most one of `INSIDE` and `OUTSIDE`, and at
    /// most one of `ALWAYS_SAME_SIDE`, `ALWAYS_OTHER_SAME_SIDE` and `SPACE_EFFICIENT`.
    pub fn is_valid(placement: &EnumSet<PortLabelPlacement>) -> bool {
        let valid_inside_outside =
            EnumSet::of(&[PortLabelPlacement::Inside, PortLabelPlacement::Outside]);
        if valid_inside_outside.intersection_len(placement) > 1 {
            return false;
        }
        let valid_position = EnumSet::of(&[
            PortLabelPlacement::AlwaysSameSide,
            PortLabelPlacement::AlwaysOtherSameSide,
            PortLabelPlacement::SpaceEfficient,
        ]);
        if valid_position.intersection_len(placement) > 1 {
            return false;
        }
        true
    }
}
