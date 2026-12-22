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
// SelfLoopRouter.java. Changes: functions on the arena; the progress monitor is left out; only
// the orthogonal router is ported (routerForGraph's polyline and spline routers are unsupported
// errors; the importer rejects those edge routings before); the label manager is passed on as
// whether the graph has one.

use crate::alg::layered::graph::{GraphId, LGraphArena, NodeType};
use crate::alg::layered::intermediate::loops::routing::label_placer::LabelPlacer;
use crate::alg::layered::intermediate::loops::routing::orthogonal_self_loop_router::OrthogonalSelfLoopRouter;
use crate::alg::layered::intermediate::loops::routing::routing_director::RoutingDirector;
use crate::alg::layered::intermediate::loops::routing::routing_slot_assigner::RoutingSlotAssigner;
use crate::alg::layered::intermediate::loops::self_loop_holder::SelfLoopHolder;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::labels::label_management_options as LabelManagementOptions;
use crate::core::options::edge_routing::EdgeRouting;
use crate::error::ElkError;

/// `SelfLoopRouter`: computes bend points for self loops and places self loop labels.
#[derive(Debug, Default)]
pub struct SelfLoopRouter {
    /// Routing director we'll use to compute how the loops are routed around the node.
    routing_director: RoutingDirector,
    /// Label placer we'll use to determine the placement of labels.
    label_placer: LabelPlacer,
    /// The crossing minimizer we use to assign self loops to routing slots.
    routing_slot_assigner: RoutingSlotAssigner,
}

impl ILayoutProcessor for SelfLoopRouter {
    fn process(&mut self, g: &mut LGraphArena, graph: GraphId) -> Result<(), ElkError> {
        let router = router_for_graph(g, graph)?;
        let has_label_manager = g[graph].props.has(LabelManagementOptions::LABEL_MANAGER);

        // Process every node that actually has self loops
        let holders: Vec<_> = g
            .layered_nodes(graph)
            .into_iter()
            .filter(|&l_node| g[l_node].node_type == NodeType::Normal)
            .filter(|&l_node| g[l_node].props.has(InternalProperties::SELF_LOOP_HOLDER))
            .map(|l_node| {
                g[l_node]
                    .props
                    .get_opt(InternalProperties::SELF_LOOP_HOLDER)
                    .expect("a self loop holder")
            })
            .collect();
        for sl_holder in holders {
            self.process_node(g, &mut sl_holder.borrow_mut(), has_label_manager, &router)?;
        }

        Ok(())
    }
}

impl SelfLoopRouter {
    /// `processNode(slHolder, labelManager, slRouter, monitor)`.
    fn process_node(
        &mut self,
        g: &mut LGraphArena,
        sl_holder: &mut SelfLoopHolder,
        has_label_manager: bool,
        sl_router: &OrthogonalSelfLoopRouter,
    ) -> Result<(), ElkError> {
        // Compute how each hyper loop is routed around the node (from a "leftmost" to a
        // "rightmost" port involved in the loop, but those must be computed and will influence
        // the number of crossings)
        self.routing_director.determine_loop_routes(g, sl_holder);

        // Place self loop labels. This will allow the routing slot assigner to make sure that no
        // two overlapping labels end up in the same slot.
        self.label_placer
            .place_labels(g, sl_holder, has_label_manager)?;

        // Find out which port side each hyper loop appears on and assign routing slots such that
        // the self loop "trunks" (the pieces of the self loop that seem to run around the node,
        // parallel to the respective node boundary) do not intersect
        self.routing_slot_assigner
            .assign_routing_slots(g, sl_holder);

        // Finally route the self loops
        sl_router.route_self_loops(g, sl_holder);
        Ok(())
    }
}

/// `routerForGraph(graph)`.
fn router_for_graph(g: &LGraphArena, graph: GraphId) -> Result<OrthogonalSelfLoopRouter, ElkError> {
    match g[graph].props.get(LayeredOptions::EDGE_ROUTING) {
        EdgeRouting::Polyline => Err(ElkError::unsupported(
            "PolylineSelfLoopRouter (edge routing POLYLINE)",
        )),
        EdgeRouting::Splines => Err(ElkError::unsupported(
            "SplineSelfLoopRouter (edge routing SPLINES)",
        )),
        _ => Ok(OrthogonalSelfLoopRouter),
    }
}
