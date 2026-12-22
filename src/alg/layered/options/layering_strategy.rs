// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/LayeringStrategy.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); create() is in alg::layered::layered_phases.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.LayeringStrategy`.
    pub enum LayeringStrategy {
        NetworkSimplex = "NETWORK_SIMPLEX",
        LongestPath = "LONGEST_PATH",
        LongestPathSource = "LONGEST_PATH_SOURCE",
        CoffmanGraham = "COFFMAN_GRAHAM",
        Interactive = "INTERACTIVE",
        StretchWidth = "STRETCH_WIDTH",
        MinWidth = "MIN_WIDTH",
        BfModelOrder = "BF_MODEL_ORDER",
        DfModelOrder = "DF_MODEL_ORDER",
    }
}
