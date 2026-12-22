// Copyright (c) 2011, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/components/
// ComponentsProcessor.java. Changes: functions on the arena; the recursive depth-first search
// is an explicit stack visiting nodes in the same order; the graph placers for graphs with
// external ports (component groups, model order rows) are unsupported, since FlowCraft's
// graphs have none.

use super::component_ordering_strategy::ComponentOrderingStrategy;
use super::simple_row_graph_placer;
use crate::alg::layered::graph::{l_graph_util, GraphId, LGraphArena, NodeId, NodeType};
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::double;
use crate::java::util::{sort, EnumSet};

/// The graph placer `split` chose (`graphPlacer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GraphPlacer {
    SimpleRow,
}

/// `ComponentsProcessor`.
#[derive(Debug)]
pub struct ComponentsProcessor {
    graph_placer: GraphPlacer,
}

impl Default for ComponentsProcessor {
    fn default() -> Self {
        ComponentsProcessor {
            graph_placer: GraphPlacer::SimpleRow,
        }
    }
}

impl ComponentsProcessor {
    pub fn new() -> Self {
        Self::default()
    }

    /// `split(graph)`: one new graph per connected component, in the order a depth-first
    /// search from each layerless node in turn finds them, each with the graph's properties
    /// (unless components are not to be separated).
    pub fn split(&mut self, g: &mut LGraphArena, graph: GraphId) -> Result<Vec<GraphId>, ElkError> {
        self.graph_placer = GraphPlacer::SimpleRow;

        let separate = g[graph]
            .props
            .get_opt(LayeredOptions::SEPARATE_CONNECTED_COMPONENTS)
            .unwrap_or(true);
        let ext_ports = g[graph]
            .props
            .get(InternalProperties::GRAPH_PROPERTIES)
            .contains(GraphProperties::ExternalPorts);
        let ext_port_constraints = g[graph].props.get(LayeredOptions::PORT_CONSTRAINTS);
        let compatible_port_constraints = !ext_port_constraints.is_order_fixed();

        let mut result;
        if separate && (compatible_port_constraints || !ext_ports) {
            for node in g[graph].layerless_nodes.clone() {
                g[node].id = 0;
            }

            result = Vec::new();
            for node in g[graph].layerless_nodes.clone() {
                if let Some((component, ext_port_sides)) = dfs(g, node) {
                    let new_graph = g.new_graph();
                    let props = g[graph].props.clone();
                    g[new_graph].props.copy_properties(&props);
                    g[new_graph]
                        .props
                        .set(InternalProperties::EXT_PORT_CONNECTIONS, ext_port_sides);
                    let padding = g[graph].padding;
                    g[new_graph].padding.copy(&padding);
                    g[new_graph]
                        .props
                        .set_opt(LayeredOptions::NODE_SIZE_MINIMUM, None);

                    for n in component {
                        g[new_graph].layerless_nodes.push(n);
                        g.node_set_graph(n, Some(new_graph));
                    }
                    result.push(new_graph);
                }
            }

            if ext_ports {
                return Err(ElkError::unsupported(
                    "component placement for a graph with external ports",
                ));
            }
        } else {
            result = vec![graph];
        }

        if g[graph]
            .props
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_COMPONENTS)
            != ComponentOrderingStrategy::None
        {
            let orders: Vec<(GraphId, i32)> = result
                .iter()
                .map(|&c| (c, l_graph_util::get_minimal_model_order(g, c)))
                .collect();
            let mut keyed = orders;
            sort(&mut keyed, |a, b| double::compare_int(a.1, b.1));
            result = keyed.into_iter().map(|(c, _)| c).collect();
        }

        Ok(result)
    }

    /// `combine(components, target)`.
    pub fn combine(&self, g: &mut LGraphArena, components: &mut [GraphId], target: GraphId) {
        match self.graph_placer {
            GraphPlacer::SimpleRow => simple_row_graph_placer::combine(g, components, target),
        }
    }
}

/// `dfs(node, data)`: the nodes of `node`'s component, in the order the recursive search adds
/// them, with the sides of its external ports; `None` if `node` was visited already.
fn dfs(g: &mut LGraphArena, start: NodeId) -> Option<(Vec<NodeId>, EnumSet<PortSide>)> {
    if g[start].id != 0 {
        return None;
    }
    let mut component = Vec::new();
    let mut ext_port_sides = EnumSet::none_of();
    visit(g, start, &mut component, &mut ext_port_sides);
    Some((component, ext_port_sides))
}

fn visit(
    g: &mut LGraphArena,
    node: NodeId,
    component: &mut Vec<NodeId>,
    sides: &mut EnumSet<PortSide>,
) {
    // Recursion as in Java (`dfs(port2.getNode(), mutableData)` for each connected port), with
    // an explicit stack of pending neighbour lists so deep graphs do not overflow.
    let mut stack: Vec<(Vec<NodeId>, usize)> = Vec::new();
    let mut current = Some(node);
    loop {
        if let Some(n) = current.take() {
            if g[n].id == 0 {
                g[n].id = 1;
                component.push(n);
                if g[n].node_type == NodeType::ExternalPort {
                    sides.add(g[n].props.get(InternalProperties::EXT_PORT_SIDE));
                }
                let mut neighbours = Vec::new();
                for port1 in g[n].ports.clone() {
                    for port2 in g.port_connected_ports(port1) {
                        neighbours.push(g[port2].owner.expect("a port of a node"));
                    }
                }
                stack.push((neighbours, 0));
            }
        }
        let Some((neighbours, next)) = stack.last_mut() else {
            break;
        };
        if *next < neighbours.len() {
            current = Some(neighbours[*next]);
            *next += 1;
        } else {
            stack.pop();
        }
    }
}
