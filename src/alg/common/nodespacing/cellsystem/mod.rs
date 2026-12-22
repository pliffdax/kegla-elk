// Copyright (c) 2017 Kiel University and others.
// Copyright (c) 2015, 2017 Kiel University and others.
// Copyright (c) 2017, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, the package org.eclipse.elk.alg.common.nodespacing.cellsystem in
// plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/cellsystem/
// (AtomicCell.java, Cell.java, ContainerArea.java, ContainerCell.java, GridContainerCell.java,
// HorizontalLabelAlignment.java, LabelCell.java, StripContainerCell.java,
// VerticalLabelAlignment.java). Changes: this file only gathers the package's translated files.

//! `org.eclipse.elk.alg.common.nodespacing.cellsystem`: the cells a node's area is divided into
//! for sizing it and placing its labels and ports. The cells of one node live in a
//! [`cell::CellSystem`], named by [`cell::CellId`].

pub mod atomic_cell;
pub mod cell;
pub mod container_area;
pub mod container_cell;
pub mod grid_container_cell;
pub mod horizontal_label_alignment;
pub mod label_cell;
pub mod strip_container_cell;
pub mod vertical_label_alignment;
