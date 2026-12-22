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
// loops/ordering/PortSideAssigner.java. Changes: the holder's loops and ports are addressed by
// index (see self_loop_holder.rs); sorts use GWT's sort; assertions, which GWT drops, are left
// out.

use crate::alg::layered::graph::LGraphArena;
use crate::alg::layered::intermediate::loops::self_hyper_loop::SelfHyperLoop;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolder;
use crate::alg::layered::intermediate::loops::self_loop_port::SelfLoopPort;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::self_loop_distribution_strategy::SelfLoopDistributionStrategy;
use crate::core::options::port_side::PortSide;
use crate::java::lang::double;
use crate::java::util::sort;

/// `Target`: the sides the two halves of a loop's ports go to.
#[derive(Clone, Copy, Debug)]
struct Target {
    first_side: PortSide,
    second_side: PortSide,
}

impl Target {
    fn is_corner_target(self) -> bool {
        self.first_side != self.second_side
    }
}

/// `Target.values()`.
const TARGETS: [Target; 8] = [
    // NORTH
    Target {
        first_side: PortSide::North,
        second_side: PortSide::North,
    },
    // SOUTH
    Target {
        first_side: PortSide::South,
        second_side: PortSide::South,
    },
    // EAST
    Target {
        first_side: PortSide::East,
        second_side: PortSide::East,
    },
    // WEST
    Target {
        first_side: PortSide::West,
        second_side: PortSide::West,
    },
    // NORTH_WEST_CORNER
    Target {
        first_side: PortSide::West,
        second_side: PortSide::North,
    },
    // NORTH_EAST_CORNER
    Target {
        first_side: PortSide::North,
        second_side: PortSide::East,
    },
    // SOUTH_WEST_CORNER
    Target {
        first_side: PortSide::South,
        second_side: PortSide::West,
    },
    // SOUTH_EAST_CORNER
    Target {
        first_side: PortSide::East,
        second_side: PortSide::South,
    },
];

/// `PortSideAssigner`: gives the hidden self loop ports of a node their sides.
#[derive(Debug, Default)]
pub struct PortSideAssigner;

impl PortSideAssigner {
    /// `assignPortSides(slHolder)`.
    pub fn assign_port_sides(&self, g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
        let node = sl_holder.l_node();
        match g[node]
            .props
            .get(LayeredOptions::EDGE_ROUTING_SELF_LOOP_DISTRIBUTION)
        {
            SelfLoopDistributionStrategy::North => assign_to_north_side(g, sl_holder),
            SelfLoopDistributionStrategy::NorthSouth => assign_to_north_or_south_side(g, sl_holder),
            SelfLoopDistributionStrategy::Equally => assign_to_all_sides(g, sl_holder),
        }
    }
}

fn hidden_self_loop_ports(sl_loop: &SelfHyperLoop, ports: &[SelfLoopPort]) -> Vec<usize> {
    sl_loop
        .sl_ports()
        .iter()
        .copied()
        .filter(|&p| ports[p].is_hidden())
        .collect()
}

fn assign_to_north_side(g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
    let (loops, ports) = sl_holder.sl_hyper_loops_and_ports_mut();
    for sl_loop in loops.iter() {
        for sl_port in hidden_self_loop_ports(sl_loop, ports) {
            g.port_set_side(ports[sl_port].l_port(), PortSide::North);
        }
    }
}

fn assign_to_north_or_south_side(g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
    let mut north_ports = 0;
    let mut south_ports = 0;
    let (loops, ports) = sl_holder.sl_hyper_loops_and_ports_mut();
    for sl_loop in loops.iter() {
        let sl_hidden_ports = hidden_self_loop_ports(sl_loop, ports);

        let mut new_port_side = None;
        if north_ports <= south_ports {
            new_port_side = Some(PortSide::North);
            north_ports += sl_hidden_ports.len();
        } else if south_ports < north_ports {
            new_port_side = Some(PortSide::South);
            south_ports += sl_hidden_ports.len();
        }

        let side = new_port_side.expect("a side");
        for sl_port in sl_hidden_ports {
            g.port_set_side(ports[sl_port].l_port(), side);
        }
    }
}

fn assign_to_all_sides(g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
    let (loops, ports) = sl_holder.sl_hyper_loops_and_ports_mut();
    // Sort self loops by the number of ports they have
    let mut sl_sorted_loops: Vec<usize> = (0..loops.len()).collect();
    sort(&mut sl_sorted_loops, |&l1, &l2| {
        double::compare_int(
            loops[l2].sl_ports().len() as i32,
            loops[l1].sl_ports().len() as i32,
        )
    });

    for (curr_loop, &sl_loop) in sl_sorted_loops.iter().enumerate() {
        let curr_target = TARGETS[curr_loop % TARGETS.len()];
        assign_to_target(g, &mut loops[sl_loop], ports, curr_target);
    }
}

fn assign_to_target(
    g: &mut LGraphArena,
    sl_loop: &mut SelfHyperLoop,
    ports: &[SelfLoopPort],
    target: Target,
) {
    // If the target is a corner, we need to sort ports by their net flow
    if target.is_corner_target() {
        let sl_ports = sl_loop.sl_ports_mut();
        let g_ref: &LGraphArena = g;
        sort(sl_ports, |&p1, &p2| {
            double::compare_int(
                g_ref.port_net_flow(ports[p1].l_port()),
                g_ref.port_net_flow(ports[p2].l_port()),
            )
        });
    }

    let sl_ports = sl_loop.sl_ports().to_vec();
    let second_half_start_index = sl_ports.len() / 2;

    for &sl_port in &sl_ports[..second_half_start_index] {
        if ports[sl_port].is_hidden() {
            g.port_set_side(ports[sl_port].l_port(), target.first_side);
        }
    }

    for &sl_port in &sl_ports[second_half_start_index..] {
        if ports[sl_port].is_hidden() {
            g.port_set_side(ports[sl_port].l_port(), target.second_side);
        }
    }
}
