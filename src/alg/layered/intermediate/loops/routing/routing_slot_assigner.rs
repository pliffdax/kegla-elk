// Copyright (c) 2019, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// loops/routing/RoutingSlotAssigner.java. Changes: functions on the arena and the holder, whose
// loops and ports refer to each other by index (see self_loop_holder.rs); the segments live in
// their own arena (HyperEdgeSegments). The HashMaps from each loop to its segment and to its
// activity over the ports are only read by key: they are vectors by loop index, and each loop's
// identity hash is drawn where Java puts it into them. The LinkedList of sinks is a VecDeque.

use std::collections::VecDeque;

use crate::alg::layered::graph::LGraphArena;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolder;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::p5edges::orthogonal::hyper_edge_segment::{HyperEdgeSegments, SegmentId};
use crate::alg::layered::p5edges::orthogonal::hyper_edge_segment_dependency;
use crate::alg::layered::p5edges::orthogonal::orthogonal_routing_generator;
use crate::core::options::port_side::PortSide;
use crate::java::lang::double;
use crate::java::lang::math;
use crate::java::util::{sort, HashSet};

/// `RoutingSlotAssigner`: assigns each self hyper loop a routing slot on each side it spans,
/// keeping crossings between loops low (the orthogonal router's ordering of vertical segments).
#[derive(Debug, Default)]
pub struct RoutingSlotAssigner {
    /// `hyperEdgeSegments`, and the arena of their dependencies.
    hyper_edge_segments: HyperEdgeSegments,
    /// The segments in creation order (the list `hyperEdgeSegments`).
    segment_list: Vec<SegmentId>,
    /// `slLoopToSegmentMap`, by loop index.
    sl_loop_to_segment_map: Vec<SegmentId>,
    /// `slLoopActivityOverPorts`, by loop index.
    sl_loop_activity_over_ports: Vec<Vec<bool>>,
}

impl RoutingSlotAssigner {
    /// `assignRoutingSlots(slHolder)`.
    pub fn assign_routing_slots(&mut self, g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
        // To be able to check whether labels potentially overlap, we build an overlap matrix to be
        // passed to subsequent phases of the crossing graph
        let label_crossing_matrix = compute_label_crossing_matrix(sl_holder);

        // We're using the orthogonal edge router's cycle breaker for this, so create the crossing
        // graph for our loops
        self.create_crossing_graph(g, sl_holder, &label_crossing_matrix);
        let graph = g.node_graph(sl_holder.l_node()).expect("a node in a graph");
        let random = g[graph]
            .props
            .get_opt(InternalProperties::RANDOM)
            .expect("the graph's random generator");
        orthogonal_routing_generator::break_non_critical_cycles(
            &mut self.hyper_edge_segments,
            &self.segment_list,
            &mut random.borrow_mut(),
        );

        // Assign routing slots based on the graph
        self.do_assign_routing_slots(g, sl_holder, &label_crossing_matrix);

        // Cleanup
        self.hyper_edge_segments = HyperEdgeSegments::default();
        self.segment_list = Vec::new();
        self.sl_loop_to_segment_map = Vec::new();
        self.sl_loop_activity_over_ports = Vec::new();
    }

