// Copyright (c) 2014, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/LabelSide.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); the property
// LABEL_SIDE of this class is not read by the ported code (ELK Layered has its own,
// InternalProperties.LABEL_SIDE) and is left out.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.LabelSide`.
    pub enum LabelSide {
        Unknown = "UNKNOWN",
        Above = "ABOVE",
        Below = "BELOW",
        Inline = "INLINE",
    }
}

impl LabelSide {
    /// `opposite()`.
    pub fn opposite(self) -> LabelSide {
        match self {
            LabelSide::Above => LabelSide::Below,
            LabelSide::Below => LabelSide::Above,
            LabelSide::Inline => LabelSide::Inline,
            LabelSide::Unknown => LabelSide::Unknown,
        }
    }
}
