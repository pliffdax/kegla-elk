// Copyright (c) 2018, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// loops/routing/LabelPlacer.java. Changes: functions on the arena and the holder, whose loops and
// ports refer to each other by index (see self_loop_holder.rs); label management (manageLabels)
// is not ported: a label manager is never set from JSON, and a graph with one is an unsupported
// error here. The deferred northern and southern loops are lists of loop indices.

use crate::alg::layered::graph::LGraphArena;
use crate::alg::layered::intermediate::loops::self_hyper_loop_labels::Alignment;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolder;
use crate::alg::layered::intermediate::loops::self_loop_type::SelfLoopType;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::self_loop_ordering_strategy::SelfLoopOrderingStrategy;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::double;
use crate::java::util::sort;

/// `LabelPlacer`: decides on which side of the node and with which alignment each self hyper
/// loop's labels go, and the coordinate that follows from it along that side.
#[derive(Debug, Default)]
pub struct LabelPlacer;

impl LabelPlacer {
    /// `placeLabels(slHolder, labelManager, monitor)`; `has_label_manager` says whether the
    /// graph has a label manager.
    pub fn place_labels(
        &self,
        g: &mut LGraphArena,
        sl_holder: &mut SelfLoopHolder,
        has_label_manager: bool,
    ) -> Result<(), ElkError> {
        assign_side_and_alignment(g, sl_holder);

        for sl_loop in 0..sl_holder.sl_hyper_loops().len() {
            if sl_holder.sl_hyper_loops()[sl_loop].sl_labels().is_some() {
                if has_label_manager {
                    return Err(ElkError::unsupported(
                        "label management of self loop labels (LabelPlacer.manageLabels)",
                    ));
                }

                compute_coordinates(g, sl_holder, sl_loop);
            }
        }
        Ok(())
    }
}

/// `assignSideAndAlignment(slHolder)`.
fn assign_side_and_alignment(g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
    // Most loops are straightforward, but the one-sides northern and southern ones may not be. If
    // the loops are stacked, we can simply center their labels. If they are sequenced, we want to
    // go from the outer loops to the inner loops in pairs, and align their labels away from each
    // other. To do so, we need to collect all of them first.
    let mut northern_one_sided_sl_loops: Option<Vec<usize>> = None;
    let mut southern_one_sided_sl_loops: Option<Vec<usize>> = None;

    let ordering_strategy = g[sl_holder.l_node()]
        .props
        .get(LayeredOptions::EDGE_ROUTING_SELF_LOOP_ORDERING);
    if ordering_strategy == SelfLoopOrderingStrategy::Sequenced {
        northern_one_sided_sl_loops = Some(Vec::new());
        southern_one_sided_sl_loops = Some(Vec::new());
    }

    // Assign sides and alignments; how this works differs for the different kinds of labels
    for sl_loop in 0..sl_holder.sl_hyper_loops().len() {
        // If this loop doesn't have any labels, don't bother
        if sl_holder.sl_hyper_loops()[sl_loop].sl_labels().is_none() {
            continue;
        }

        // How we place labels largely depends on the self loop type
        match sl_holder.sl_hyper_loops()[sl_loop].self_loop_type() {
            Some(SelfLoopType::OneSide) => {
                let loop_side = sl_holder.sl_hyper_loops()[sl_loop]
                    .occupied_port_sides()
                    .iter()
                    .next()
                    .expect("java.util.NoSuchElementException");

                if ordering_strategy == SelfLoopOrderingStrategy::Sequenced
                    && (loop_side == PortSide::North)
                {
                    // Collect for deferred processing
                    northern_one_sided_sl_loops
                        .as_mut()
                        .expect("sequenced")
                        .push(sl_loop);
                } else if ordering_strategy == SelfLoopOrderingStrategy::Sequenced
                    && (loop_side == PortSide::South)
                {
                    // Collect for deferred processing
                    southern_one_sided_sl_loops
                        .as_mut()
                        .expect("sequenced")
                        .push(sl_loop);
                } else {
                    assign_one_sided_simple_side_and_alignment(g, sl_holder, sl_loop, loop_side);
                }
            }

            Some(SelfLoopType::TwoSidesCorner) => {
                assign_two_sides_corner_side_and_alignment(g, sl_holder, sl_loop);
            }

            Some(SelfLoopType::TwoSidesOpposing) | Some(SelfLoopType::ThreeSides) => {
                assign_two_sides_opposing_and_three_sides_side_and_alignment(g, sl_holder, sl_loop);
            }

            Some(SelfLoopType::FourSides) => {
                assign_four_sides_side_and_alignment(g, sl_holder, sl_loop);
            }

            None => {}
        }
    }

    // Process deferred loops
    if let Some(mut northern) = northern_one_sided_sl_loops {
        if !northern.is_empty() {
            assign_one_sided_sequenced_side_and_alignment(
                g,
                sl_holder,
                &mut northern,
                PortSide::North,
            );
        }

        let mut southern = southern_one_sided_sl_loops.expect("sequenced");
        if !southern.is_empty() {
            assign_one_sided_sequenced_side_and_alignment(
                g,
                sl_holder,
                &mut southern,
                PortSide::South,
            );
        }
    }
}

