// Copyright (c) 2016, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/
// CenterEdgeLabelPlacementStrategy.java. Changes: the constants as a Rust enum with JavaEnum
// (ordinal order kept).

use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.CenterEdgeLabelPlacementStrategy`.
    pub enum CenterEdgeLabelPlacementStrategy {
        MedianLayer = "MEDIAN_LAYER",
        TailLayer = "TAIL_LAYER",
        HeadLayer = "HEAD_LAYER",
        SpaceEfficientLayer = "SPACE_EFFICIENT_LAYER",
        WidestLayer = "WIDEST_LAYER",
        CenterLayer = "CENTER_LAYER",
    }
}

impl CenterEdgeLabelPlacementStrategy {
    /// `usesLabelSizeInformation()`.
    pub fn uses_label_size_information(self) -> bool {
        self == CenterEdgeLabelPlacementStrategy::WidestLayer
            || self == CenterEdgeLabelPlacementStrategy::CenterLayer
            || self == CenterEdgeLabelPlacementStrategy::SpaceEfficientLayer
    }
}
