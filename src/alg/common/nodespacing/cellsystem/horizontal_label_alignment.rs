// Copyright (c) 2015, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// cellsystem/HorizontalLabelAlignment.java. Changes: none.

use crate::java_enum;

java_enum! {
    /// `HorizontalLabelAlignment`: how labels are aligned horizontally in a label cell.
    pub enum HorizontalLabelAlignment {
        Left = "LEFT",
        Center = "CENTER",
        Right = "RIGHT",
    }
}