/// `label.setProperty(LayeredOptions.EDGE_LABELS_INLINE, null)` for each of the loop's labels:
/// the inline edge label property is not valid for the loop.
fn remove_inline_property(g: &mut LGraphArena, sl_holder: &SelfLoopHolder, sl_loop: usize) {
    let labels = sl_holder.sl_hyper_loops()[sl_loop]
        .sl_labels()
        .expect("labels")
        .l_labels()
        .to_vec();
    for label in labels {
        g[label]
            .props
            .set_opt(LayeredOptions::EDGE_LABELS_INLINE, None);
    }
}

/// `assignOneSidedSimpleSideAndAlignment(slLoop, loopSide)`: eastern and western loops align to
/// their topmost port, northern and southern ones are centred.
fn assign_one_sided_simple_side_and_alignment(
    g: &mut LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
    loop_side: PortSide,
) {
    // Remove inline edge label property since it is not valid in this case.
    remove_inline_property(g, sl_holder, sl_loop);

    // The alignment depends on the side. For eastern and western loops, we always align to the
    // topmost port. For northern or southern loops, we always center the label.
    match loop_side {
        PortSide::East | PortSide::West => {
            // The alignment will be relative to the topmost port (which must be either the
            // leftmost or the rightmost port)
            let loop_ = &sl_holder.sl_hyper_loops()[sl_loop];
            let ports = sl_holder.ports();
            let mut topmost_port = loop_.leftmost_port().expect("a leftmost port");
            let rightmost_port = loop_.rightmost_port().expect("a rightmost port");
            if g[ports[rightmost_port].l_port()].pos.y < g[ports[topmost_port].l_port()].pos.y {
                topmost_port = rightmost_port;
            }

            assign(
                sl_holder,
                sl_loop,
                loop_side,
                Alignment::Top,
                Some(topmost_port),
            );
        }

        PortSide::North | PortSide::South => {
            assign(sl_holder, sl_loop, loop_side, Alignment::Center, None);
        }

        PortSide::Undefined => {}
    }
}

/// `assignOneSidedSequencedSideAndAlignment(slLoops, portSide)`: from the outer loops to the
/// inner ones in pairs, labels aligned away from each other.
fn assign_one_sided_sequenced_side_and_alignment(
    g: &mut LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loops: &mut [usize],
    port_side: PortSide,
) {
    // Ensure sensible port IDs
    let mut id = 0;
    for l_port in g[sl_holder.l_node()].ports.clone() {
        g[l_port].id = id;
        id += 1;
    }

    // We start by sorting our list according to the ID of the leftmost port. For northern loops,
    // this ensures that the list is sorted from left to right. For southern ports, we need to sort
    // descendingly to have the leftmost port end up at list position 0
    {
        let loops = sl_holder.sl_hyper_loops();
        let ports = sl_holder.ports();
        let leftmost_id = |sl_loop: usize| {
            g[ports[loops[sl_loop].leftmost_port().expect("a leftmost port")].l_port()].id
        };
        if port_side == PortSide::North {
            sort(sl_loops, |&sl_loop1, &sl_loop2| {
                double::compare_int(leftmost_id(sl_loop1), leftmost_id(sl_loop2))
            });
        } else {
            sort(sl_loops, |&sl_loop1, &sl_loop2| {
                double::compare_int(leftmost_id(sl_loop2), leftmost_id(sl_loop1))
            });
        }
    }

    // Go from outside loops towards inside loops in pairs
    let mut left_sl_loop_idx: i32 = 0;
    let mut right_sl_loop_idx: i32 = sl_loops.len() as i32 - 1;

    while left_sl_loop_idx < right_sl_loop_idx {
        let left_sl_loop = sl_loops[left_sl_loop_idx as usize];
        let right_sl_loop = sl_loops[right_sl_loop_idx as usize];

        // If the loop is on the northern side, the leftmost port actually is left of the
        // rightmost port. It's flipped for the southern side
        let (left_loop_alignment_reference, right_loop_alignment_reference) = {
            let loops = sl_holder.sl_hyper_loops();
            let left = &loops[left_sl_loop];
            let right = &loops[right_sl_loop];
            if port_side == PortSide::North {
                (left.rightmost_port(), right.leftmost_port())
            } else {
                (left.leftmost_port(), right.rightmost_port())
            }
        };

        assign(
            sl_holder,
            left_sl_loop,
            port_side,
            Alignment::Right,
            left_loop_alignment_reference,
        );
        assign(
            sl_holder,
            right_sl_loop,
            port_side,
            Alignment::Left,
            right_loop_alignment_reference,
        );

        left_sl_loop_idx += 1;
        right_sl_loop_idx -= 1;
    }

    // There might be a single loop in the middle
    if left_sl_loop_idx == right_sl_loop_idx {
        assign(
            sl_holder,
            sl_loops[left_sl_loop_idx as usize],
            port_side,
            Alignment::Center,
            None,
        );
    }
}

