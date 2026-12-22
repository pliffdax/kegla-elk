// Copyright (c) 2015, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/transform/
// ElkGraphImporter.java. Changes: functions on the ELK graph and the layered graph arena; the
// element map is a vector indexed by ELK node; only the flat import of FlowCraft's input form is
// ported (ports, external ports, hierarchy, inside self loops, the spacing base value and the
// interactive bend points are unsupported); the inside node label padding of a graph is
// computed for a graph without labels (zero), and a graph with labels is unsupported; every
// node, port, edge and label made is given its id in the corpus's trace (crate::trace::dump).

use crate::alg::layered::components::component_ordering_strategy::ComponentOrderingStrategy;
use crate::alg::layered::graph::{l_graph_util, GraphId, LGraphArena, LabelId, NodeId, Origin};
use crate::alg::layered::options::crossing_minimization_strategy::CrossingMinimizationStrategy;
use crate::alg::layered::options::cycle_breaking_strategy::CycleBreakingStrategy;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::layering_strategy::LayeringStrategy;
use crate::alg::layered::options::node_placement_strategy::NodePlacementStrategy;
use crate::alg::layered::options::node_promotion_strategy::NodePromotionStrategy;
use crate::alg::layered::options::ordering_strategy::OrderingStrategy;
use crate::alg::layered::options::port_type::PortType;
use crate::core::labels::label_management_options as LabelManagementOptions;
use crate::core::math::spacing::Spacing;
use crate::core::options::direction::Direction;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::core::options::hierarchy_handling::HierarchyHandling;
use crate::core::options::port_constraints::PortConstraints;
use crate::error::ElkError;
use crate::graph::elk_graph::ElkElement;
use crate::graph::elk_graph::{ElkEdgeId, ElkGraph, ElkLabelId, ElkNodeId, ElkShape};
use crate::java::util::HashSet;
use crate::trace::dump::TraceId;

/// `ElkGraphImporter`: the layered graph of an ELK graph.
pub struct ElkGraphImporter<'a> {
    elk: &'a mut ElkGraph,
    /// `nodeAndPortMap`, for nodes: the layered node of each ELK node.
    node_map: Vec<Option<NodeId>>,
}

impl<'a> ElkGraphImporter<'a> {
    pub fn new(elk: &'a mut ElkGraph) -> Self {
        let n = elk.nodes.len();
        ElkGraphImporter {
            elk,
            node_map: vec![None; n],
        }
    }

    /// `importGraph(elkgraph)`: a new arena with the layered graph of `elkgraph`.
    pub fn import_graph(
        &mut self,
        elkgraph: ElkNodeId,
    ) -> Result<(LGraphArena, GraphId), ElkError> {
        let mut g = LGraphArena::new(self.elk.hashes.clone());
        let top_level_graph = self.create_lgraph(&mut g, elkgraph)?;

        if !self.elk[elkgraph].ports.is_empty() {
            return Err(ElkError::unsupported("ports of the graph (external ports)"));
        }

        // checkExternalPorts: a graph without ports has neither external ports nor hyperedges.

        if !self.elk[elkgraph]
            .props
            .get(LayeredOptions::NODE_SIZE_CONSTRAINTS)
            .is_empty()
            && self.elk[elkgraph].parent.is_some()
        {
            return Err(ElkError::unsupported("the minimum size of a nested graph"));
        }

        if g[top_level_graph]
            .props
            .get(LayeredOptions::PARTITIONING_ACTIVATE)
        {
            g[top_level_graph]
                .props
                .get_mut(InternalProperties::GRAPH_PROPERTIES)
                .add(GraphProperties::Partitions);
        }

        if g[top_level_graph]
            .props
            .has(LayeredOptions::SPACING_BASE_VALUE)
        {
            return Err(ElkError::unsupported("elk.layered.spacing.baseValue"));
        }

        if self.elk[elkgraph]
            .props
            .get(LayeredOptions::HIERARCHY_HANDLING)
            == HierarchyHandling::IncludeChildren
        {
            return Err(ElkError::unsupported("hierarchy handling INCLUDE_CHILDREN"));
        }
        self.import_flat_graph(&mut g, elkgraph, top_level_graph)?;

        Ok((g, top_level_graph))
    }

