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
// loops/ordering/PortRestorer.java. Changes: the holder's loops and ports are addressed by index
// (see self_loop_holder.rs); the table of target areas is an array by side and area ordinal
// (Guava's ArrayTable), the multimap of loops by type a vector per type (ArrayListMultimap);
// sorts use GWT's sort; assertions, which GWT drops, are left out.

use crate::alg::layered::graph::{LGraphArena, PortId};
use crate::alg::layered::intermediate::loops::self_hyper_loop::SelfHyperLoop;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolder;
use crate::alg::layered::intermediate::loops::self_loop_port::SelfLoopPort;
use crate::alg::layered::intermediate::loops::self_loop_type::SelfLoopType;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::self_loop_ordering_strategy::SelfLoopOrderingStrategy;
use crate::core::options::port_side::PortSide;
use crate::java::lang::double;
use crate::java::util::{sort, EnumSet, JavaEnum};

/// `PortSideArea`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PortSideArea {
    Start = 0,
    Middle = 1,
    End = 2,
}

/// `AddMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AddMode {
    Prepend,
    Append,
}

const NES: [PortSide; 3] = [PortSide::North, PortSide::East, PortSide::South];
const ESW: [PortSide; 3] = [PortSide::East, PortSide::South, PortSide::West];
const SWN: [PortSide; 3] = [PortSide::South, PortSide::West, PortSide::North];
const WNE: [PortSide; 3] = [PortSide::West, PortSide::North, PortSide::East];

/// `PortRestorer`: puts the hidden self loop ports of a node back into its port list.
#[derive(Debug, Default)]
pub struct PortRestorer {
    /// Per port side and area (by ordinal), the self loop ports to put there.
    target_areas: Vec<Vec<Vec<usize>>>,
    /// The holder's loops, by type (by ordinal).
    sl_loops_by_type: Vec<Vec<usize>>,
}

impl PortRestorer {
    /// `restorePorts(slHolder, monitor)`.
    pub fn restore_ports(&mut self, g: &mut LGraphArena, sl_holder: &mut SelfLoopHolder) {
        self.init_target_areas();
        self.sl_loops_by_type = gather_self_loops_by_type(sl_holder);

        let ordering = g[sl_holder.l_node()]
            .props
            .get(LayeredOptions::EDGE_ROUTING_SELF_LOOP_ORDERING);
        {
            let loops = sl_holder.sl_hyper_loops();
            let ports = sl_holder.ports();
            self.process_one_side_loops(g, loops, ports, ordering);
            self.process_two_side_corner_loops(loops, ports);
            self.process_three_side_loops(loops, ports);
            self.process_four_side_loops(loops, ports);
            self.process_two_side_opposing_loops(loops, ports);
        }

        // Finally, add all of the ports
        self.restore_ports_of(g, sl_holder);

        // Mark all ports as not being hidden anymore
        let (_, ports) = sl_holder.sl_hyper_loops_and_ports_mut();
        for side in &self.target_areas {
            for area in side {
                for &sl_port in area {
                    ports[sl_port].set_hidden(false);
                }
            }
        }
        sl_holder.set_ports_hidden(false);

        // Cleanup
        self.sl_loops_by_type = Vec::new();
    }

    fn init_target_areas(&mut self) {
        self.target_areas = vec![vec![Vec::new(); 3]; PortSide::VALUES.len()];
    }

    fn area(&mut self, side: PortSide, area: PortSideArea) -> &mut Vec<usize> {
        &mut self.target_areas[side.ordinal()][area as usize]
    }

