// Copyright (c) 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// loops/routing/RoutingDirector.java. Changes: functions on the arena and the holder, whose
// loops and ports refer to each other by index (see self_loop_holder.rs); Stream.min and
// Stream.max with the comparator keep the first of equal elements, as BinaryOperator.minBy and
// maxBy do.

use crate::alg::layered::graph::{LGraphArena, PortId};
use crate::alg::layered::intermediate::loops::ordering::port_restorer;
use crate::alg::layered::intermediate::loops::self_hyper_loop::SelfHyperLoop;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolder;
use crate::alg::layered::intermediate::loops::self_loop_port::SelfLoopPort;
use crate::alg::layered::intermediate::loops::self_loop_type::SelfLoopType;
use crate::core::options::port_side::PortSide;
use crate::java::lang::double;
use crate::java::util::{sort, JavaEnum};

/// The penalty an edge incurs for passing a port without any connections.
const UNCONNECTED_PORT_PENALTY: i32 = 1;
/// The penalty an edge incurs for passing a port with connections.
const CONNECTED_PORT_PENALTY: i32 = 3;

/// `COMPARE_BY_ID`: self loop ports by the ids of their ports.
fn compare_by_id(g: &LGraphArena, ports: &[SelfLoopPort], sl_port1: usize, sl_port2: usize) -> i32 {
    double::compare_int(
        g[ports[sl_port1].l_port()].id,
        g[ports[sl_port2].l_port()].id,
    )
}

/// `RoutingDirector`: decides each hyper loop's leftmost and rightmost port, which decides how
/// the loop runs around the node.
#[derive(Debug, Default)]
pub struct RoutingDirector {
    /// `portPenalties`: accumulated penalties by port id, computed on demand.
    port_penalties: Option<Vec<i32>>,
}

impl RoutingDirector {
    /// `determineLoopRoutes(slHolder)`.
    pub fn determine_loop_routes(&mut self, g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
        // Start by giving IDs to all ports according to their order in the port list
        let l_node = sl_holder.l_node();
        assign_port_ids(g, &g[l_node].ports.clone());
        sort_hyper_loop_port_lists(g, sl_holder);

        // Now assign stuff! Preferrably, assign leftmost and rightmost ports...
        let loop_count = sl_holder.sl_hyper_loops().len();
        for sl_loop in 0..loop_count {
            let self_loop_type = sl_holder.sl_hyper_loops()[sl_loop].self_loop_type();
            match self_loop_type {
                Some(SelfLoopType::OneSide) => {
                    determine_one_side_loop_routes(g, sl_holder, sl_loop);
                }
                Some(SelfLoopType::TwoSidesCorner) => {
                    determine_two_side_corner_loop_routes(g, sl_holder, sl_loop);
                }
                Some(SelfLoopType::TwoSidesOpposing) => {
                    self.determine_two_side_opposing_loop_routes(g, sl_holder, sl_loop);
                }
                Some(SelfLoopType::ThreeSides) => {
                    determine_three_side_loop_routes(g, sl_holder, sl_loop);
                }
                Some(SelfLoopType::FourSides) => {
                    self.determine_four_side_loop_routes(g, sl_holder, sl_loop);
                }
                None => {}
            }

            // Setup the loop's set of occupied port sides
            compute_occupied_port_sides(g, sl_holder, sl_loop);
        }

        self.port_penalties = None;
    }

