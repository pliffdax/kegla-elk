// Copyright (c) 2015, 2017 Kiel University and others.
// Copyright (c) 2017, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, the package org.eclipse.elk.alg.common.nodespacing.internal in
// plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/internal/
// (NodeContext.java, NodeLabelLocation.java, PortContext.java). Changes: this file only gathers
// the package's translated files.

//! `org.eclipse.elk.alg.common.nodespacing.internal`: the state of the size calculation for one
//! node and its ports, and its steps (`algorithm`).

pub mod algorithm;
pub mod node_context;
pub mod node_label_location;
pub mod port_context;
