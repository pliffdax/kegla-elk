// Copyright (c) 2012, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/SizeConstraint.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the ported code calls.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.SizeConstraint`.
    pub enum SizeConstraint {
        Ports = "PORTS",
        PortLabels = "PORT_LABELS",
        NodeLabels = "NODE_LABELS",
        MinimumSize = "MINIMUM_SIZE",
    }
}

use crate::java::util::EnumSet;

impl SizeConstraint {
    /// `SizeConstraint.fixed()`: the empty set.
    pub fn fixed() -> EnumSet<SizeConstraint> {
        EnumSet::none_of()
    }
}