    fn process_one_side_loops(
        &mut self,
        g: &LGraphArena,
        loops: &[SelfHyperLoop],
        ports: &[SelfLoopPort],
        ordering: SelfLoopOrderingStrategy,
    ) {
        let mut one_side = self.sl_loops_by_type[SelfLoopType::OneSide.ordinal()].clone();
        if ordering == SelfLoopOrderingStrategy::ReverseStacked {
            one_side.reverse();
            self.sl_loops_by_type[SelfLoopType::OneSide.ordinal()] = one_side.clone();
        }

        for sl_loop in one_side {
            let sl_loop = &loops[sl_loop];
            let side = g[ports[sl_loop.sl_ports()[0]].l_port()].side;

            let mut sorted_ports: Vec<usize> = sl_loop.sl_ports().to_vec();
            sort(&mut sorted_ports, |&p1, &p2| {
                double::compare_int(ports[p1].sl_net_flow(), ports[p2].sl_net_flow())
            });

            match ordering {
                SelfLoopOrderingStrategy::Sequenced => {
                    self.add_to_target_area(
                        ports,
                        &sorted_ports,
                        side,
                        PortSideArea::Middle,
                        AddMode::Append,
                    );
                }
                SelfLoopOrderingStrategy::ReverseStacked | SelfLoopOrderingStrategy::Stacked => {
                    let split_index = compute_port_list_split_index(ports, &sorted_ports);
                    self.add_to_target_area(
                        ports,
                        &sorted_ports[..split_index],
                        side,
                        PortSideArea::Middle,
                        AddMode::Prepend,
                    );
                    self.add_to_target_area(
                        ports,
                        &sorted_ports[split_index..],
                        side,
                        PortSideArea::Middle,
                        AddMode::Append,
                    );
                }
            }
        }
    }

    fn process_two_side_corner_loops(&mut self, loops: &[SelfHyperLoop], ports: &[SelfLoopPort]) {
        for sl_loop in self.sl_loops_by_type[SelfLoopType::TwoSidesCorner.ordinal()].clone() {
            let sl_loop = &loops[sl_loop];
            let sides = sorted_two_side_loop_port_sides(sl_loop);
            self.add_loop_to_target_area(
                ports,
                sl_loop,
                sides[0],
                PortSideArea::End,
                AddMode::Prepend,
            );
            self.add_loop_to_target_area(
                ports,
                sl_loop,
                sides[1],
                PortSideArea::Start,
                AddMode::Append,
            );
        }
    }

    fn process_two_side_opposing_loops(&mut self, loops: &[SelfHyperLoop], ports: &[SelfLoopPort]) {
        for sl_loop in self.sl_loops_by_type[SelfLoopType::TwoSidesOpposing.ordinal()].clone() {
            let sl_loop = &loops[sl_loop];
            let sides = sorted_two_side_loop_port_sides(sl_loop);
            self.add_loop_to_target_area(
                ports,
                sl_loop,
                sides[0],
                PortSideArea::End,
                AddMode::Prepend,
            );
            self.add_loop_to_target_area(
                ports,
                sl_loop,
                sides[1],
                PortSideArea::Start,
                AddMode::Append,
            );
        }
    }

    fn process_three_side_loops(&mut self, loops: &[SelfHyperLoop], ports: &[SelfLoopPort]) {
        for sl_loop in self.sl_loops_by_type[SelfLoopType::ThreeSides.ordinal()].clone() {
            let sl_loop = &loops[sl_loop];
            let sides = determine_loop_constellation(sl_loop);
            self.add_loop_to_target_area(
                ports,
                sl_loop,
                sides[0],
                PortSideArea::End,
                AddMode::Prepend,
            );
            self.add_loop_to_target_area(
                ports,
                sl_loop,
                sides[1],
                PortSideArea::Middle,
                AddMode::Append,
            );
            self.add_loop_to_target_area(
                ports,
                sl_loop,
                sides[2],
                PortSideArea::Start,
                AddMode::Append,
            );
        }
    }

    fn process_four_side_loops(&mut self, loops: &[SelfHyperLoop], ports: &[SelfLoopPort]) {
        for sl_loop in self.sl_loops_by_type[SelfLoopType::FourSides.ordinal()].clone() {
            let sl_loop = &loops[sl_loop];
            for side in sl_loop.sl_port_sides() {
                self.add_loop_to_target_area(
                    ports,
                    sl_loop,
                    side,
                    PortSideArea::Middle,
                    AddMode::Append,
                );
            }
        }
    }

    fn add_loop_to_target_area(
        &mut self,
        ports: &[SelfLoopPort],
        sl_loop: &SelfHyperLoop,
        port_side: PortSide,
        area: PortSideArea,
        add_mode: AddMode,
    ) {
        let sl_ports = sl_loop.sl_ports_by_side(port_side);
        self.add_to_target_area(ports, &sl_ports, port_side, area, add_mode);
    }

