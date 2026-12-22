// Copyright (c) 2011, 2018 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// PortListSorter.java. Changes: functions on the arena; the progress monitor is left out; the
// comparators are functions of the arena and two ports (CMP_COMBINED is `cmp_combined`, the
// `thenComparing` of the other two); the IllegalStateException `CMP_FIXED_ORDER_AND_FIXED_POS`
// throws for a port without a side is its `Err`, which ends the sort with that error (the
// comparator returns 0 for the rest of the sort, whose result is then discarded); `Pair` is a
// tuple. `findPortSideRange` keeps ELK's reading of `ports.get(lowIdx)` in its second loop.

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::port_sorting_strategy::PortSortingStrategy;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::error::{class, ElkError};
use crate::java::lang::double;
use crate::java::util::{sort, JavaEnum};

/// `PortListSorter`: sorts the port lists of nodes with fixed port sides, orders or positions,
/// beginning at the leftmost northern port, going clockwise.
#[derive(Debug, Default)]
pub struct PortListSorter;

impl ILayoutProcessor for PortListSorter {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let pss = g[layered_graph]
            .props
            .get(LayeredOptions::PORT_SORTING_STRATEGY);

        // Iterate through the nodes of all layers
        for layer in g[layered_graph].layers.clone() {
            for node in g[layer].nodes.clone() {
                let port_constraints = g[node].props.get(LayeredOptions::PORT_CONSTRAINTS);
                let mut ports = std::mem::take(&mut g[node].ports);

                // We need to sort the port list according to port constraints
                let mut result = Ok(());
                if port_constraints.is_order_fixed() {
                    let mut error = None;
                    sort(&mut ports, |&p1, &p2| {
                        if error.is_some() {
                            return 0;
                        }
                        match cmp_combined(g, p1, p2) {
                            Ok(c) => c,
                            Err(e) => {
                                error = Some(e);
                                0
                            }
                        }
                    });
                    if let Some(e) = error {
                        result = Err(e);
                    }
                } else if port_constraints.is_side_fixed() {
                    // by default try to preserve the input order
                    sort(&mut ports, |&p1, &p2| cmp_port_side(g, p1, p2));
                    reverse_west_and_south_side(g, &mut ports);

                    if pss == PortSortingStrategy::PortDegree {
                        sort(&mut ports, |&p1, &p2| cmp_port_degree_east_west(g, p1, p2));
                    }
                }
                g[node].ports = ports;
                result?;
                g.node_cache_port_sides(node);
            }
        }
        Ok(())
    }
}

/// `reverseWestAndSouthSide(ports)`.
fn reverse_west_and_south_side(g: &LGraphArena, ports: &mut [PortId]) {
    if ports.len() <= 1 {
        return;
    }

    let (south_low, south_high) = find_port_side_range(g, ports, PortSide::South);
    reverse(ports, south_low, south_high);

    let (west_low, west_high) = find_port_side_range(g, ports, PortSide::West);
    reverse(ports, west_low, west_high);
}

/// `findPortSideRange(ports, side)`: meant to be the range `[i, j)` of the ports on `side` in the
/// pre-sorted list. As in ELK, the second loop reads the side of the port at `lowIdx`, not at
/// `highIdx`.
fn find_port_side_range(g: &LGraphArena, ports: &[PortId], side: PortSide) -> (usize, usize) {
    if ports.is_empty() {
        return (0, 0);
    }

    let mut current_side = g[ports[0]].side;
    let mut low_idx = 0;
    let lb = side.ordinal();
    let hb = side.ordinal() + 1;

    while low_idx < ports.len() - 1 && current_side.ordinal() < lb {
        low_idx += 1;
        current_side = g[ports[low_idx]].side;
    }
    let mut high_idx = low_idx;
    while high_idx < ports.len() - 1 && current_side.ordinal() < hb {
        high_idx += 1;
        current_side = g[ports[low_idx]].side;
    }

    (low_idx, high_idx)
}

/// `reverse(ports, lowIdx, highIdx)`: reverses `ports[lowIdx..highIdx]`, unless it has fewer
/// than three elements.
fn reverse(ports: &mut [PortId], low_idx: usize, high_idx: usize) {
    if high_idx <= low_idx + 2 {
        return;
    }
    let n = (high_idx - low_idx) / 2;
    for i in 0..n {
        ports.swap(low_idx + i, high_idx - i - 1);
    }
}