    /// `createCrossingGraph(slHolder, labelCrossingMatrix)`: one segment per loop, with
    /// dependencies between every pair of loops.
    fn create_crossing_graph(
        &mut self,
        g: &LGraphArena,
        sl_holder: &SelfLoopHolder,
        label_crossing_matrix: &[Vec<bool>],
    ) {
        let sl_loops = sl_holder.sl_hyper_loops();

        // Create an edge segment for each loop
        self.hyper_edge_segments = HyperEdgeSegments::default();
        self.segment_list = Vec::with_capacity(sl_loops.len());
        self.sl_loop_to_segment_map = Vec::with_capacity(sl_loops.len());

        for sl_loop in sl_loops {
            let segment = self.hyper_edge_segments.new_segment();
            self.segment_list.push(segment);
            // slLoopToSegmentMap.put(slLoop, segment)
            sl_loop.hash.get(&g.hashes);
            self.sl_loop_to_segment_map.push(segment);
        }

        // To be able to quickly count crossings later, we remember for each loop whether it's
        // active at a given port ID or not
        self.sl_loop_activity_over_ports = Vec::with_capacity(sl_loops.len());
        self.compute_loop_activity(g, sl_holder);

        // For each pair of hyper loops, determine the crossings for one segment routed above the
        // other and vice versa. Note that this will create dependencies between all pairs of self
        // loops, even if they don't share ports. This is intentional. It assigns unique routing
        // slots to each segment, which ensures that there won't be any collisions on sides
        // without ports. The routing space will be compacted at a later step.
        let count = sl_loops.len() as i32;
        let mut first_idx = 0;
        while first_idx < count - 1 {
            let mut second_idx = first_idx + 1;
            while second_idx < count {
                self.create_dependencies(
                    g,
                    sl_holder,
                    first_idx as usize,
                    second_idx as usize,
                    label_crossing_matrix,
                );
                second_idx += 1;
            }
            first_idx += 1;
        }
    }

    /// `computeLoopActivity(slHolder)`: for each loop, whether it runs along each port.
    fn compute_loop_activity(&mut self, g: &LGraphArena, sl_holder: &SelfLoopHolder) {
        let l_ports_len = g[sl_holder.l_node()].ports.len() as i32;
        let ports = sl_holder.ports();

        for sl_loop in sl_holder.sl_hyper_loops() {
            let mut loop_activity = vec![false; l_ports_len as usize];

            // Run from the loop's start port to the end port, possibly wrapping around, and set
            // everything to true along the way
            let mut l_port_idx =
                g[ports[sl_loop.leftmost_port().expect("a leftmost port")].l_port()].id - 1;
            let l_port_target_idx =
                g[ports[sl_loop.rightmost_port().expect("a rightmost port")].l_port()].id;

            while l_port_idx != l_port_target_idx {
                l_port_idx = (l_port_idx + 1) % l_ports_len;
                loop_activity[l_port_idx as usize] = true;
            }

            // slLoopActivityOverPorts.put(slLoop, loopActivity)
            sl_loop.hash.get(&g.hashes);
            self.sl_loop_activity_over_ports.push(loop_activity);
        }
    }

    /// `createDependencies(slLoop1, slLoop2, labelCrossingMatrix)`.
    fn create_dependencies(
        &mut self,
        g: &LGraphArena,
        sl_holder: &SelfLoopHolder,
        sl_loop1: usize,
        sl_loop2: usize,
        label_crossing_matrix: &[Vec<bool>],
    ) {
        // Count the numbers of crossings that would ensue if placing to first segment above the
        // second segment and vice versa
        let first_above_second_crossings = self.count_crossings(g, sl_holder, sl_loop1, sl_loop2);
        let second_above_first_crossings = self.count_crossings(g, sl_holder, sl_loop2, sl_loop1);

        // Create dependencies
        let segment1 = self.sl_loop_to_segment_map[sl_loop1];
        let segment2 = self.sl_loop_to_segment_map[sl_loop2];
        let segments = &mut self.hyper_edge_segments;

        if first_above_second_crossings < second_above_first_crossings {
            // The first loop should be above the second loop
            hyper_edge_segment_dependency::create_and_add_regular(
                segments,
                segment1,
                segment2,
                second_above_first_crossings - first_above_second_crossings,
            );
        } else if second_above_first_crossings < first_above_second_crossings {
            // The second loop should be above the first loop
            hyper_edge_segment_dependency::create_and_add_regular(
                segments,
                segment2,
                segment1,
                first_above_second_crossings - second_above_first_crossings,
            );
        } else if first_above_second_crossings != 0
            || loop_labels_overlap(sl_holder, sl_loop1, sl_loop2, label_crossing_matrix)
        {
            // Either both orders cause the same number of crossings (and at least one), or the
            // labels of the two loops overlap and the loops must thus be forced onto different
            // slots
            hyper_edge_segment_dependency::create_and_add_regular(segments, segment1, segment2, 0);
            hyper_edge_segment_dependency::create_and_add_regular(segments, segment2, segment1, 0);
        }
    }

