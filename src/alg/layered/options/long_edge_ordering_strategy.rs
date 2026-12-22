// Copyright (c) 2020 sdo and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/LongEdgeOrderingStrategy.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept).

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.LongEdgeOrderingStrategy`.
    pub enum LongEdgeOrderingStrategy {
        DummyNodeOver = "DUMMY_NODE_OVER",
        DummyNodeUnder = "DUMMY_NODE_UNDER",
        Equal = "EQUAL",
    }
}

impl LongEdgeOrderingStrategy {
    /// `returnValue()`.
    pub fn return_value(self) -> i32 {
        match self {
            LongEdgeOrderingStrategy::DummyNodeOver => i32::MAX,
            LongEdgeOrderingStrategy::DummyNodeUnder => i32::MIN,
            LongEdgeOrderingStrategy::Equal => 0,
        }
    }
}
