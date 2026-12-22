// Copyright (c) 2012, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/EdgeLabelSideSelection.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the ported code calls.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.EdgeLabelSideSelection`.
    pub enum EdgeLabelSideSelection {
        AlwaysUp = "ALWAYS_UP",
        AlwaysDown = "ALWAYS_DOWN",
        DirectionUp = "DIRECTION_UP",
        DirectionDown = "DIRECTION_DOWN",
        SmartUp = "SMART_UP",
        SmartDown = "SMART_DOWN",
    }
}

impl EdgeLabelSideSelection {
    /// `transpose()`.
    pub fn transpose(self) -> EdgeLabelSideSelection {
        match self {
            EdgeLabelSideSelection::AlwaysUp => EdgeLabelSideSelection::AlwaysDown,
            EdgeLabelSideSelection::AlwaysDown => EdgeLabelSideSelection::AlwaysUp,
            EdgeLabelSideSelection::DirectionUp => EdgeLabelSideSelection::DirectionDown,
            EdgeLabelSideSelection::DirectionDown => EdgeLabelSideSelection::DirectionUp,
            EdgeLabelSideSelection::SmartUp => EdgeLabelSideSelection::SmartDown,
            EdgeLabelSideSelection::SmartDown => EdgeLabelSideSelection::SmartUp,
        }
    }
}
