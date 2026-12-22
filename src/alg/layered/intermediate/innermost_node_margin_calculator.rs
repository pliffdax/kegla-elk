// Copyright (c) 2010, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// InnermostNodeMarginCalculator.java. Changes: none beyond the arena (see l_graph.rs).

use crate::alg::common::nodespacing::node_dimension_calculation;
use crate::alg::layered::graph::l_graph_adapters;
use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;

/// `InnermostNodeMarginCalculator`: sets every node's margins to the space its ports, port
/// labels and node labels take; self loops, comment boxes and end labels are added later.
#[derive(Debug, Default)]
pub struct InnermostNodeMarginCalculator;

impl ILayoutProcessor for InnermostNodeMarginCalculator {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // Calculate the margins using ELK's utility methods. What is not included in the margins
        // yet are is space required for self loops and comment boxes. We will deal with all of
        // those later.
        node_dimension_calculation::get_node_margin_calculator(l_graph_adapters::adapt_all(
            layered_graph,
            false,
        ))
        .exclude_edge_head_tail_labels()
        .process(g);
        Ok(())
    }
}
