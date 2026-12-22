// Copyright (c) 2018 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/PortSortingStrategy.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept).

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.PortSortingStrategy`: how `PortListSorter` orders the
    /// ports of a node with `FIXED_SIDE` port constraints.
    pub enum PortSortingStrategy {
        InputOrder = "INPUT_ORDER",
        PortDegree = "PORT_DEGREE",
    }
}
