// Copyright (c) 2009, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/PortConstraints.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the ported code calls.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.PortConstraints`.
    pub enum PortConstraints {
        Undefined = "UNDEFINED",
        Free = "FREE",
        FixedSide = "FIXED_SIDE",
        FixedOrder = "FIXED_ORDER",
        FixedRatio = "FIXED_RATIO",
        FixedPos = "FIXED_POS",
    }
}

impl PortConstraints {
    /// `isPosFixed()`.
    pub fn is_pos_fixed(self) -> bool {
        self == PortConstraints::FixedPos
    }

    /// `isRatioFixed()`.
    pub fn is_ratio_fixed(self) -> bool {
        self == PortConstraints::FixedRatio
    }

    /// `isOrderFixed()`.
    pub fn is_order_fixed(self) -> bool {
        matches!(
            self,
            PortConstraints::FixedOrder | PortConstraints::FixedRatio | PortConstraints::FixedPos
        )
    }

    /// `isSideFixed()`.
    pub fn is_side_fixed(self) -> bool {
        self != PortConstraints::Free && self != PortConstraints::Undefined
    }
}
