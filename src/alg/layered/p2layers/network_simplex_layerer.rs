// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p2layers/
// NetworkSimplexLayerer.java. Changes: functions on the arena; the progress monitor is left
// out; `nodeVisited` is read and written as elkjs's JavaScript array (a read past its end is
// `false`, a write past its end extends it), where Java would throw; `NEdge.of(lEdge)` is
// `NEdge::of()`, since ELK's builder ignores that origin; the network simplex graph's node origin
// is the layered node's index; `dispose` is the end of `process`, which drops the fields.

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeId, PortId};
use crate::alg::layered::intermediate::intermediate_processor_strategy::IntermediateProcessorStrategy;
use crate::alg::layered::layered_phases::LayeredPhases;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::alg::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::error::ElkError;
use crate::java::lang::math;
use crate::java::lang::object::IdentityKey;
use crate::java::util::HashMap;
use crate::networksimplex::{NEdge, NGraph, NNode, NNodeId, NetworkSimplex};

/// `getLayoutProcessorConfiguration(graph)`: `BASELINE_PROCESSING_CONFIGURATION`.
pub fn layout_processor_configuration() -> LayoutProcessorConfiguration {
    let mut c = LayoutProcessorConfiguration::create();
    c.add_before(
        LayeredPhases::P1CycleBreaking,
        IntermediateProcessorStrategy::EdgeAndLayerConstraintEdgeReverser,
    )
    .add_before(
        LayeredPhases::P2Layering,
        IntermediateProcessorStrategy::LayerConstraintPreprocessor,
    )
    .add_before(
        LayeredPhases::P3NodeOrdering,
        IntermediateProcessorStrategy::LayerConstraintPostprocessor,
    );
    c
}

/// factor by which the maximal number of iterations is multiplied.
const ITER_LIMIT_FACTOR: i32 = 4;

/// The main class of the network simplex layerer component. It offers an algorithm to determine
/// an optimal layering of all nodes in the graph concerning a minimal length of all edges using
/// the network simplex algorithm described in
///
/// - Emden R. Gansner, Eleftherios Koutsofios, Stephen C. North, Kiem-Phong Vo, A technique for
///   drawing directed graphs. *Software Engineering* 19(3), pp. 214-230, 1993.
///
/// Precondition: the graph has no cycles. Postcondition: all nodes have been assigned a layer
/// such that edges connect only nodes from layers with increasing indices.
#[derive(Debug, Default)]
pub struct NetworkSimplexLayerer {
    /// A list containing all nodes of the currently identified connected component by
    /// `connectedComponents()`.
    component_nodes: Vec<NodeId>,
    /// A flag indicating whether a specified node has been visited during DFS-traversal
    /// (`null` is empty).
    node_visited: Vec<bool>,
}

impl NetworkSimplexLayerer {
    pub fn new() -> Self {
        Self::default()
    }

    /// `connectedComponents(theNodes)`: the connected components of the graph, the largest found
    /// so far first (each component found is put first if it is larger than the current first,
    /// else last).
    fn connected_components(
        &mut self,
        g: &mut LGraphArena,
        the_nodes: &[NodeId],
    ) -> Vec<Vec<NodeId>> {
        // initialize required attributes
        if self.node_visited.is_empty() || self.node_visited.len() < the_nodes.len() {
            self.node_visited = vec![false; the_nodes.len()];
        } else {
            self.node_visited.fill(false);
        }
        self.component_nodes = Vec::new();

        // re-index nodes
        let mut counter = 0;
        for &node in the_nodes {
            g[node].id = counter;
            counter += 1;
        }
        // determine connected components
        let mut components: std::collections::VecDeque<Vec<NodeId>> =
            std::collections::VecDeque::new();
        for &node in the_nodes {
            if !self.visited(g[node].id) {
                self.connected_components_dfs(g, node);
                // connected component with the most nodes should be layered first to guarantee
                // reusability of attribute instances
                let component = std::mem::take(&mut self.component_nodes);
                if components.is_empty() || components[0].len() < component.len() {
                    components.push_front(component);
                } else {
                    components.push_back(component);
                }
            }
        }
        components.into_iter().collect()
    }

    /// `nodeVisited[id]` as elkjs reads it.
    fn visited(&self, id: i32) -> bool {
        usize::try_from(id)
            .ok()
            .and_then(|i| self.node_visited.get(i).copied())
            .unwrap_or(false)
    }

    /// `nodeVisited[id] = true` as elkjs writes it.
    fn set_visited(&mut self, id: i32) {
        let i = usize::try_from(id).expect("a node index");
        if i >= self.node_visited.len() {
            self.node_visited.resize(i + 1, false);
        }
        self.node_visited[i] = true;
    }