/// `assignTwoSidesCornerSideAndAlignment(slLoop)`.
fn assign_two_sides_corner_side_and_alignment(
    g: &mut LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
) {
    // The side and alignment depends on where the leftmost and rightmost port is. If the leftmost
    // port is north, the loop goes towards the eastern side and we can left-align the label on
    // the nortern side. The other cases are similar.
    let (leftmost, rightmost) = {
        let loop_ = &sl_holder.sl_hyper_loops()[sl_loop];
        (
            loop_.leftmost_port().expect("a leftmost port"),
            loop_.rightmost_port().expect("a rightmost port"),
        )
    };
    let leftmost_port_side = g[sl_holder.ports()[leftmost].l_port()].side;
    let rightmost_port_side = g[sl_holder.ports()[rightmost].l_port()].side;

    // Remove inline edge label property since it is not valid in this case.
    remove_inline_property(g, sl_holder, sl_loop);

    if leftmost_port_side == PortSide::North {
        assign(
            sl_holder,
            sl_loop,
            PortSide::North,
            Alignment::Left,
            Some(leftmost),
        );
    } else if rightmost_port_side == PortSide::North {
        assign(
            sl_holder,
            sl_loop,
            PortSide::North,
            Alignment::Right,
            Some(rightmost),
        );
    } else if leftmost_port_side == PortSide::South {
        assign(
            sl_holder,
            sl_loop,
            PortSide::South,
            Alignment::Right,
            Some(leftmost),
        );
    } else if rightmost_port_side == PortSide::South {
        assign(
            sl_holder,
            sl_loop,
            PortSide::South,
            Alignment::Left,
            Some(rightmost),
        );
    }
}

/// `assignTwoSidesOpposingAndThreeSidesSideAndAlignment(slLoop)`: by the side the loop does not
/// occupy.
fn assign_two_sides_opposing_and_three_sides_side_and_alignment(
    g: &mut LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
) {
    // Where we place our labels depends on the port side not occupied by the self loop. If that
    // is the northern side, for example, the whole southern side is covered and we can center the
    // label there. If it's the western side, on the other hand, we will left-align the label on
    // the northern side.
    let loop_ = &sl_holder.sl_hyper_loops()[sl_loop];
    let occupied_sides = *loop_.occupied_port_sides();
    // Check whether the hyperloop has inline labels
    let mut has_inline_labels = false;
    for &label in loop_.sl_labels().expect("labels").l_labels() {
        if g[label].props.get(LayeredOptions::EDGE_LABELS_INLINE) {
            has_inline_labels = true;
            break;
        }
    }
    let leftmost = loop_.leftmost_port();
    let rightmost = loop_.rightmost_port();

    if !occupied_sides.contains(PortSide::North) {
        // This also works for inline edge labels since the label will be "in the middle".
        assign(sl_holder, sl_loop, PortSide::South, Alignment::Center, None);
    } else if !occupied_sides.contains(PortSide::South) {
        // This also works for inline edge labels since the label will be "in the middle".
        assign(sl_holder, sl_loop, PortSide::North, Alignment::Center, None);
    } else if !occupied_sides.contains(PortSide::West) {
        // If we have inline labels, we can center them on the eastern side. Otherwise, we
        // left-align them on the northern side, which is the default for edge labels.
        assign(
            sl_holder,
            sl_loop,
            if has_inline_labels {
                PortSide::East
            } else {
                PortSide::North
            },
            if has_inline_labels {
                Alignment::Center
            } else {
                Alignment::Left
            },
            if has_inline_labels { None } else { leftmost },
        );
    } else if !occupied_sides.contains(PortSide::East) {
        // If we have inline labels, we can center them on the western side. Otherwise, we
        // right-align them on the northern side, which is the default for edge labels.
        assign(
            sl_holder,
            sl_loop,
            if has_inline_labels {
                PortSide::West
            } else {
                PortSide::North
            },
            if has_inline_labels {
                Alignment::Center
            } else {
                Alignment::Right
            },
            if has_inline_labels { None } else { rightmost },
        );
    }
}

