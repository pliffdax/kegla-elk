// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/ContentAlignment.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the ported code calls.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.ContentAlignment`.
    pub enum ContentAlignment {
        VTop = "V_TOP",
        VCenter = "V_CENTER",
        VBottom = "V_BOTTOM",
        HLeft = "H_LEFT",
        HCenter = "H_CENTER",
        HRight = "H_RIGHT",
    }
}

use crate::java::util::EnumSet;

impl ContentAlignment {
    /// `ContentAlignment.topLeft()`.
    pub fn top_left() -> EnumSet<ContentAlignment> {
        EnumSet::of(&[ContentAlignment::VTop, ContentAlignment::HLeft])
    }
}
