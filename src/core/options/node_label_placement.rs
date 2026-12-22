// Copyright (c) 2012, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/NodeLabelPlacement.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the ported code calls.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.NodeLabelPlacement`.
    pub enum NodeLabelPlacement {
        HLeft = "H_LEFT",
        HCenter = "H_CENTER",
        HRight = "H_RIGHT",
        VTop = "V_TOP",
        VCenter = "V_CENTER",
        VBottom = "V_BOTTOM",
        Inside = "INSIDE",
        Outside = "OUTSIDE",
        HPriority = "H_PRIORITY",
    }
}

use crate::java::util::EnumSet;

impl NodeLabelPlacement {
    /// `NodeLabelPlacement.fixed()`: the empty set.
    pub fn fixed() -> EnumSet<NodeLabelPlacement> {
        EnumSet::none_of()
    }

    /// `NodeLabelPlacement.isValid(placement)`: at most one of `INSIDE` and `OUTSIDE`, of the
    /// horizontal and of the vertical constants.
    pub fn is_valid(placement: &EnumSet<NodeLabelPlacement>) -> bool {
        let valid_inside_outside =
            EnumSet::of(&[NodeLabelPlacement::Inside, NodeLabelPlacement::Outside]);
        if valid_inside_outside.intersection_len(placement) > 1 {
            return false;
        }
        let valid_horizontal = EnumSet::of(&[
            NodeLabelPlacement::HLeft,
            NodeLabelPlacement::HCenter,
            NodeLabelPlacement::HRight,
        ]);
        if valid_horizontal.intersection_len(placement) > 1 {
            return false;
        }
        let valid_vertical = EnumSet::of(&[
            NodeLabelPlacement::VTop,
            NodeLabelPlacement::VCenter,
            NodeLabelPlacement::VBottom,
        ]);
        if valid_vertical.intersection_len(placement) > 1 {
            return false;
        }
        true
    }
}