    /// `determineTwoSideOpposingLoopRoutes(slLoop)`: the cheaper of the two ways around.
    fn determine_two_side_opposing_loop_routes(
        &mut self,
        g: &LGraphArena,
        sl_holder: &mut SelfLoopHolder,
        sl_loop: usize,
    ) {
        let (
            option1_leftmost_port,
            option1_rightmost_port,
            option2_leftmost_port,
            option2_rightmost_port,
        ) = {
            let loop_ = &sl_holder.sl_hyper_loops()[sl_loop];
            let sides = loop_.sl_port_sides();
            let ports = sl_holder.ports();
            (
                lowest_port_on_side(g, ports, loop_, sides[0]),
                highest_port_on_side(g, ports, loop_, sides[1]),
                lowest_port_on_side(g, ports, loop_, sides[1]),
                highest_port_on_side(g, ports, loop_, sides[0]),
            )
        };

        // We basically play through both possible options and use the one which has a lower
        // penalty
        let option1_penalty =
            self.compute_edge_penalty(g, sl_holder, option1_leftmost_port, option1_rightmost_port);
        let option2_penalty =
            self.compute_edge_penalty(g, sl_holder, option2_leftmost_port, option2_rightmost_port);

        let loop_ = &mut sl_holder.sl_hyper_loops_mut()[sl_loop];
        if option1_penalty <= option2_penalty {
            loop_.set_leftmost_port(option1_leftmost_port);
            loop_.set_rightmost_port(option1_rightmost_port);
        } else {
            loop_.set_leftmost_port(option2_leftmost_port);
            loop_.set_rightmost_port(option2_rightmost_port);
        }
    }

    /// `determineFourSideLoopRoutes(slLoop)`: splits the loop between the adjacent pair of ports
    /// with the highest penalty.
    fn determine_four_side_loop_routes(
        &mut self,
        g: &LGraphArena,
        sl_holder: &mut SelfLoopHolder,
        sl_loop: usize,
    ) {
        // The self loop ports are sorted by ID
        let sorted_sl_ports: Vec<usize> = sl_holder.sl_hyper_loops()[sl_loop].sl_ports().to_vec();

        // Go through each pair of adjacent ports and find the one which incurs the highest penalty
        // if we drew an edge between them. That's the pair we want to split the loop at. We start
        // with the uppermost port on the western side and the leftmost on the northern side and
        // then compare successive pairs against those two
        let mut worst_left_port = sorted_sl_ports[sorted_sl_ports.len() - 1];
        let mut worst_right_port = sorted_sl_ports[0];
        let mut worst_penalty =
            self.compute_edge_penalty(g, sl_holder, worst_left_port, worst_right_port);

        for right_port_index in 1..sorted_sl_ports.len() {
            let curr_left_port = sorted_sl_ports[right_port_index - 1];
            let curr_right_port = sorted_sl_ports[right_port_index];
            let curr_penalty =
                self.compute_edge_penalty(g, sl_holder, curr_left_port, curr_right_port);

            if curr_penalty > worst_penalty {
                worst_left_port = curr_left_port;
                worst_right_port = curr_right_port;
                worst_penalty = curr_penalty;
            }
        }

        // Since we _don't_ want to draw the self loop between the left and right ports, we switch
        // them here
        let loop_ = &mut sl_holder.sl_hyper_loops_mut()[sl_loop];
        loop_.set_leftmost_port(worst_right_port);
        loop_.set_rightmost_port(worst_left_port);
    }