/// `CMP_PORT_SIDE`: by side, north - east - south - west.
pub fn cmp_port_side(g: &LGraphArena, p1: PortId, p2: PortId) -> i32 {
    // Sort by side first (if the comparison ends here, the ports were on different sides;
    // otherwise, the ports must be on the same side)
    let ordinal_difference = g[p1].side.ordinal() as i32 - g[p2].side.ordinal() as i32;
    if ordinal_difference != 0 {
        return ordinal_difference;
    }

    0
}

/// `CMP_PORT_DEGREE_EAST_WEST`: on the east side by out-degree (descending), on the west side by
/// in-degree, counting the edges that were not reversed.
pub fn cmp_port_degree_east_west(g: &LGraphArena, p1: PortId, p2: PortId) -> i32 {
    let ordinal_difference = g[p1].side.ordinal() as i32 - g[p2].side.ordinal() as i32;
    if ordinal_difference != 0 {
        return 0; // ports on different sides -- not our job
    }

    match g[p1].side {
        PortSide::East => {
            real_degree(g, &g[p2].outgoing_edges) - real_degree(g, &g[p1].outgoing_edges)
        }
        PortSide::West => {
            real_degree(g, &g[p1].incoming_edges) - real_degree(g, &g[p2].incoming_edges)
        }
        _ => 0,
    }
}

/// `realDegree(p, edgesFun)`: the edges that were not reversed.
fn real_degree(g: &LGraphArena, edges: &[EdgeId]) -> i32 {
    let mut real_degree = 0;
    for &e in edges {
        if !g[e].props.get(InternalProperties::REVERSED) {
            real_degree += 1;
        }
    }
    real_degree
}

/// `CMP_FIXED_ORDER_AND_FIXED_POS`: ports on the same side of a node whose port order is fixed,
/// by port index (`FIXED_ORDER`, where both have one) and then by position, clockwise.
pub fn cmp_fixed_order_and_fixed_pos(
    g: &LGraphArena,
    p1: PortId,
    p2: PortId,
) -> Result<i32, ElkError> {
    let node = g[p1].owner.expect("a port of a node");
    let port_constraints = g[node].props.get(LayeredOptions::PORT_CONSTRAINTS);

    // Do nothing if not at least the port order is fixed or the ports are on different sides
    let ordinal_difference = g[p1].side.ordinal() as i32 - g[p2].side.ordinal() as i32;
    if ordinal_difference != 0 || !port_constraints.is_order_fixed() {
        return Ok(0);
    }

    // If the ports are on the same side and the node has FIXED_ORDER port constraints (that is,
    // the coordinates of the ports don't necessarily make sense), we check if the port index has
    // been explicitly set
    if port_constraints == PortConstraints::FixedOrder {
        // In case of equal sides, sort by port index property
        let index1 = g[p1].props.get_opt(LayeredOptions::PORT_INDEX);
        let index2 = g[p2].props.get_opt(LayeredOptions::PORT_INDEX);
        if let (Some(index1), Some(index2)) = (index1, index2) {
            let index_difference = index1 - index2;
            if index_difference != 0 {
                return Ok(index_difference);
            }
        }
    }

    // In case of equal index (or FIXED_POS), sort by position
    match g[p1].side {
        // Compare x coordinates
        PortSide::North => Ok(double::compare(g[p1].pos.x, g[p2].pos.x)),
        // Compare y coordinates
        PortSide::East => Ok(double::compare(g[p1].pos.y, g[p2].pos.y)),
        // Compare x coordinates in reversed order
        PortSide::South => Ok(double::compare(g[p2].pos.x, g[p1].pos.x)),
        // Compare y coordinates in reversed order
        PortSide::West => Ok(double::compare(g[p2].pos.y, g[p1].pos.y)),
        // Port sides should not be undefined
        PortSide::Undefined => Err(ElkError::java(
            class::ILLEGAL_STATE_EXCEPTION,
            "Port side is undefined",
        )),
    }
}

/// `CMP_COMBINED`: `CMP_PORT_SIDE.thenComparing(CMP_FIXED_ORDER_AND_FIXED_POS)`.
pub fn cmp_combined(g: &LGraphArena, p1: PortId, p2: PortId) -> Result<i32, ElkError> {
    let res = cmp_port_side(g, p1, p2);
    if res != 0 {
        Ok(res)
    } else {
        cmp_fixed_order_and_fixed_pos(g, p1, p2)
    }
}
