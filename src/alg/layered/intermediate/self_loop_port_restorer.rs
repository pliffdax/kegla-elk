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
// SelfLoopPortRestorer.java. Changes: the holder is shared as `Rc<RefCell<_>>` (see
// self_loop_holder.rs); a node whose original port constraints fix more than the sides, which
// Java only asserts against, does nothing, as in elkjs.

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeType};
use crate::alg::layered::intermediate::loops::ordering::port_restorer::PortRestorer;
use crate::alg::layered::intermediate::loops::ordering::port_side_assigner::PortSideAssigner;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolder;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::port_constraints::PortConstraints;
use crate::error::ElkError;

/// `SelfLoopPortRestorer`: gives hidden self loop ports their sides and puts them back.
#[derive(Debug, Default)]
pub struct SelfLoopPortRestorer {
    port_side_assigner: PortSideAssigner,
    port_restorer: PortRestorer,
}

impl ILayoutProcessor for SelfLoopPortRestorer {
    fn process(&mut self, g: &mut LGraphArena, graph: GraphId) -> Result<(), ElkError> {
        let holders: Vec<_> = g
            .layered_nodes(graph)
            .into_iter()
            .filter(|&n| g[n].node_type == NodeType::Normal)
            .filter_map(|n| g[n].props.get_opt(InternalProperties::SELF_LOOP_HOLDER))
            .collect();
        for holder in holders {
            self.process_node(g, &mut holder.borrow_mut())?;
        }
        Ok(())
    }
}

impl SelfLoopPortRestorer {
    fn process_node(
        &mut self,
        g: &mut LGraphArena,
        sl_holder: &mut SelfLoopHolder,
    ) -> Result<(), ElkError> {
        if sl_holder.are_ports_hidden() {
            let constraints = g[sl_holder.l_node()]
                .props
                .get_opt(InternalProperties::ORIGINAL_PORT_CONSTRAINTS)
                .ok_or_else(|| {
                    ElkError::unsupported("a self loop node without port constraints")
                })?;
            match constraints {
                PortConstraints::Undefined | PortConstraints::Free => {
                    self.port_side_assigner.assign_port_sides(g, sl_holder);
                    compute_self_loop_types(g, sl_holder);
                    self.port_restorer.restore_ports(g, sl_holder);
                }
                PortConstraints::FixedSide => {
                    compute_self_loop_types(g, sl_holder);
                    self.port_restorer.restore_ports(g, sl_holder);
                }
                _ => {}
            }
        } else {
            compute_self_loop_types(g, sl_holder);
        }
        Ok(())
    }
}

/// `computeSelfLoopTypes(slHolder)`.
fn compute_self_loop_types(g: &LGraphArena, sl_holder: &mut SelfLoopHolder) {
    let (loops, ports) = sl_holder.sl_hyper_loops_and_ports_mut();
    for sl_loop in loops.iter_mut() {
        sl_loop.compute_ports_per_side(g, ports);
    }
}