    /// `countCrossings(slUpperLoop, slLowerLoop)`: the upper loop's ports where the lower loop is
    /// active.
    fn count_crossings(
        &self,
        g: &LGraphArena,
        sl_holder: &SelfLoopHolder,
        sl_upper_loop: usize,
        sl_lower_loop: usize,
    ) -> i32 {
        let lower_loop_activity = &self.sl_loop_activity_over_ports[sl_lower_loop];
        let mut crossings = 0;

        for &sl_port in sl_holder.sl_hyper_loops()[sl_upper_loop].sl_ports() {
            if lower_loop_activity[g[sl_holder.ports()[sl_port].l_port()].id as usize] {
                crossings += 1;
            }
        }

        crossings
    }

    /// `doAssignRoutingSlots(slHolder, labelCrossingMatrix)`.
    fn do_assign_routing_slots(
        &mut self,
        g: &LGraphArena,
        sl_holder: &mut SelfLoopHolder,
        label_crossing_matrix: &[Vec<bool>],
    ) {
        // We first compute raw slots
        self.assign_raw_routing_slots_to_segments();

        // We assign raw routing slots, but try to compact the routing slot assignment afterwards
        // (this might not actually be necessary)
        self.assign_raw_routing_slots_to_loops(sl_holder);
        self.shift_towards_node(g, sl_holder, label_crossing_matrix);
    }

    /// `assignRawRoutingSlotsToSegments()`: slots as if the four sides were one.
    fn assign_raw_routing_slots_to_segments(&mut self) {
        let segments = &mut self.hyper_edge_segments;
        let mut sinks: VecDeque<SegmentId> = VecDeque::new();

        // Fill our queue of sinks, which will ultimately end up being routed nearest to the node.
        // While we go through these, we also reset the in- and out weights to the number of
        // incoming and outgoing dependencies
        for &segment in &self.segment_list {
            let s = &mut segments[segment];
            s.set_in_weight(s.incoming_segment_dependencies().len() as i32);
            s.set_out_weight(s.outgoing_segment_dependencies().len() as i32);

            if s.out_weight() == 0 {
                s.set_routing_slot(0);
                sinks.push_back(segment);
            }
        }

        // Assign raw routing slots!
        while let Some(segment) = sinks.pop_front() {
            let next_routing_slot = segments[segment].routing_slot() + 1;

            for in_dependency in segments[segment].incoming_segment_dependencies().to_vec() {
                let source_segment = segments[in_dependency].source().expect("a source");
                let s = &mut segments[source_segment];
                s.set_routing_slot(math::max_int(s.routing_slot(), next_routing_slot));

                s.set_out_weight(s.out_weight() - 1);
                if s.out_weight() == 0 {
                    sinks.push_back(source_segment);
                }
            }
        }
    }

    /// `assignRawRoutingSlotsToLoops(slHolder)`: each loop's raw slot on every side it occupies.
    fn assign_raw_routing_slots_to_loops(&self, sl_holder: &mut SelfLoopHolder) {
        for sl_loop in 0..sl_holder.sl_hyper_loops().len() {
            let slot =
                self.hyper_edge_segments[self.sl_loop_to_segment_map[sl_loop]].routing_slot();
            let sides: Vec<PortSide> = sl_holder.sl_hyper_loops()[sl_loop]
                .occupied_port_sides()
                .iter()
                .collect();
            for port_side in sides {
                sl_holder.set_routing_slot(sl_loop, port_side, slot);
            }
        }
    }

