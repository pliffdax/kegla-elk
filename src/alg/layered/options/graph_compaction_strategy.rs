// Copyright (c) 2016 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/GraphCompactionStrategy.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); the Java methods are not used by the ported code and are left out.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.GraphCompactionStrategy`.
    pub enum GraphCompactionStrategy {
        None = "NONE",
        Left = "LEFT",
        Right = "RIGHT",
        LeftRightConstraintLocking = "LEFT_RIGHT_CONSTRAINT_LOCKING",
        LeftRightConnectionLocking = "LEFT_RIGHT_CONNECTION_LOCKING",
        EdgeLength = "EDGE_LENGTH",
    }
}
