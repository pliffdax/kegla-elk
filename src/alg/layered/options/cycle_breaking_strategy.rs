// Copyright (c) 2010, 2025 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/CycleBreakingStrategy.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); create() is in alg::layered::layered_phases, which maps a strategy to the phase it creates.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.CycleBreakingStrategy`.
    pub enum CycleBreakingStrategy {
        Greedy = "GREEDY",
        DepthFirst = "DEPTH_FIRST",
        Interactive = "INTERACTIVE",
        ModelOrder = "MODEL_ORDER",
        GreedyModelOrder = "GREEDY_MODEL_ORDER",
        SccConnectivity = "SCC_CONNECTIVITY",
        SccNodeType = "SCC_NODE_TYPE",
        DfsNodeOrder = "DFS_NODE_ORDER",
        BfsNodeOrder = "BFS_NODE_ORDER",
    }
}