    /// `shiftTowardsNode(slHolder, labelCrossingMatrix)`: moves the loops towards the node on each
    /// side to avoid empty routing slots.
    fn shift_towards_node(
        &self,
        g: &LGraphArena,
        sl_holder: &mut SelfLoopHolder,
        label_crossing_matrix: &[Vec<bool>],
    ) {
        // For each port, this array specifies the next routing slot we can assign a self loop on
        // that side to
        let mut next_free_routing_slot_at_port = vec![0; g[sl_holder.l_node()].ports.len()];

        for side in [
            PortSide::North,
            PortSide::East,
            PortSide::South,
            PortSide::West,
        ] {
            self.shift_towards_node_on_side(
                g,
                sl_holder,
                side,
                &mut next_free_routing_slot_at_port,
                label_crossing_matrix,
            );
        }
    }

    /// `shiftTowardsNodeOnSide(slHolder, side, nextFreeRoutingSlotAtPort, labelCrossingMatrix)`.
    fn shift_towards_node_on_side(
        &self,
        g: &LGraphArena,
        sl_holder: &mut SelfLoopHolder,
        side: PortSide,
        next_free_routing_slot_at_port: &mut [i32],
        label_crossing_matrix: &[Vec<bool>],
    ) {
        // We will iterate over the self loops that occupy that port side, sorted ascendingly by
        // routing slot
        let mut sl_loops: Vec<usize> = (0..sl_holder.sl_hyper_loops().len())
            .filter(|&sl_loop| {
                sl_holder.sl_hyper_loops()[sl_loop]
                    .occupied_port_sides()
                    .contains(side)
            })
            .collect();
        {
            let loops = sl_holder.sl_hyper_loops();
            sort(&mut sl_loops, |&sl1, &sl2| {
                double::compare_int(loops[sl1].routing_slot(side), loops[sl2].routing_slot(side))
            });
        }

        // Find the indices of the first and last regular port on the port side
        let mut min_l_port_index = i32::MAX;
        let mut max_l_port_index = i32::MIN;
        for &l_port in &g[sl_holder.l_node()].ports {
            if g[l_port].side == side {
                min_l_port_index = math::min_int(min_l_port_index, g[l_port].id);
                max_l_port_index = math::max_int(max_l_port_index, g[l_port].id);
            }
        }

        if min_l_port_index == i32::MAX {
            // There are no ports on this side, so we simply assign the loops to consecutive slots
            // starting with 0. We won't cause label overlaps.
            for (i, &sl_loop) in sl_loops.iter().enumerate() {
                sl_holder.set_routing_slot(sl_loop, side, i as i32);
            }
        } else {
            let mut slot_assigned_to_label = vec![-1; label_crossing_matrix.len()];

            // There are ports on this side. Find the lowest free slot across all ports our loop
            // spans, and ensure that no label our loop label conflicts with is assigned to that
            // slot
            for &sl_loop in &sl_loops {
                let active_at_port = &self.sl_loop_activity_over_ports[sl_loop];
                let mut lowest_available_slot = 0;

                for port_index in min_l_port_index..=max_l_port_index {
                    if active_at_port[port_index as usize] {
                        lowest_available_slot = math::max_int(
                            lowest_available_slot,
                            next_free_routing_slot_at_port[port_index as usize],
                        );
                    }
                }

                // If we have a label, it could be that we are in conflict with another label
                // placed at the lowest available slot. There might also be labels at higher
                // slots. We thus need to assemble all slots occupied by conflicting labels that
                // have already been assigned to one and find the first conflict-free slot
                let label_id = sl_holder.sl_hyper_loops()[sl_loop]
                    .sl_labels()
                    .map(|l| l.id);
                if let Some(our_label_idx) = label_id {
                    let mut slots_with_label_conflicts: HashSet<i32> = HashSet::new();

                    for (other_label_idx, &slot) in slot_assigned_to_label.iter().enumerate() {
                        if label_crossing_matrix[our_label_idx as usize][other_label_idx] {
                            slots_with_label_conflicts.insert(slot);
                        }
                    }

                    // Find the first slot (starting with out lowest available) that does not
                    // appear in the set
                    while slots_with_label_conflicts.contains(&lowest_available_slot) {
                        lowest_available_slot += 1;
                    }
                }

                // Assign the loop to that routing slot and update out routing slot array
                sl_holder.set_routing_slot(sl_loop, side, lowest_available_slot);
                for port_index in min_l_port_index..=max_l_port_index {
                    if active_at_port[port_index as usize] {
                        next_free_routing_slot_at_port[port_index as usize] =
                            lowest_available_slot + 1;
                    }
                }

                // If we have a label, update the label's routing slot
                if let Some(our_label_idx) = label_id {
                    slot_assigned_to_label[our_label_idx as usize] = lowest_available_slot;
                }
            }
        }
    }
}

