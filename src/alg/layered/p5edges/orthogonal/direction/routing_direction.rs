// Copyright (c) 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p5edges/
// orthogonal/direction/RoutingDirection.java. Changes: a Rust enum with JavaEnum.

use crate::java_enum;

java_enum! {
    /// `RoutingDirection`: the directions edges are routed in between two layers. Unlike a
    /// graph's `Direction`, several may arise in one graph, and there is no east to west.
    pub enum RoutingDirection {
        /// west to east routing direction.
        WestToEast = "WEST_TO_EAST",
        /// north to south routing direction.
        NorthToSouth = "NORTH_TO_SOUTH",
        /// south to north routing direction.
        SouthToNorth = "SOUTH_TO_NORTH",
    }
}
