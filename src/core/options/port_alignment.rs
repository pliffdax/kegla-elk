// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/PortAlignment.java.
// Changes: none.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.PortAlignment`: how free ports are spread along a side.
    pub enum PortAlignment {
        Distributed = "DISTRIBUTED",
        Justified = "JUSTIFIED",
        Begin = "BEGIN",
        Center = "CENTER",
        End = "END",
    }
}