/// `computeLabelCrossingMatrix(slHolder)`: whether the labels with the corresponding ids
/// overlap; gives the labels their ids first.
fn compute_label_crossing_matrix(sl_holder: &mut SelfLoopHolder) -> Vec<Vec<bool>> {
    // We need to start by giving the labels proper IDs
    let mut label_id = 0;
    for sl_loop in sl_holder.sl_hyper_loops_mut() {
        if let Some(labels) = sl_loop.sl_labels_mut() {
            labels.id = label_id;
            label_id += 1;
        }
    }

    let mut crossing_matrix = vec![vec![false; label_id as usize]; label_id as usize];

    // Now check for each pair of labels whether or not they overlap
    let sl_loops = sl_holder.sl_hyper_loops();
    for sl1_idx in 0..sl_loops.len() {
        if let Some(labels1) = sl_loops[sl1_idx].sl_labels() {
            for sl2_idx in (sl1_idx + 1)..sl_loops.len() {
                if let Some(labels2) = sl_loops[sl2_idx].sl_labels() {
                    let overlap = labels_overlap(sl_holder, sl1_idx, sl2_idx);

                    crossing_matrix[labels1.id as usize][labels2.id as usize] = overlap;
                    crossing_matrix[labels2.id as usize][labels1.id as usize] = overlap;
                }
            }
        }
    }

    crossing_matrix
}

/// `labelsOverlap(slLoop1, slLoop2)`: whether the two loops' labels would overlap in one slot.
fn labels_overlap(sl_holder: &SelfLoopHolder, sl_loop1: usize, sl_loop2: usize) -> bool {
    let loops = sl_holder.sl_hyper_loops();
    let (Some(sl_labels1), Some(sl_labels2)) =
        (loops[sl_loop1].sl_labels(), loops[sl_loop2].sl_labels())
    else {
        // There won't be overlaps unless both loops have labels
        return false;
    };

    // The labels must be assigned to the same side, and that side (currently) needs to be either
    // north or south
    if sl_labels1.side() != sl_labels2.side()
        || sl_labels1.side() == Some(PortSide::East)
        || sl_labels1.side() == Some(PortSide::West)
    {
        return false;
    }

    // Check if the labels overlap horizontally (remember that at this point, horizontal
    // coordinates of north and south labels have been set by the label placer)
    let start1 = sl_labels1.position().x;
    let end1 = start1 + sl_labels1.size().x;
    let start2 = sl_labels2.position().x;
    let end2 = start2 + sl_labels2.size().x;

    start1 <= end2 && end1 >= start2
}

/// `labelsOverlap(slLoop1, slLoop2, labelCrossingMatrix)`: from the matrix.
fn loop_labels_overlap(
    sl_holder: &SelfLoopHolder,
    sl_loop1: usize,
    sl_loop2: usize,
    label_crossing_matrix: &[Vec<bool>],
) -> bool {
    let loops = sl_holder.sl_hyper_loops();
    match (loops[sl_loop1].sl_labels(), loops[sl_loop2].sl_labels()) {
        (Some(l1), Some(l2)) => label_crossing_matrix[l1.id as usize][l2.id as usize],
        _ => false,
    }
}
