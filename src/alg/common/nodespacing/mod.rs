// Copyright (c) 2014, 2015 Kiel University and others.
// Copyright (c) 2017, 2019 Kiel University and others.
// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, the package org.eclipse.elk.alg.common.nodespacing in
// plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// (NodeDimensionCalculation.java, NodeLabelAndSizeCalculator.java, NodeMarginCalculator.java,
// and the packages cellsystem and internal). Changes: this file only gathers the package's
// translated files.

//! `org.eclipse.elk.alg.common.nodespacing`: node sizes, port and label placement on nodes, and
//! node margins, on the layered graph through its adapters
//! (`alg::layered::graph::l_graph_adapters`).

pub mod cellsystem;
pub mod internal;
pub mod node_dimension_calculation;
pub mod node_label_and_size_calculator;
pub mod node_margin_calculator;
