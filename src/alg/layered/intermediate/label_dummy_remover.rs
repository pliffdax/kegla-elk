// Copyright (c) 2012, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// LabelDummyRemover.java. Changes: functions on the arena; the progress monitor is left out; the
// layer's node iterator with its removal is an index loop (the node keeps its layer reference, as
// ListIterator.remove leaves it); Lists.reverse of the labels is a reversed iteration.

use crate::alg::layered::graph::{GraphId, LGraphArena, LabelId, NodeType, Origin};
use crate::alg::layered::intermediate::long_edge_joiner;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::math::kvector::KVector;
use crate::core::options::direction::Direction;
use crate::core::options::edge_routing::EdgeRouting;
use crate::core::options::label_side::LabelSide;
use crate::error::ElkError;

/// `LabelDummyRemover`: places the labels of each label dummy where the dummy was, gives them
/// back to their edge and removes the dummy, joining its edges.
#[derive(Debug, Default)]
pub struct LabelDummyRemover;

impl ILayoutProcessor for LabelDummyRemover {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let edge_label_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_EDGE_LABEL);
        let label_label_spacing = g[layered_graph]
            .props
            .get(LayeredOptions::SPACING_LABEL_LABEL);
        let layout_direction = g[layered_graph].props.get(LayeredOptions::DIRECTION);

        for layer in g[layered_graph].layers.clone() {
            // An iterator is necessary for traversing nodes, since dummy nodes might be removed
            let mut i = 0;
            while i < g[layer].nodes.len() {
                let node = g[layer].nodes[i];

                if g[node].node_type == NodeType::Label {
                    // First, place labels on position of dummy node
                    let Some(Origin::LEdge(origin_edge)) =
                        g[node].props.get_opt(InternalProperties::ORIGIN)
                    else {
                        panic!(
                            "java.lang.ClassCastException: a label dummy's origin is not an edge"
                        );
                    };
                    let thickness = g[origin_edge].props.get(LayeredOptions::EDGE_THICKNESS);
                    let labels_below_edge =
                        g[node].props.get(InternalProperties::LABEL_SIDE) == LabelSide::Below;

                    let mut curr_label_pos = g[node].pos;

                    // If the labels are to be placed below their edge, we need to move the first
                    // label's position down a bit to respect the label spacing
                    if labels_below_edge {
                        curr_label_pos.y += thickness + edge_label_spacing;
                    }

                    // Calculate the space available for the placement of labels
                    let label_space = KVector::new(
                        g[node].size.x,
                        g[node].size.y
                            + if g.node_is_inline_edge_label(node) {
                                0.0
                            } else {
                                -thickness - edge_label_spacing
                            },
                    );

                    // Place labels
                    let represented_labels = g[node]
                        .props
                        .get_opt(InternalProperties::REPRESENTED_LABELS)
                        .expect(
                            "java.lang.NullPointerException: a label dummy's represented labels",
                        );

                    if layout_direction.is_vertical() {
                        place_labels_for_vertical_layout(
                            g,
                            &represented_labels,
                            curr_label_pos,
                            label_label_spacing,
                            label_space,
                            labels_below_edge,
                            layout_direction,
                        );
                    } else {
                        place_labels_for_horizontal_layout(
                            g,
                            &represented_labels,
                            curr_label_pos,
                            label_label_spacing,
                            label_space,
                        );
                    }

                    // Add represented labels back to the original edge
                    g[origin_edge].labels.extend(represented_labels);

                    // Whether we need to add unnecessary bend points around the label dummy
                    // depends on the edge router. For orthogonal edge routing, they are not
                    // necessary. For splines, they may even be harmful. For polylines, they are
                    // necessary to keep the routes edges take close to their labels
                    let polyline = g[layered_graph].props.get(LayeredOptions::EDGE_ROUTING)
                        == EdgeRouting::Polyline;
                    long_edge_joiner::join_at(g, node, polyline);

                    // Remove the node
                    g[layer].nodes.remove(i);
                } else {
                    i += 1;
                }
            }
        }

        Ok(())
    }
}

/// `placeLabelsForHorizontalLayout(labels, labelPos, labelSpacing, labelSpace)`: stacked,
/// centred in the space.
fn place_labels_for_horizontal_layout(
    g: &mut LGraphArena,
    labels: &[LabelId],
    mut label_pos: KVector,
    label_spacing: f64,
    label_space: KVector,
) {
    for &label in labels {
        let size = g[label].size;
        g[label].pos.x = label_pos.x + (label_space.x - size.x) / 2.0;
        g[label].pos.y = label_pos.y;

        label_pos.y += size.y + label_spacing;
    }
}

/// `placeLabelsForVerticalLayout(labels, labelPos, labelSpacing, labelSpace, leftAligned,
/// layoutDirection)`: side by side.
fn place_labels_for_vertical_layout(
    g: &mut LGraphArena,
    labels: &[LabelId],
    mut label_pos: KVector,
    label_spacing: f64,
    label_space: KVector,
    left_aligned: bool,
    layout_direction: Direction,
) {
    // We may have to override the alignment if all labels here are inline labels
    let inline = labels
        .iter()
        .all(|&label| g[label].props.get(LayeredOptions::EDGE_LABELS_INLINE));

    // Due to the way layout directions work, we need to pay attention to the order in which we
    // place labels. While we can simply place them as they come for the DOWN direction, doing the
    // same for the UP direction will reverse the label order in the final result. Thus, in that
    // case we iterate over the reversed label list
    let effective_labels: Vec<LabelId> = if layout_direction == Direction::Up {
        labels.iter().rev().copied().collect()
    } else {
        labels.to_vec()
    };

    for label in effective_labels {
        let size = g[label].size;
        g[label].pos.x = label_pos.x;

        if inline {
            g[label].pos.y = label_pos.y + (label_space.y - size.y) / 2.0;
        } else if left_aligned {
            g[label].pos.y = label_pos.y;
        } else {
            g[label].pos.y = label_pos.y + label_space.y - size.y;
        }

        label_pos.x += size.x + label_spacing;
    }
}
