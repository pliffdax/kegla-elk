// Copyright (c) 2014, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// NodeDimensionCalculation.java. Changes: functions on the LGraph adapters (the one adapter
// implementation the ported code uses), taking the layered graph; `sortPortLists` has no caller
// in the ported code and is left out.

use super::node_label_and_size_calculator;
use super::node_margin_calculator::NodeMarginCalculator;
use crate::alg::layered::graph::l_graph_adapters::LGraphAdapter;
use crate::alg::layered::graph::LGraphArena;
use crate::error::ElkError;

/// `calculateLabelAndNodeSizes(adapter)`: sizes the adapter's nodes and places their ports and
/// labels.
pub fn calculate_label_and_node_sizes(
    g: &mut LGraphArena,
    adapter: &mut LGraphAdapter,
) -> Result<(), ElkError> {
    node_label_and_size_calculator::process(g, adapter)
}

/// `calculateNodeMargins(adapter)`: the margins of the adapter's nodes, everything included.
pub fn calculate_node_margins(g: &mut LGraphArena, adapter: LGraphAdapter) {
    let mut calcu = NodeMarginCalculator::new(adapter);
    calcu.process(g);
}

/// `getNodeMarginCalculator(adapter)`: a margin calculator to configure before running it.
pub fn get_node_margin_calculator(adapter: LGraphAdapter) -> NodeMarginCalculator {
    NodeMarginCalculator::new(adapter)
}
