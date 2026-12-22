// Copyright (c) 2012, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/options/SizeOptions.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); the Java methods are not used by the ported code and are left out.

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.core.options.SizeOptions`.
    pub enum SizeOptions {
        DefaultMinimumSize = "DEFAULT_MINIMUM_SIZE",
        MinimumSizeAccountsForPadding = "MINIMUM_SIZE_ACCOUNTS_FOR_PADDING",
        ComputePadding = "COMPUTE_PADDING",
        OutsideNodeLabelsOverhang = "OUTSIDE_NODE_LABELS_OVERHANG",
        PortsOverhang = "PORTS_OVERHANG",
        UniformPortSpacing = "UNIFORM_PORT_SPACING",
        SpaceEfficientPortLabels = "SPACE_EFFICIENT_PORT_LABELS",
        ForceTabularNodeLabels = "FORCE_TABULAR_NODE_LABELS",
        Asymmetrical = "ASYMMETRICAL",
    }
}