    /// `connectedComponentsDFS(node)`: adds every node connected to `node` to
    /// `componentNodes`, depth first.
    fn connected_components_dfs(&mut self, g: &LGraphArena, node: NodeId) {
        self.set_visited(g[node].id);

        // node is part of the current connected component
        self.component_nodes.push(node);

        // continue with next nodes, if not already visited
        for &port in &g[node].ports {
            for edge in g.port_connected_edges(port) {
                let opposite = owner(g, get_opposite(g, port, edge));
                if !self.visited(g[opposite].id) {
                    self.connected_components_dfs(g, opposite);
                }
            }
        }
    }
}

/// `port.getNode()`.
fn owner(g: &LGraphArena, port: PortId) -> NodeId {
    g[port].owner.expect("a port of a node")
}

/// `getOpposite(port, edge)`: the port at the other end of the edge.
fn get_opposite(g: &LGraphArena, port: PortId, edge: EdgeId) -> PortId {
    if g[edge].source == Some(port) {
        g[edge].target.expect("an edge target")
    } else if g[edge].target == Some(port) {
        g[edge].source.expect("an edge source")
    } else {
        panic!("Input edge is not connected to the input port.")
    }
}

/// `initialize(theNodes)`: the network simplex graph of a component, one node per layered node
/// and one edge per edge that is not a self-loop.
fn initialize(g: &LGraphArena, the_nodes: &[NodeId]) -> NGraph<NodeId> {
    let mut node_map: HashMap<IdentityKey<NodeId>, NNodeId> = HashMap::new();

    // transform nodes
    let mut graph: NGraph<NodeId> = NGraph::new();
    for &l_node in the_nodes {
        let n_node = NNode::of().origin(l_node).create(&mut graph);
        node_map.insert(g.node_key(l_node), n_node);
    }

    // transform edges
    for &l_node in the_nodes {
        for l_edge in g.node_outgoing_edges(l_node) {
            // ignore self-loops
            if g.edge_is_self_loop(l_edge) {
                continue;
            }

            let source = *node_map
                .get(&g.node_key(owner(g, g[l_edge].source.expect("a source"))))
                .expect("the source's network simplex node");
            let target = *node_map
                .get(&g.node_key(owner(g, g[l_edge].target.expect("a target"))))
                .expect("the target's network simplex node");
            NEdge::of()
                // 1 * Math.max(1, priority)
                .weight(
                    math::max_int(1, g[l_edge].props.get(LayeredOptions::PRIORITY_SHORTNESS))
                        as f64,
                )
                .delta(1)
                .source(source)
                .target(target)
                .create(&mut graph);
        }
    }

    graph
}

impl ILayoutProcessor for NetworkSimplexLayerer {
    /// `process(theLayeredGraph, monitor)`: lays out each connected component with the network
    /// simplex algorithm, then puts the nodes into the layers it found.
    fn process(&mut self, g: &mut LGraphArena, the_layered_graph: GraphId) -> Result<(), ElkError> {
        let layered_graph = the_layered_graph;
        let thoroughness =
            g[the_layered_graph].props.get(LayeredOptions::THOROUGHNESS) * ITER_LIMIT_FACTOR;

        let the_nodes = g[layered_graph].layerless_nodes.clone();
        if the_nodes.is_empty() {
            return Ok(());
        }

        // layer graph, each connected component separately
        let connected_components = self.connected_components(g, &the_nodes);
        let mut previous_layering_node_counts: Option<Vec<i32>> = None;
        for conn_comp in &connected_components {
            // determine a limit on the number of iterations
            let iter_limit = thoroughness * ((conn_comp.len() as f64).sqrt() as i32);

            let mut graph = initialize(g, conn_comp);

            // execute the network simplex algorithm on the (sub-)graph
            NetworkSimplex::for_graph(&mut graph)
                .with_iteration_limit(iter_limit)
                .with_previous_layering(previous_layering_node_counts.clone())
                .with_balancing(true)
                .execute();

            // the layers are store in the NNode's layer field.
            for &n_node in &graph.nodes {
                let n = graph.node(n_node);
                // add additional layers to match required number
                while g[layered_graph].layers.len() as i32 <= n.layer {
                    let layer = g.new_layer(layered_graph);
                    let size = g[layered_graph].layers.len();
                    g[layered_graph].layers.insert(size, layer);
                }
                let l_node = n.origin.expect("a layered node");
                let layer = g[layered_graph].layers[n.layer as usize];
                g.node_set_layer(l_node, Some(layer));
            }

            if connected_components.len() > 1 {
                let counts = g[layered_graph]
                    .layers
                    .iter()
                    .map(|&l| g[l].nodes.len() as i32)
                    .collect();
                previous_layering_node_counts = Some(counts);
            }
        }

        // empty the list of unlayered nodes
        g[layered_graph].layerless_nodes.clear();

        // release the created resources
        self.component_nodes = Vec::new();
        self.node_visited = Vec::new();
        Ok(())
    }
}
