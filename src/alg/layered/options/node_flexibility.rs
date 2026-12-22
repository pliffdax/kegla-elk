// Copyright (c) 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/NodeFlexibility.java.
// Changes: the constants as a Rust enum with JavaEnum (ordinal order kept); only the methods the
// ported code calls (isAtLeast is left out); getNodeFlexibility takes the arena.

use crate::alg::layered::graph::{LGraphArena, NodeId};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::java_enum;

java_enum! {
    /// `org.eclipse.elk.alg.layered.options.NodeFlexibility`.
    pub enum NodeFlexibility {
        None = "NONE",
        PortPosition = "PORT_POSITION",
        NodeSizeWhereSpacePermits = "NODE_SIZE_WHERE_SPACE_PERMITS",
        NodeSize = "NODE_SIZE",
    }
}

impl NodeFlexibility {
    /// `isFlexibleSize()`.
    pub fn is_flexible_size(self) -> bool {
        self == NodeFlexibility::NodeSize
    }

    /// `isFlexibleSizeWhereSpacePermits()`.
    pub fn is_flexible_size_where_space_permits(self) -> bool {
        self == NodeFlexibility::NodeSizeWhereSpacePermits || self == NodeFlexibility::NodeSize
    }

    /// `isFlexiblePorts()`.
    pub fn is_flexible_ports(self) -> bool {
        self == NodeFlexibility::PortPosition
            || self == NodeFlexibility::NodeSizeWhereSpacePermits
            || self == NodeFlexibility::NodeSize
    }

    /// `getNodeFlexibility(lNode)`: the node's own value if it has one, else its graph's
    /// default.
    pub fn get_node_flexibility(g: &LGraphArena, l_node: NodeId) -> NodeFlexibility {
        match g[l_node]
            .props
            .get_opt(LayeredOptions::NODE_PLACEMENT_NETWORK_SIMPLEX_NODE_FLEXIBILITY)
        {
            Some(nf) => nf,
            None => {
                let graph = g.node_graph(l_node).expect("a node of a graph");
                g[graph]
                    .props
                    .get(LayeredOptions::NODE_PLACEMENT_NETWORK_SIMPLEX_NODE_FLEXIBILITY_DEFAULT)
            }
        }
    }
}
