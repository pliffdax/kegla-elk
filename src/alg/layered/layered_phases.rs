// Copyright (c) 2017 Kiel University and others.
// Copyright (c) 2010, 2025 Kiel University and others.
// Copyright (c) 2010, 2015 Kiel University and others.
// Copyright (c) 2012, 2015 Kiel University and others.
// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/LayeredPhases.java,
// with the create() methods of options/CycleBreakingStrategy.java, LayeringStrategy.java,
// CrossingMinimizationStrategy.java, NodePlacementStrategy.java and
// p5edges/EdgeRouterFactory.java. Changes: the phase a strategy creates is a PhaseKind value;
// strategies whose phase the port does not have (none of them is FlowCraft's) are an
// unsupported error instead of a phase object.

use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::alg::layered::options::crossing_minimization_strategy::CrossingMinimizationStrategy;
use crate::alg::layered::options::cycle_breaking_strategy::CycleBreakingStrategy;
use crate::alg::layered::options::layering_strategy::LayeringStrategy;
use crate::alg::layered::options::node_placement_strategy::NodePlacementStrategy;
use crate::alg::layered::p1cycles::greedy_cycle_breaker;
use crate::alg::layered::p2layers::network_simplex_layerer;
use crate::alg::layered::p3order::layer_sweep_crossing_minimizer::{self, CrossMinType};
use crate::alg::layered::p4nodes::bk::bk_node_placer;
use crate::alg::layered::p4nodes::network_simplex_placer;
use crate::alg::layered::p5edges::orthogonal_edge_router;
use crate::core::alg::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::core::options::edge_routing::EdgeRouting;
use crate::error::ElkError;
use crate::java::util::JavaEnum;
use crate::java_enum;

java_enum! {
    /// `LayeredPhases`: the five phases of ELK Layered.
    pub enum LayeredPhases {
        P1CycleBreaking = "P1_CYCLE_BREAKING",
        P2Layering = "P2_LAYERING",
        P3NodeOrdering = "P3_NODE_ORDERING",
        P4NodePlacement = "P4_NODE_PLACEMENT",
        P5EdgeRouting = "P5_EDGE_ROUTING",
    }
}

/// A phase implementation the port has (the object a phase strategy's `create()` returns).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseKind {
    GreedyCycleBreaker,
    NetworkSimplexLayerer,
    LayerSweepCrossingMinimizer(CrossMinType),
    BkNodePlacer,
    NetworkSimplexPlacer,
    OrthogonalEdgeRouter,
}

impl PhaseKind {
    /// The phase's Java class.
    pub fn class_name(self) -> &'static str {
        match self {
            PhaseKind::GreedyCycleBreaker => {
                "org.eclipse.elk.alg.layered.p1cycles.GreedyCycleBreaker"
            }
            PhaseKind::NetworkSimplexLayerer => {
                "org.eclipse.elk.alg.layered.p2layers.NetworkSimplexLayerer"
            }
            PhaseKind::LayerSweepCrossingMinimizer(_) => {
                "org.eclipse.elk.alg.layered.p3order.LayerSweepCrossingMinimizer"
            }
            PhaseKind::BkNodePlacer => "org.eclipse.elk.alg.layered.p4nodes.bk.BKNodePlacer",
            PhaseKind::NetworkSimplexPlacer => {
                "org.eclipse.elk.alg.layered.p4nodes.NetworkSimplexPlacer"
            }
            PhaseKind::OrthogonalEdgeRouter => {
                "org.eclipse.elk.alg.layered.p5edges.OrthogonalEdgeRouter"
            }
        }
    }

    /// `getLayoutProcessorConfiguration(graph)` of the phase.
    pub fn layout_processor_configuration(
        self,
        g: &LGraphArena,
        graph: GraphId,
    ) -> Result<Option<LayoutProcessorConfiguration>, ElkError> {
        Ok(match self {
            PhaseKind::GreedyCycleBreaker => {
                Some(greedy_cycle_breaker::layout_processor_configuration())
            }
            PhaseKind::NetworkSimplexLayerer => {
                Some(network_simplex_layerer::layout_processor_configuration())
            }
            PhaseKind::LayerSweepCrossingMinimizer(_) => {
                Some(layer_sweep_crossing_minimizer::layout_processor_configuration())
            }
            PhaseKind::BkNodePlacer => bk_node_placer::layout_processor_configuration(g, graph),
            PhaseKind::NetworkSimplexPlacer => {
                network_simplex_placer::layout_processor_configuration(g, graph)
            }
            PhaseKind::OrthogonalEdgeRouter => Some(
                orthogonal_edge_router::layout_processor_configuration(g, graph),
            ),
        })
    }
}

fn unsupported<E: JavaEnum>(what: &str, strategy: E) -> ElkError {
    ElkError::unsupported(format!("{what} {}", strategy.name()))
}

/// `CycleBreakingStrategy.create()`.
pub fn cycle_breaker(strategy: CycleBreakingStrategy) -> Result<PhaseKind, ElkError> {
    match strategy {
        CycleBreakingStrategy::Greedy => Ok(PhaseKind::GreedyCycleBreaker),
        other => Err(unsupported("cycle breaking strategy", other)),
    }
}

/// `LayeringStrategy.create()`.
pub fn layerer(strategy: LayeringStrategy) -> Result<PhaseKind, ElkError> {
    match strategy {
        LayeringStrategy::NetworkSimplex => Ok(PhaseKind::NetworkSimplexLayerer),
        other => Err(unsupported("layering strategy", other)),
    }
}

/// `CrossingMinimizationStrategy.create()`.
pub fn crossing_minimizer(strategy: CrossingMinimizationStrategy) -> Result<PhaseKind, ElkError> {
    match strategy {
        CrossingMinimizationStrategy::LayerSweep => Ok(PhaseKind::LayerSweepCrossingMinimizer(
            CrossMinType::Barycenter,
        )),
        other => Err(unsupported("crossing minimization strategy", other)),
    }
}

/// `NodePlacementStrategy.create()`.
pub fn node_placer(strategy: NodePlacementStrategy) -> Result<PhaseKind, ElkError> {
    match strategy {
        NodePlacementStrategy::BrandesKoepf => Ok(PhaseKind::BkNodePlacer),
        NodePlacementStrategy::NetworkSimplex => Ok(PhaseKind::NetworkSimplexPlacer),
        other => Err(unsupported("node placement strategy", other)),
    }
}

/// `EdgeRouterFactory.factoryFor(edgeRouting).create()`.
pub fn edge_router(edge_routing: EdgeRouting) -> Result<PhaseKind, ElkError> {
    match edge_routing {
        EdgeRouting::Polyline | EdgeRouting::Splines => {
            Err(unsupported("edge routing", edge_routing))
        }
        EdgeRouting::Orthogonal | EdgeRouting::Undefined => Ok(PhaseKind::OrthogonalEdgeRouter),
    }
}
