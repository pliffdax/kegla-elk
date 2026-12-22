// Copyright (c) 2016, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// PartitionPostprocessor.java. Changes: functions on the arena; the iterator removal is a
// retain. As in Java, a removed port keeps its node (getNode()) and its edges.

use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::error::ElkError;

/// `PartitionPostprocessor`: removes the ports, and with them the edges, that
/// `PartitionMidprocessor` added.
#[derive(Debug, Default)]
pub struct PartitionPostprocessor;

impl ILayoutProcessor for PartitionPostprocessor {
    fn process(&mut self, g: &mut LGraphArena, l_graph: GraphId) -> Result<(), ElkError> {
        // Remove all added ports and edges.
        for layer in g[l_graph].layers.clone() {
            for node in g[layer].nodes.clone() {
                let mut ports = std::mem::take(&mut g[node].ports);
                ports.retain(|&port| !g[port].props.get(InternalProperties::PARTITION_DUMMY));
                g[node].ports = ports;
            }
        }
        Ok(())
    }
}