/// `assignFourSidesSideAndAlignment(slLoop)`: centred on the side the loop covers completely.
fn assign_four_sides_side_and_alignment(
    g: &mut LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
) {
    // There are basically just two cases that we need to distinguish: the loop covers the whole
    // northern side, or the loop covers the whole southern side. We always center its label on the
    // side that's completely covered. A side is not completely covered if either the leftmost or
    // the rightmost port is placed on that side, so that's easy to distinguish
    let leftmost = sl_holder.sl_hyper_loops()[sl_loop]
        .leftmost_port()
        .expect("a leftmost port");
    let leftmost_port_side = g[sl_holder.ports()[leftmost].l_port()].side;
    // (ELK reads the leftmost port here too)
    let rightmost_port_side = g[sl_holder.ports()[leftmost].l_port()].side;

    // Remove inline edge label property since it is not valid in this case.
    remove_inline_property(g, sl_holder, sl_loop);

    if leftmost_port_side == PortSide::North || rightmost_port_side == PortSide::North {
        assign(sl_holder, sl_loop, PortSide::South, Alignment::Center, None);
    } else {
        assign(sl_holder, sl_loop, PortSide::North, Alignment::Center, None);
    }
}

/// `assignSideAndAlignment(slLoop, side, alignment, alignmentReference)`.
fn assign(
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
    side: PortSide,
    alignment: Alignment,
    alignment_reference: Option<usize>,
) {
    let sl_labels = sl_holder.sl_hyper_loops_mut()[sl_loop]
        .sl_labels_mut()
        .expect("labels");
    sl_labels.set_side(side);
    sl_labels.set_alignment(alignment);
    sl_labels.set_alignment_reference_sl_port(alignment_reference);
}

/// `computeCoordinates(slLoop)`: the coordinate along the label's side.
fn compute_coordinates(g: &LGraphArena, sl_holder: &mut SelfLoopHolder, sl_loop: usize) {
    // The coordinates really only depend on the alignment since LEFT, CENTER and RIGHT are
    // specific to the north and south sides while TOP is specific to the east and west sides
    let node_size_x = g[sl_holder.l_node()].size.x;
    let (loops, ports) = sl_holder.sl_hyper_loops_and_ports_mut();
    let sl_labels = loops[sl_loop].sl_labels_mut().expect("labels");

    let align_ref = sl_labels
        .alignment_reference_sl_port()
        .map(|p| ports[p].l_port());
    let size = sl_labels.size();

    match sl_labels.alignment() {
        Some(Alignment::Center) => {
            sl_labels.position_mut().x = (node_size_x - size.x) / 2.0;
        }

        Some(Alignment::Left) => {
            let p = align_ref.expect("an alignment reference");
            sl_labels.position_mut().x = g[p].pos.x + g[p].anchor.x;
        }

        Some(Alignment::Right) => {
            let p = align_ref.expect("an alignment reference");
            sl_labels.position_mut().x = g[p].pos.x + g[p].anchor.x - size.x;
        }

        Some(Alignment::Top) => {
            let p = align_ref.expect("an alignment reference");
            sl_labels.position_mut().y = g[p].pos.y + g[p].anchor.y;
        }

        None => {}
    }
}
