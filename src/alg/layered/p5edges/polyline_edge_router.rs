// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p5edges/
// PolylineEdgeRouter.java. Changes: only PRED_EXTERNAL_WEST_OR_EAST_PORT, which the orthogonal
// edge router uses, as a function; polyline routing itself is not ported (FlowCraft always routes
// orthogonally, and the phase strategy rejects it as unsupported).

use crate::alg::layered::graph::{LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::options::port_side::PortSide;

/// `PRED_EXTERNAL_WEST_OR_EAST_PORT`: whether the node is the dummy of an external port on the
/// west or east side.
pub fn pred_external_west_or_east_port(g: &LGraphArena, node: NodeId) -> bool {
    let ext_port_side = g[node].props.get(InternalProperties::EXT_PORT_SIDE);
    g[node].node_type == NodeType::ExternalPort
        && (ext_port_side == PortSide::West || ext_port_side == PortSide::East)
}