    /// `computeEdgePenalty(slHolder, leftmostPort, rightmostPort)`: the penalty of an edge
    /// running clockwise from the leftmost to the rightmost port.
    fn compute_edge_penalty(
        &mut self,
        g: &LGraphArena,
        sl_holder: &SelfLoopHolder,
        leftmost_port: usize,
        rightmost_port: usize,
    ) -> i32 {
        // Compute penalties on demand
        if self.port_penalties.is_none() {
            self.compute_penalties(g, sl_holder);
        }
        let port_penalties = self.port_penalties.as_ref().expect("penalties computed");

        let port_count = g[sl_holder.l_node()].ports.len() as i32;

        let leftmost_port_id = g[sl_holder.ports()[leftmost_port].l_port()].id;
        let rightmost_port_id = g[sl_holder.ports()[rightmost_port].l_port()].id;
        let mut left_of_rightmost_port_id = rightmost_port_id - 1;

        // We can have two cases here: either, leftmostPortId < rightmostPortId. Then
        // leftOfRightmostPortId will be > 0 and we're happy. If leftmostPortId > rightmostPortId,
        // it can happen that rightmostPortId == 0. Then we need to adjust leftOfRightmostPortId
        // to be a valid index
        if left_of_rightmost_port_id < 0 {
            left_of_rightmost_port_id = port_count - 1;
        }

        if leftmost_port_id <= left_of_rightmost_port_id {
            // This can be computed directly
            port_penalties[left_of_rightmost_port_id as usize]
                - port_penalties[leftmost_port_id as usize]
        } else {
            // Our edge from the leftmost to the rightmost port would pass the top left corner,
            // where indices reset to zero. We need to split the result into a sum of partial
            // results (from left to corner, from corner to right)
            port_penalties[(port_count - 1) as usize] - port_penalties[leftmost_port_id as usize]
                + port_penalties[left_of_rightmost_port_id as usize]
        }
    }

    /// `computePenalties(slHolder)`: accumulated port penalties, connected ports costing more.
    fn compute_penalties(&mut self, g: &LGraphArena, sl_holder: &SelfLoopHolder) {
        // Simply iterate over the ports and add to the penalty sum
        let ports = &g[sl_holder.l_node()].ports;
        let mut port_penalties = vec![0; ports.len()];
        let mut penalty_sum = 0;

        for (i, &curr_port) in ports.iter().enumerate() {
            if g[curr_port].incoming_edges.is_empty() && g[curr_port].outgoing_edges.is_empty() {
                penalty_sum += UNCONNECTED_PORT_PENALTY;
            } else {
                penalty_sum += CONNECTED_PORT_PENALTY;
            }

            port_penalties[i] = penalty_sum;
        }
        self.port_penalties = Some(port_penalties);
    }
}

/// `assignPortIds(lPorts)`.
fn assign_port_ids(g: &mut LGraphArena, l_ports: &[PortId]) {
    for (i, &port) in l_ports.iter().enumerate() {
        g[port].id = i as i32;
    }
}

/// `sortHyperLoopPortLists(slHolder)`: each loop's ports by id.
fn sort_hyper_loop_port_lists(g: &LGraphArena, sl_holder: &mut SelfLoopHolder) {
    let (loops, ports) = sl_holder.sl_hyper_loops_and_ports_mut();
    for sl_loop in loops.iter_mut() {
        sort(sl_loop.sl_ports_mut(), |&a, &b| {
            compare_by_id(g, ports, a, b)
        });
    }
}

/// `computeOccupiedPortSides(slLoop)`: the sides from the leftmost port's clockwise to the
/// rightmost port's.
fn compute_occupied_port_sides(g: &LGraphArena, sl_holder: &mut SelfLoopHolder, sl_loop: usize) {
    let (loops, ports) = sl_holder.sl_hyper_loops_and_ports_mut();
    let loop_ = &mut loops[sl_loop];
    let mut curr_port_side =
        g[ports[loop_.leftmost_port().expect("a leftmost port")].l_port()].side;
    let target_side = g[ports[loop_.rightmost_port().expect("a rightmost port")].l_port()].side;

    while curr_port_side != target_side {
        loop_.occupied_port_sides_mut().add(curr_port_side);
        curr_port_side = curr_port_side.right();
    }

    loop_.occupied_port_sides_mut().add(curr_port_side);
}

/// `determineOneSideLoopRoutes(slLoop)`: within the loop's one side.
fn determine_one_side_loop_routes(g: &LGraphArena, sl_holder: &mut SelfLoopHolder, sl_loop: usize) {
    let side = {
        let loop_ = &sl_holder.sl_hyper_loops()[sl_loop];
        g[sl_holder.ports()[loop_.sl_ports()[0]].l_port()].side
    };
    assign_leftmost_rightmost_ports(g, sl_holder, sl_loop, side, side);
}

