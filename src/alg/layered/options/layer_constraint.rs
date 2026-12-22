// Copyright (c) 2011, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/LayerConstraint.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); the Java methods are not used by the ported code and are left out.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.LayerConstraint`.
    pub enum LayerConstraint {
        None = "NONE",
        First = "FIRST",
        FirstSeparate = "FIRST_SEPARATE",
        Last = "LAST",
        LastSeparate = "LAST_SEPARATE",
    }
}