    /// `importFlatGraph(elkgraph, lgraph)`.
    fn import_flat_graph(
        &mut self,
        g: &mut LGraphArena,
        elkgraph: ElkNodeId,
        lgraph: GraphId,
    ) -> Result<(), ElkError> {
        let mut index: i32 = 0;
        let mut cb_group_model_orders: HashSet<i32> = HashSet::new();
        for child in self.elk[elkgraph].children.clone() {
            if !self.elk[child].props.get(LayeredOptions::NO_LAYOUT) {
                if self.needs_model_order(child) {
                    self.elk[child]
                        .props
                        .set(InternalProperties::MODEL_ORDER, index);
                    index += 1;
                    if self.elk[child].props.has(
                        LayeredOptions::CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CYCLE_BREAKING_ID,
                    ) {
                        cb_group_model_orders.insert(
                            self.elk[child]
                                .props
                                .get(LayeredOptions::CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CYCLE_BREAKING_ID),
                        );
                    }
                }
                self.transform_node(g, child, lgraph)?;
            }
        }

        g[lgraph]
            .props
            .set(InternalProperties::MAX_MODEL_ORDER_NODES, index);
        g[lgraph].props.set(
            InternalProperties::CB_NUM_MODEL_ORDER_GROUPS,
            cb_group_model_orders.len() as i32,
        );

        index = 0;
        for elkedge in self.elk[elkgraph].contained_edges.clone() {
            if self.needs_model_order_based_on_parent(elkgraph) {
                self.elk[elkedge]
                    .props
                    .set(InternalProperties::MODEL_ORDER, index);
                index += 1;
            }
            let source = self
                .elk
                .source_node(elkedge)
                .map_err(ElkError::illegal_argument)?;
            let target = self
                .elk
                .target_node(elkedge)
                .map_err(ElkError::illegal_argument)?;

            let enable_inside_self_loops = self.elk[source]
                .props
                .get(LayeredOptions::INSIDE_SELF_LOOPS_ACTIVATE);
            let is_to_be_laid_out = !self.elk[elkedge].props.get(LayeredOptions::NO_LAYOUT);
            let is_inside_self_loop = enable_inside_self_loops
                && self.elk.is_selfloop(elkedge)
                && self.elk[elkedge]
                    .props
                    .get(LayeredOptions::INSIDE_SELF_LOOPS_YO);
            let source_parent = self.elk[source].parent;
            let target_parent = self.elk[target].parent;
            let connects_siblings =
                source_parent == Some(elkgraph) && source_parent == target_parent;
            let connects_to_graph = (source_parent == Some(elkgraph) && target == elkgraph)
                ^ (target_parent == Some(elkgraph) && source == elkgraph);

            if is_to_be_laid_out && !is_inside_self_loop && (connects_to_graph || connects_siblings)
            {
                if connects_to_graph {
                    return Err(ElkError::unsupported(
                        "an edge between the graph and a child",
                    ));
                }
                self.transform_edge(g, elkedge, elkgraph, lgraph)?;
            } else if is_inside_self_loop {
                return Err(ElkError::unsupported("inside self loops"));
            }
        }
        // elkgraph.getParent() is null for the graph FlowCraft lays out.
        Ok(())
    }

    /// `needsModelOrder(child)`.
    fn needs_model_order(&self, child: ElkNodeId) -> bool {
        let elkgraph = self.elk[child].parent.expect("a child node");
        self.needs_model_order_based_on_parent(elkgraph)
            && !self.elk[child]
                .props
                .get(LayeredOptions::CONSIDER_MODEL_ORDER_NO_MODEL_ORDER)
    }

