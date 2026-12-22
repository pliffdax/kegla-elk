// Copyright (c) 2016 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/
// SweepCopy.java. Changes: the port orders, whose inner lists the copy constructor shares and
// nobody changes afterwards, are shared as one `Rc`; the port list sort uses GWT's sort and its
// error (an undefined port side) is returned; assertions, which GWT drops, are left out.

use std::rc::Rc;

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, NodeType, Origin, PortId};
use crate::alg::layered::intermediate::port_list_sorter;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{sort, HashSet};

/// `SweepCopy`: a copy of a node order and of the port order of each node.
#[derive(Clone, Debug)]
pub struct SweepCopy {
    node_order: Vec<Vec<NodeId>>,
    port_orders: Rc<Vec<Vec<Vec<PortId>>>>,
}

impl SweepCopy {
    /// `new SweepCopy(nodeOrderIn)`: copies the node order and every node's port list.
    pub fn new(g: &LGraphArena, node_order_in: &[Vec<NodeId>]) -> Self {
        let node_order = node_order_in.to_vec();
        let port_orders = node_order_in
            .iter()
            .map(|l_nodes| l_nodes.iter().map(|&node| g[node].ports.clone()).collect())
            .collect();
        SweepCopy {
            node_order,
            port_orders: Rc::new(port_orders),
        }
    }

    /// `new SweepCopy(sc)`.
    pub fn copy_of(sc: &SweepCopy) -> Self {
        SweepCopy {
            node_order: sc.node_order.clone(),
            port_orders: Rc::clone(&sc.port_orders),
        }
    }

    /// `nodes()`.
    pub fn nodes(&self) -> &[Vec<NodeId>] {
        &self.node_order
    }

    /// `transferNodeAndPortOrdersToGraph(lGraph, setPortConstraints)`.
    pub fn transfer_node_and_port_orders_to_graph(
        &self,
        g: &mut LGraphArena,
        l_graph: GraphId,
        set_port_constraints: bool,
    ) -> Result<(), ElkError> {
        // In case 'NORTH_SOUTH_PORT' dummies exist, their port order may have changed
        let mut north_south_port_dummies: Vec<NodeId> = Vec::new();
        let mut update_port_order: HashSet<IdentityKey<NodeId>> = HashSet::new();

        // iterate the layers
        let layers = g[l_graph].layers.clone();
        for (i, &layer) in layers.iter().enumerate() {
            north_south_port_dummies.clear();

            // iterate the nodes of a layer
            for j in 0..g[layer].nodes.len() {
                let node = self.node_order[i][j];
                g[node].id = j as i32;
                if g[node].node_type == NodeType::NorthSouthPort {
                    north_south_port_dummies.push(node);
                }

                g[layer].nodes[j] = node;

                // Order ports as computed
                g[node].ports = self.port_orders[i][j].clone();

                // Fix the port constraints, if requested
                if set_port_constraints
                    && !g[node]
                        .props
                        .get(LayeredOptions::PORT_CONSTRAINTS)
                        .is_order_fixed()
                {
                    g[node].props.set(
                        LayeredOptions::PORT_CONSTRAINTS,
                        PortConstraints::FixedOrder,
                    );
                }
            }

            // Assert that the port side is set properly
            for &dummy in &north_south_port_dummies {
                let origin = assert_correct_port_sides(g, dummy);
                update_port_order.insert(g.node_key(origin));
                update_port_order.insert(g.node_key(dummy));
            }
        }

        // Update the port order since side might have changed
        let nodes: Vec<NodeId> = update_port_order.iter().map(|k| k.object).collect();
        for node in nodes {
            let mut ports = g[node].ports.clone();
            let mut error = None;
            {
                let g: &LGraphArena = g;
                sort(&mut ports, |&p1, &p2| {
                    if error.is_some() {
                        return 0;
                    }
                    match port_list_sorter::cmp_combined(g, p1, p2) {
                        Ok(c) => c,
                        Err(e) => {
                            error = Some(e);
                            0
                        }
                    }
                });
            }
            if let Some(e) = error {
                return Err(e);
            }
            g[node].ports = ports;
            g.node_cache_port_sides(node);
        }
        Ok(())
    }
}

/// `assertCorrectPortSides(dummy)`: a north/south port dummy below its node has its port on the
/// south side, and above, on the north side.
fn assert_correct_port_sides(g: &mut LGraphArena, dummy: NodeId) -> NodeId {
    let origin = g[dummy]
        .props
        .get_opt(InternalProperties::IN_LAYER_LAYOUT_UNIT)
        .expect("a north/south port dummy has a layout unit");

    let dummy_port = g[dummy].ports[0];
    let dummy_origin = g[dummy_port].props.get_opt(InternalProperties::ORIGIN);
    for port in g[origin].ports.clone() {
        if dummy_origin == Some(Origin::LPort(port)) {
            if g[port].side == PortSide::North && g[dummy].id > g[origin].id {
                g.port_set_side(port, PortSide::South);
                if g[port].explicitly_supplied_port_anchor {
                    // Set new coordinates for port anchor since it was switched from NORTH to
                    // SOUTH. The y coordinate is updated by mirroring the y coordinate
                    let port_height = g[port].size.y;
                    let anchor_y = g[port].anchor.y;
                    g[port].anchor.y = port_height - anchor_y;
                }
            } else if g[port].side == PortSide::South && g[origin].id > g[dummy].id {
                g.port_set_side(port, PortSide::North);
                if g[port].explicitly_supplied_port_anchor {
                    // Set new coordinates for port anchor since it was switched from SOUTH to
                    // NORTH. The y coordinate is updated by mirroring the y coordinate
                    let port_height = g[port].size.y;
                    let anchor_y = g[port].anchor.y;
                    g[port].anchor.y = -(port_height - anchor_y);
                }
            }
            break;
        }
    }
    origin
}
