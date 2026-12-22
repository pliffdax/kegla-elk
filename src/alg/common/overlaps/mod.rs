// Copyright (c) 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, the package org.eclipse.elk.alg.common.overlaps in
// plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/overlaps/
// (GreedyRectangleStripOverlapRemover.java, IRectangleStripOverlapRemovalStrategy.java,
// RectangleStripOverlapRemover.java). Changes: this file only gathers the package's translated
// files.

//! `org.eclipse.elk.alg.common.overlaps`: removing overlaps between rectangles in a strip (used
//! by the port label placement of `nodespacing` and, later, by the self-loop router).

pub mod greedy_rectangle_strip_overlap_remover;
pub mod rectangle_strip_overlap_remover;