    fn add_to_target_area(
        &mut self,
        ports: &[SelfLoopPort],
        sl_ports: &[usize],
        port_side: PortSide,
        area: PortSideArea,
        add_mode: AddMode,
    ) {
        // We only add hidden ports, and we reverse them
        let mut hidden_ports: Vec<usize> = sl_ports
            .iter()
            .copied()
            .filter(|&p| ports[p].is_hidden())
            .collect();
        hidden_ports.reverse();

        let target_area = self.area(port_side, area);
        if add_mode == AddMode::Prepend {
            let mut new_area = hidden_ports;
            new_area.extend(target_area.iter().copied());
            *target_area = new_area;
        } else {
            target_area.extend(hidden_ports);
        }
    }

    /// `restorePorts(slHolder)`: rebuilds the node's port list.
    fn restore_ports_of(&mut self, g: &mut LGraphArena, sl_holder: &SelfLoopHolder) {
        let l_node = sl_holder.l_node();
        let ports = sl_holder.ports();
        let old_port_list: Vec<PortId> = g[l_node].ports.clone();
        let mut next_old_port_index = 0;

        // We'll start by clearing the node's list of ports
        g[l_node].ports.clear();

        // North side
        self.add_all(g, ports, PortSide::North, PortSideArea::Start, l_node);
        next_old_port_index =
            add_all_that(g, &old_port_list, next_old_port_index, l_node, |g, p| {
                g[p].side == PortSide::North
                    && is_north_south_port_with_west_or_west_east_connections(g, p)
            });
        self.add_all(g, ports, PortSide::North, PortSideArea::Middle, l_node);
        next_old_port_index =
            add_all_that(g, &old_port_list, next_old_port_index, l_node, |g, p| {
                g[p].side == PortSide::North
            });
        self.add_all(g, ports, PortSide::North, PortSideArea::End, l_node);

        // East side
        self.add_all(g, ports, PortSide::East, PortSideArea::Start, l_node);
        self.add_all(g, ports, PortSide::East, PortSideArea::Middle, l_node);
        next_old_port_index =
            add_all_that(g, &old_port_list, next_old_port_index, l_node, |g, p| {
                g[p].side == PortSide::East
            });
        self.add_all(g, ports, PortSide::East, PortSideArea::End, l_node);

        // South side
        self.add_all(g, ports, PortSide::South, PortSideArea::Start, l_node);
        next_old_port_index =
            add_all_that(g, &old_port_list, next_old_port_index, l_node, |g, p| {
                g[p].side == PortSide::South && is_north_south_port_with_east_connections(g, p)
            });
        self.add_all(g, ports, PortSide::South, PortSideArea::Middle, l_node);
        next_old_port_index =
            add_all_that(g, &old_port_list, next_old_port_index, l_node, |g, p| {
                g[p].side == PortSide::South
            });
        self.add_all(g, ports, PortSide::South, PortSideArea::End, l_node);

        // West side
        self.add_all(g, ports, PortSide::West, PortSideArea::Start, l_node);
        add_all_that(g, &old_port_list, next_old_port_index, l_node, |g, p| {
            g[p].side == PortSide::West
        });
        self.add_all(g, ports, PortSide::West, PortSideArea::Middle, l_node);
        self.add_all(g, ports, PortSide::West, PortSideArea::End, l_node);
    }

    /// `addAll(slPorts, lNode)`: `setNode(lNode)` of each port, which appends it.
    fn add_all(
        &mut self,
        g: &mut LGraphArena,
        ports: &[SelfLoopPort],
        side: PortSide,
        area: PortSideArea,
        l_node: crate::alg::layered::graph::NodeId,
    ) {
        for &sl_port in self.area(side, area).clone().iter() {
            g.port_set_node(ports[sl_port].l_port(), Some(l_node));
        }
    }
}

/// `addAllThat(lPorts, fromIndex, condition, target)`: appends the old ports from `from_index`
/// while they meet the condition; returns the index of the first that does not.
fn add_all_that(
    g: &mut LGraphArena,
    l_ports: &[PortId],
    from_index: usize,
    l_node: crate::alg::layered::graph::NodeId,
    condition: impl Fn(&LGraphArena, PortId) -> bool,
) -> usize {
    for (i, &l_port) in l_ports.iter().enumerate().skip(from_index) {
        if condition(g, l_port) {
            g[l_node].ports.push(l_port);
        } else {
            return i;
        }
    }
    l_ports.len()
}

