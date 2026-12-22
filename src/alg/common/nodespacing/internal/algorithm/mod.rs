// Copyright (c) 2017 Kiel University and others.
// Copyright (c) 2017, 2019 Kiel University and others.
// Copyright (c) 2017, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, the package org.eclipse.elk.alg.common.nodespacing.internal.algorithm in
// plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/internal/
// algorithm/ (CellSystemConfigurator.java, HorizontalPortPlacementSizeCalculator.java,
// InsidePortLabelCellCreator.java, LabelPlacer.java, NodeLabelAndSizeUtilities.java,
// NodeLabelCellCreator.java, NodeSizeCalculator.java, PortContextCreator.java,
// PortLabelPlacementCalculator.java, PortPlacementCalculator.java,
// VerticalPortPlacementSizeCalculator.java). Changes: this file only gathers the package's
// translated files.

//! `org.eclipse.elk.alg.common.nodespacing.internal.algorithm`: the steps of
//! `NodeLabelAndSizeCalculator`.

pub mod cell_system_configurator;
pub mod horizontal_port_placement_size_calculator;
pub mod inside_port_label_cell_creator;
pub mod label_placer;
pub mod node_label_and_size_utilities;
pub mod node_label_cell_creator;
pub mod node_size_calculator;
pub mod port_context_creator;
pub mod port_label_placement_calculator;
pub mod port_placement_calculator;
pub mod vertical_port_placement_size_calculator;
