// Copyright (c) 2010, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/Layer.java.
// Changes: an arena element (see l_graph.rs).

use super::l_graph::{GraphId, LGraphArena, LayerId, NodeId};
use crate::core::math::kvector::KVector;
use crate::graph::properties::Properties;
use crate::java::lang::object::IdentityHash;

/// `Layer`: the nodes of one layer, in order.
#[derive(Debug)]
pub struct Layer {
    pub id: i32,
    pub props: Properties,
    pub hash: IdentityHash,
    /// `getGraph()`.
    pub owner: GraphId,
    /// `getSize()`.
    pub size: KVector,
    /// `getNodes()`.
    pub nodes: Vec<NodeId>,
}

impl LGraphArena {
    /// `new Layer(graph)`: a layer owned by `graph`, not yet in its list of layers.
    pub fn new_layer(&mut self, graph: GraphId) -> LayerId {
        let id = LayerId(self.layers.len() as u32);
        self.layers.push(Layer {
            id: 0,
            props: Properties::default(),
            hash: IdentityHash::default(),
            owner: graph,
            size: KVector::default(),
            nodes: Vec::new(),
        });
        id
    }

    /// `Layer.getIndex()`: the layer's position in its graph, or `-1`.
    pub fn layer_index(&self, layer: LayerId) -> i32 {
        let owner = self[layer].owner;
        self[owner]
            .layers
            .iter()
            .position(|&l| l == layer)
            .map_or(-1, |i| i as i32)
    }
}