    /// `needsModelOrderBasedOnParent(elkgraph)`.
    fn needs_model_order_based_on_parent(&self, elkgraph: ElkNodeId) -> bool {
        let p = &self.elk[elkgraph].props;
        let cycle_breaking = p.get(LayeredOptions::CYCLE_BREAKING_STRATEGY);
        let model_order_cycle_breaking = matches!(
            cycle_breaking,
            CycleBreakingStrategy::ModelOrder
                | CycleBreakingStrategy::BfsNodeOrder
                | CycleBreakingStrategy::DfsNodeOrder
                | CycleBreakingStrategy::GreedyModelOrder
                | CycleBreakingStrategy::SccConnectivity
                | CycleBreakingStrategy::SccNodeType
        );
        let layering = p.get(LayeredOptions::LAYERING_STRATEGY);
        let promotion = p.get(LayeredOptions::LAYERING_NODE_PROMOTION_STRATEGY);
        let model_order_layering = layering == LayeringStrategy::BfModelOrder
            || layering == LayeringStrategy::DfModelOrder
            || promotion == NodePromotionStrategy::ModelOrderLeftToRight
            || promotion == NodePromotionStrategy::ModelOrderRightToLeft;
        let model_order_crossing_minimization = p
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_STRATEGY)
            != OrderingStrategy::None
            || p.get(LayeredOptions::CROSSING_MINIMIZATION_FORCE_NODE_MODEL_ORDER)
            || p.get(LayeredOptions::CONSIDER_MODEL_ORDER_COMPONENTS)
                != ComponentOrderingStrategy::None
            || p.get(LayeredOptions::CONSIDER_MODEL_ORDER_CROSSING_COUNTER_NODE_INFLUENCE) != 0.0
            || p.get(LayeredOptions::CONSIDER_MODEL_ORDER_CROSSING_COUNTER_PORT_INFLUENCE) != 0.0;
        model_order_cycle_breaking || model_order_layering || model_order_crossing_minimization
    }

    /// `createLGraph(elkgraph)`.
    fn create_lgraph(
        &mut self,
        g: &mut LGraphArena,
        elkgraph: ElkNodeId,
    ) -> Result<GraphId, ElkError> {
        let lgraph = g.new_graph();
        let props = self.elk[elkgraph].props.clone();
        g[lgraph].props.copy_properties(&props);
        if g[lgraph].props.get(LayeredOptions::DIRECTION) == Direction::Undefined {
            let direction = l_graph_util::get_direction(g, lgraph);
            g[lgraph].props.set(LayeredOptions::DIRECTION, direction);
        }

        if g[lgraph]
            .props
            .get_opt(LabelManagementOptions::LABEL_MANAGER)
            .is_none()
        {
            // The root container's label manager: the ELK graph's root is node 0.
            let root = ElkNodeId(0);
            let manager = self.elk[root]
                .props
                .get_opt(LabelManagementOptions::LABEL_MANAGER);
            g[lgraph]
                .props
                .set_opt(LabelManagementOptions::LABEL_MANAGER, manager);
        }

        g[lgraph]
            .props
            .set(InternalProperties::ORIGIN, Origin::ElkNode(elkgraph));
        g[lgraph].props.set(
            InternalProperties::GRAPH_PROPERTIES,
            crate::java::util::EnumSet::none_of(),
        );

        let node_label_padding = compute_inside_node_label_padding(self.elk, elkgraph)?;
        let node_padding = *g[lgraph].props.get_mut(LayeredOptions::PADDING);

        let l_padding = &mut g[lgraph].padding;
        l_padding.add(&node_padding);
        l_padding.add(&node_label_padding);

        Ok(lgraph)
    }

    /// `transformNode(elknode, lgraph)`.
    fn transform_node(
        &mut self,
        g: &mut LGraphArena,
        elknode: ElkNodeId,
        lgraph: GraphId,
    ) -> Result<NodeId, ElkError> {
        let lnode = g.new_node(lgraph);
        g[lnode].trace_id = TraceId::Input(ElkElement::Node(elknode));
        let props = self.elk[elknode].props.clone();
        g[lnode].props.copy_properties(&props);
        g[lnode]
            .props
            .set(InternalProperties::ORIGIN, Origin::ElkNode(elknode));

        let shape = self.elk[elknode].shape;
        g[lnode].size.x = shape.width;
        g[lnode].size.y = shape.height;
        g[lnode].pos.x = shape.x;
        g[lnode].pos.y = shape.y;

        g[lgraph].layerless_nodes.push(lnode);
        // nodeAndPortMap.put(elknode, lnode) hashes the ELK node.
        self.elk[elknode].hash.get(&self.elk.hashes);
        self.node_map[elknode.index()] = Some(lnode);

        if !self.elk[elknode].children.is_empty()
            || self.elk[elknode]
                .props
                .get(LayeredOptions::INSIDE_SELF_LOOPS_ACTIVATE)
        {
            g[lnode].props.set(InternalProperties::COMPOUND_NODE, true);
        }

        let port_constraints = g[lnode].props.get(LayeredOptions::PORT_CONSTRAINTS);
        if port_constraints == PortConstraints::Undefined {
            g[lnode]
                .props
                .set(LayeredOptions::PORT_CONSTRAINTS, PortConstraints::Free);
        } else if port_constraints != PortConstraints::Free {
            g[lgraph]
                .props
                .get_mut(InternalProperties::GRAPH_PROPERTIES)
                .add(GraphProperties::NonFreePorts);
        }

        if !self.elk[elknode].ports.is_empty() {
            return Err(ElkError::unsupported("ports in the input graph"));
        }

        for elklabel in self.elk[elknode].labels.clone() {
            if self.is_label_to_import(elklabel) {
                let llabel = self.transform_label(g, elklabel);
                g[lnode].labels.push(llabel);
            }
        }

        if g[lnode].props.get(LayeredOptions::COMMENT_BOX) {
            g[lgraph]
                .props
                .get_mut(InternalProperties::GRAPH_PROPERTIES)
                .add(GraphProperties::Comments);
        }

        if g[lnode].props.get(LayeredOptions::HYPERNODE) {
            let graph_properties = g[lgraph]
                .props
                .get_mut(InternalProperties::GRAPH_PROPERTIES);
            graph_properties.add(GraphProperties::Hypernodes);
            graph_properties.add(GraphProperties::Hyperedges);
            g[lnode]
                .props
                .set(LayeredOptions::PORT_CONSTRAINTS, PortConstraints::Free);
        }

        Ok(lnode)
    }

    fn is_label_to_import(&self, elklabel: ElkLabelId) -> bool {
        let l = &self.elk[elklabel];
        !l.props.get(LayeredOptions::NO_LAYOUT) && l.text.as_deref().is_some_and(|t| !t.is_empty())
    }

    /// `transformEdge(elkedge, elkparent, lgraph)`.
    fn transform_edge(
        &mut self,
        g: &mut LGraphArena,
        elkedge: ElkEdgeId,
        _elkparent: ElkNodeId,
        lgraph: GraphId,
    ) -> Result<(), ElkError> {
        self.check_edge_validity(elkedge)?;

        let elk_source_shape = self.elk[elkedge].sources[0];
        let elk_target_shape = self.elk[elkedge].targets[0];
        if matches!(elk_source_shape, ElkShape::Port(_))
            || matches!(elk_target_shape, ElkShape::Port(_))
        {
            return Err(ElkError::unsupported("ports in the input graph"));
        }
        let elk_source_node = self
            .elk
            .connectable_shape_to_node(elk_source_shape)
            .expect("a node");
        let elk_target_node = self
            .elk
            .connectable_shape_to_node(elk_target_shape)
            .expect("a node");

        if !self.elk[elkedge].sections.is_empty() {
            return Err(ElkError::unsupported("edge sections in the input graph"));
        }

        let source_lnode = self.node_map[elk_source_node.index()];
        let target_lnode = self.node_map[elk_target_node.index()];
        let (Some(source_lnode), Some(target_lnode)) = (source_lnode, target_lnode) else {
            return Err(ElkError::unsupported(
                "an edge to a node that is not laid out (elk.noLayout)",
            ));
        };

        let ledge = g.new_edge();
        g[ledge].trace_id = TraceId::Input(ElkElement::Edge(elkedge));
        let props = self.elk[elkedge].props.clone();
        g[ledge].props.copy_properties(&props);
        g[ledge]
            .props
            .set(InternalProperties::ORIGIN, Origin::ElkEdge(elkedge));
        g[ledge]
            .props
            .set_opt(LayeredOptions::JUNCTION_POINTS, None);

        if source_lnode == target_lnode {
            g[lgraph]
                .props
                .get_mut(InternalProperties::GRAPH_PROPERTIES)
                .add(GraphProperties::SelfLoops);
        }

        let source_lport =
            l_graph_util::create_port(g, source_lnode, None, PortType::Output, lgraph)
                .map_err(ElkError::illegal_argument)?;
        let target_graph = g.node_graph(target_lnode).expect("a node of a graph");
        let target_lport =
            l_graph_util::create_port(g, target_lnode, None, PortType::Input, target_graph)
                .map_err(ElkError::illegal_argument)?;

        for (port, source) in [(source_lport, true), (target_lport, false)] {
            if g[port].trace_id == TraceId::Unassigned {
                g[port].trace_id = TraceId::EdgeEnd {
                    edge: elkedge,
                    source,
                };
            }
        }

        g.edge_set_source(ledge, Some(source_lport));
        g.edge_set_target(ledge, Some(target_lport));

        if g[source_lport].incoming_edges.len() > 1
            || g[source_lport].outgoing_edges.len() > 1
            || g[target_lport].incoming_edges.len() > 1
            || g[target_lport].outgoing_edges.len() > 1
        {
            g[lgraph]
                .props
                .get_mut(InternalProperties::GRAPH_PROPERTIES)
                .add(GraphProperties::Hyperedges);
        }

        for elklabel in self.elk[elkedge].labels.clone() {
            if self.is_label_to_import(elklabel) {
                let llabel = self.transform_label(g, elklabel);
                g[ledge].labels.push(llabel);

                match g[llabel].props.get(LayeredOptions::EDGE_LABELS_PLACEMENT) {
                    EdgeLabelPlacement::Head | EdgeLabelPlacement::Tail => {
                        g[lgraph]
                            .props
                            .get_mut(InternalProperties::GRAPH_PROPERTIES)
                            .add(GraphProperties::EndLabels);
                    }
                    EdgeLabelPlacement::Center => {
                        g[lgraph]
                            .props
                            .get_mut(InternalProperties::GRAPH_PROPERTIES)
                            .add(GraphProperties::CenterLabels);
                        g[llabel].props.set(
                            LayeredOptions::EDGE_LABELS_PLACEMENT,
                            EdgeLabelPlacement::Center,
                        );
                    }
                }
            }
        }

        let cross_min_strat = g[lgraph]
            .props
            .get(LayeredOptions::CROSSING_MINIMIZATION_STRATEGY);
        let node_place_strat = g[lgraph].props.get(LayeredOptions::NODE_PLACEMENT_STRATEGY);
        let _bend_points_required = cross_min_strat == CrossingMinimizationStrategy::Interactive
            || node_place_strat == NodePlacementStrategy::Interactive;
        // Without an edge section there are no original bend points to keep.
        Ok(())
    }

    /// `checkEdgeValidity(edge)`.
    fn check_edge_validity(&self, edge: ElkEdgeId) -> Result<(), ElkError> {
        if self.elk[edge].sources.is_empty() {
            Err(ElkError::unsupported_graph("Edges must have a source."))
        } else if self.elk[edge].targets.is_empty() {
            Err(ElkError::unsupported_graph("Edges must have a target."))
        } else if self.elk.is_hyperedge(edge) {
            Err(ElkError::unsupported_graph("Hyperedges are not supported."))
        } else {
            Ok(())
        }
    }

    /// `transformLabel(elklabel)`.
    fn transform_label(&mut self, g: &mut LGraphArena, elklabel: ElkLabelId) -> LabelId {
        let text = self.elk[elklabel].text.clone().unwrap_or_default();
        let new_label = g.new_label(text);
        g[new_label].trace_id = TraceId::Input(ElkElement::Label(elklabel));
        let props = self.elk[elklabel].props.clone();
        g[new_label].props.copy_properties(&props);
        g[new_label]
            .props
            .set(InternalProperties::ORIGIN, Origin::ElkLabel(elklabel));
        let shape = self.elk[elklabel].shape;
        g[new_label].size.x = shape.width;
        g[new_label].size.y = shape.height;
        g[new_label].pos.x = shape.x;
        g[new_label].pos.y = shape.y;
        new_label
    }
}

/// `NodeLabelAndSizeCalculator.computeInsideNodeLabelPadding(graph, node, Direction.RIGHT)` for
/// a node without labels: every label cell is empty, so the padding is zero. A graph with labels
/// needs the cell system of slice S5.
fn compute_inside_node_label_padding(elk: &ElkGraph, node: ElkNodeId) -> Result<Spacing, ElkError> {
    if elk[node].labels.is_empty() {
        Ok(Spacing::default())
    } else {
        Err(ElkError::unsupported("labels of the graph itself"))
    }
}