fn gather_self_loops_by_type(sl_holder: &SelfLoopHolder) -> Vec<Vec<usize>> {
    let mut loops = vec![Vec::new(); SelfLoopType::VALUES.len()];
    for (i, sl_loop) in sl_holder.sl_hyper_loops().iter().enumerate() {
        let loop_type = sl_loop.self_loop_type().expect("a loop type");
        loops[loop_type.ordinal()].push(i);
    }
    loops
}

/// `computePortListSplitIndex(sortedPorts)`.
fn compute_port_list_split_index(ports: &[SelfLoopPort], sorted_ports: &[usize]) -> usize {
    // Find the first port with positive net flow
    let mut positive_net_flow_index = 0;
    while positive_net_flow_index < sorted_ports.len() {
        if ports[sorted_ports[positive_net_flow_index]].sl_net_flow() > 0 {
            break;
        }
        positive_net_flow_index += 1;
    }

    // If there is one and it's not the first port, that's our split point
    if positive_net_flow_index > 0 && positive_net_flow_index + 1 < sorted_ports.len() {
        return positive_net_flow_index;
    }

    // Find the first port with non-negative net flow
    let mut non_negative_net_flow_index = 0;
    while non_negative_net_flow_index < sorted_ports.len() {
        if ports[sorted_ports[non_negative_net_flow_index]].sl_net_flow() > 0 {
            break;
        }
        non_negative_net_flow_index += 1;
    }

    if non_negative_net_flow_index > 0 && positive_net_flow_index + 1 < sorted_ports.len() {
        return non_negative_net_flow_index;
    }

    // Otherwise, just split the list in half
    sorted_ports.len() / 2
}

/// `sortedTwoSideLoopPortSides(slLoop)`.
pub fn sorted_two_side_loop_port_sides(sl_loop: &SelfHyperLoop) -> [PortSide; 2] {
    let mut sides = sl_loop.sl_port_sides();
    sort(&mut sides, |a, b| {
        double::compare_int(a.ordinal() as i32, b.ordinal() as i32)
    });
    let mut result = [sides[0], sides[1]];

    // We need to swap the sides for the North-West corner
    if result[0] == PortSide::North && result[1] == PortSide::West {
        result[0] = PortSide::West;
        result[1] = PortSide::North;
    }
    result
}

fn determine_loop_constellation(sl_loop: &SelfHyperLoop) -> [PortSide; 3] {
    let port_sides = sl_loop.sl_port_sides();
    if !port_sides.contains(&PortSide::North) {
        ESW
    } else if !port_sides.contains(&PortSide::East) {
        SWN
    } else if !port_sides.contains(&PortSide::South) {
        WNE
    } else if !port_sides.contains(&PortSide::West) {
        NES
    } else {
        panic!("a three-side loop misses one side")
    }
}

#[allow(clippy::overly_complex_bool_expr, clippy::nonminimal_bool)] // as written in ELK
fn is_north_south_port_with_west_or_west_east_connections(g: &LGraphArena, l_port: PortId) -> bool {
    let connections = north_south_port_connection_sides(g, l_port);
    let east_connections = connections.contains(PortSide::East);
    let west_connections = connections.contains(PortSide::West);
    west_connections || (west_connections && east_connections)
}

fn is_north_south_port_with_east_connections(g: &LGraphArena, l_port: PortId) -> bool {
    north_south_port_connection_sides(g, l_port).contains(PortSide::East)
}

fn north_south_port_connection_sides(g: &LGraphArena, l_port: PortId) -> EnumSet<PortSide> {
    let mut connection_sides = EnumSet::none_of();
    if let Some(port_dummy) = g[l_port].props.get_opt(InternalProperties::PORT_DUMMY) {
        for &dummy_l_port in &g[port_dummy].ports {
            if g[dummy_l_port].props.get_opt(InternalProperties::ORIGIN)
                == Some(crate::alg::layered::graph::Origin::LPort(l_port))
                && !g.port_connected_edges(dummy_l_port).is_empty()
            {
                connection_sides.add(g[dummy_l_port].side);
            }
        }
    }
    connection_sides
}