/// `determineTwoSideCornerLoopRoutes(slLoop)`: around the one corner.
fn determine_two_side_corner_loop_routes(
    g: &LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
) {
    let sides =
        port_restorer::sorted_two_side_loop_port_sides(&sl_holder.sl_hyper_loops()[sl_loop]);
    assign_leftmost_rightmost_ports(g, sl_holder, sl_loop, sides[0], sides[1]);
}

/// `determineThreeSideLoopRoutes(slLoop)`: the one way around.
fn determine_three_side_loop_routes(
    g: &LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
) {
    // Determine the leftmost and rightmost of the three port sides (we cannot simply sort the
    // port sides since loops can span the WEST-NORTH corner)
    let (leftmost_side, rightmost_side) =
        match compute_missing_port_side(&sl_holder.sl_hyper_loops()[sl_loop]) {
            Some(PortSide::North) => (PortSide::East, PortSide::West),
            Some(PortSide::East) => (PortSide::South, PortSide::North),
            Some(PortSide::South) => (PortSide::West, PortSide::East),
            Some(PortSide::West) => (PortSide::North, PortSide::South),
            _ => unreachable!("a three-side loop misses one side"),
        };

    assign_leftmost_rightmost_ports(g, sl_holder, sl_loop, leftmost_side, rightmost_side);
}

/// `computeMissingPortSide(slLoop)`.
fn compute_missing_port_side(sl_loop: &SelfHyperLoop) -> Option<PortSide> {
    let sides = sl_loop.sl_port_sides();

    for &side in PortSide::VALUES {
        if side != PortSide::Undefined && !sides.contains(&side) {
            return Some(side);
        }
    }

    // This cannot happen
    None
}

/// `assignLeftmostRightmostPorts(slLoop, leftmostSide, rightmostSide)`: the lowest-id port on
/// the leftmost side and the highest-id port on the rightmost side.
fn assign_leftmost_rightmost_ports(
    g: &LGraphArena,
    sl_holder: &mut SelfLoopHolder,
    sl_loop: usize,
    leftmost_side: PortSide,
    rightmost_side: PortSide,
) {
    let (leftmost, rightmost) = {
        let loop_ = &sl_holder.sl_hyper_loops()[sl_loop];
        let ports = sl_holder.ports();
        (
            lowest_port_on_side(g, ports, loop_, leftmost_side),
            highest_port_on_side(g, ports, loop_, rightmost_side),
        )
    };
    let loop_ = &mut sl_holder.sl_hyper_loops_mut()[sl_loop];
    loop_.set_leftmost_port(leftmost);
    loop_.set_rightmost_port(rightmost);
}

/// `lowestPortOnSide(slLoop, side)`: `stream().min(COMPARE_BY_ID).get()`.
fn lowest_port_on_side(
    g: &LGraphArena,
    ports: &[SelfLoopPort],
    sl_loop: &SelfHyperLoop,
    side: PortSide,
) -> usize {
    sl_loop
        .sl_ports_by_side(side)
        .into_iter()
        .reduce(|a, b| {
            if compare_by_id(g, ports, a, b) <= 0 {
                a
            } else {
                b
            }
        })
        .expect("java.util.NoSuchElementException: No value present")
}

/// `highestPortOnSide(slLoop, side)`: `stream().max(COMPARE_BY_ID).get()`.
fn highest_port_on_side(
    g: &LGraphArena,
    ports: &[SelfLoopPort],
    sl_loop: &SelfHyperLoop,
    side: PortSide,
) -> usize {
    sl_loop
        .sl_ports_by_side(side)
        .into_iter()
        .reduce(|a, b| {
            if compare_by_id(g, ports, a, b) >= 0 {
                a
            } else {
                b
            }
        })
        .expect("java.util.NoSuchElementException: No value present")
}
