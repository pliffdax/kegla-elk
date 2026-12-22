// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/
// NodeRelativePortDistributor.java. Changes: the subclass is a kind of
// AbstractBarycenterPortDistributor and its method a function here; `float` is `f64`.

use super::abstract_barycenter_port_distributor::AbstractBarycenterPortDistributor;
use crate::alg::layered::graph::{LGraphArena, NodeId};
use crate::alg::layered::options::port_type::PortType;
use crate::core::options::port_side::PortSide;

/// `calculatePortRanks(node, rankSum, type)`: the ports of a node take ranks within one unit.
pub(crate) fn calculate_port_ranks(
    distributor: &mut AbstractBarycenterPortDistributor,
    g: &LGraphArena,
    node: NodeId,
    rank_sum: f64,
    port_type: PortType,
) -> f64 {
    let port_ranks = distributor.port_ranks_mut();
    match port_type {
        PortType::Input => {
            // Count the number of input ports, and additionally the north-side input ports
            let mut input_count = 0;
            let mut north_input_count = 0;
            for &port in &g[node].ports {
                if !g[port].incoming_edges.is_empty() {
                    input_count += 1;
                    if g[port].side == PortSide::North {
                        north_input_count += 1;
                    }
                }
            }

            // Assign port ranks in the order north - west - south - east
            let incr = 1.0 / (input_count + 1) as f64;
            let mut north_pos = rank_sum + north_input_count as f64 * incr;
            let mut rest_pos = rank_sum + 1.0 - incr;
            for &port in g[node]
                .ports
                .iter()
                .filter(|&&p| !g[p].incoming_edges.is_empty())
            {
                if g[port].side == PortSide::North {
                    port_ranks[g[port].id as usize] = north_pos;
                    north_pos -= incr;
                } else {
                    port_ranks[g[port].id as usize] = rest_pos;
                    rest_pos -= incr;
                }
            }
        }
        PortType::Output => {
            // Count the number of output ports
            let mut output_count = 0;
            for &port in &g[node].ports {
                if !g[port].outgoing_edges.is_empty() {
                    output_count += 1;
                }
            }

            // Iterate output ports in their natural order, that is north - east - south - west
            let incr = 1.0 / (output_count + 1) as f64;
            let mut pos = rank_sum + incr;
            for &port in g[node]
                .ports
                .iter()
                .filter(|&&p| !g[p].outgoing_edges.is_empty())
            {
                port_ranks[g[port].id as usize] = pos;
                pos += incr;
            }
        }
        PortType::Undefined => {
            // this means illegal input to the method
            panic!("Port type is undefined");
        }
    }

    // the consumed rank is always 1
    1.0
}
