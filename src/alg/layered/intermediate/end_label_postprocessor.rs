// Copyright (c) 2012, 2022 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// EndLabelPostprocessor.java. Changes: functions on the arena; the progress monitor is left out;
// the node's END_LABELS is the cell system and port map EndLabelPreprocessor made (see
// end_label_preprocessor.rs), whose map values are visited in the map's order.

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;

/// `EndLabelPostprocessor`: moves each node's end label cells by the node's position and places
/// their labels.
#[derive(Debug, Default)]
pub struct EndLabelPostprocessor;

impl ILayoutProcessor for EndLabelPostprocessor {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // We iterate over each node's label cells and offset and place them
        for node in g.layered_nodes(layered_graph) {
            if (g[node].node_type == NodeType::Normal
                || g[node].node_type == NodeType::ExternalPort)
                && g[node].props.has(InternalProperties::END_LABELS)
            {
                process_node(g, node);
            }
        }

        Ok(())
    }
}

/// `processNode(node)`.
fn process_node(g: &mut LGraphArena, node: NodeId) {
    // The node should have a non-empty list of label cells, or something went TERRIBLY WRONG!!!
    let end_label_cells = g[node]
        .props
        .get_opt(InternalProperties::END_LABELS)
        .expect("end labels");

    let node_pos = g[node].pos;

    {
        let mut end_labels = end_label_cells.borrow_mut();
        let cells: Vec<_> = end_labels.map.values().copied().collect();
        for label_cell in cells {
            end_labels
                .cells
                .cell_rectangle_mut(label_cell)
                .move_by(node_pos);

            end_labels
                .cells
                .label_cell_apply_label_layout(g, label_cell);
        }
    }

    // Remove label cells
    g[node].props.set_opt(InternalProperties::END_LABELS, None);
}
