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
// ElkGraphLayoutTransferrer.java. Changes: functions on the layered graph arena and the ELK graph;
// applyLayoutNonMutating (not called by elkjs) is left out; external ports, nested graphs and
// COMPUTE_PADDING are unsupported (FlowCraft's graphs have none of them).

use crate::alg::layered::graph::{l_graph_util, EdgeId, GraphId, LGraphArena, NodeId, Origin};
use crate::alg::layered::intermediate::label_dummy_switcher as LabelDummySwitcher;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::node_flexibility::NodeFlexibility;
use crate::alg::layered::options::node_placement_strategy::NodePlacementStrategy;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::core::options::edge_routing::EdgeRouting;
use crate::core::options::size_constraint::SizeConstraint;
use crate::core::options::size_options::SizeOptions;
use crate::core::util::elk_util;
use crate::error::ElkError;
use crate::graph::elk_graph::ElkGraph;
use crate::java::util::EnumSet;

/// `ElkGraphLayoutTransferrer.applyLayout(lgraph)`: writes the layout of `lgraph` into the ELK
/// graph it was imported from.
pub fn apply_layout(
    g: &mut LGraphArena,
    elk: &mut ElkGraph,
    lgraph: GraphId,
) -> Result<(), ElkError> {
    let Some(Origin::ElkNode(parent_elk_node)) =
        g[lgraph].props.get_opt(InternalProperties::ORIGIN)
    else {
        return Ok(());
    };
    let parent_lnode = g[lgraph].parent_node;
    if parent_lnode.is_some() {
        return Err(ElkError::unsupported("nested graphs"));
    }

    let mut offset = g[lgraph].offset;
    let l_padding = g[lgraph].padding;
    offset.x += l_padding.left;
    offset.y += l_padding.top;

    let size_options = elk[parent_elk_node]
        .props
        .get(LayeredOptions::NODE_SIZE_OPTIONS);
    if size_options.contains(SizeOptions::ComputePadding) {
        return Err(ElkError::unsupported("node size option COMPUTE_PADDING"));
    }

    let mut edge_list: Vec<EdgeId> = Vec::new();

    for lnode in g[lgraph].layerless_nodes.clone() {
        match g[lnode].props.get_opt(InternalProperties::ORIGIN) {
            Some(Origin::ElkNode(_)) => apply_node_layout(g, elk, lnode, offset),
            Some(Origin::ElkPort(_)) => {
                return Err(ElkError::unsupported("external ports"));
            }
            _ => {}
        }

        for port in g[lnode].ports.clone() {
            for edge in g[port].outgoing_edges.clone() {
                let target_node = g[g[edge].target.expect("a target")].owner.expect("a node");
                if !l_graph_util::is_descendant(g, target_node, lnode) {
                    edge_list.push(edge);
                }
            }
        }
    }

    let routing = elk[parent_elk_node].props.get(LayeredOptions::EDGE_ROUTING);
    for ledge in edge_list {
        apply_edge_layout(g, elk, ledge, routing, offset, l_padding)?;
    }

    apply_parent_node_layout(g, elk, lgraph)?;
    Ok(())
}

/// `applyNodeLayout(lnode, offset)`.
fn apply_node_layout(g: &mut LGraphArena, elk: &mut ElkGraph, lnode: NodeId, offset: KVector) {
    let Some(Origin::ElkNode(elknode)) = g[lnode].props.get_opt(InternalProperties::ORIGIN) else {
        return;
    };

    let node_id = g[lnode]
        .props
        .get(LayeredOptions::CROSSING_MINIMIZATION_POSITION_ID);
    let layer_id = g[lnode].props.get(LayeredOptions::LAYERING_LAYER_ID);
    elk[elknode]
        .props
        .set(LayeredOptions::CROSSING_MINIMIZATION_POSITION_ID, node_id);
    elk[elknode]
        .props
        .set(LayeredOptions::LAYERING_LAYER_ID, layer_id);

    elk[elknode].shape.x = g[lnode].pos.x + offset.x;
    elk[elknode].shape.y = g[lnode].pos.y + offset.y;

    let lnode_graph = g.node_graph(lnode).expect("a node of a graph");
    if !elk[elknode]
        .props
        .get(LayeredOptions::NODE_SIZE_CONSTRAINTS)
        .is_empty()
        || g[lnode].nested_graph.is_some()
        || (g[lnode_graph]
            .props
            .get(LayeredOptions::NODE_PLACEMENT_STRATEGY)
            == NodePlacementStrategy::NetworkSimplex
            && NodeFlexibility::get_node_flexibility(g, lnode)
                .is_flexible_size_where_space_permits())
    {
        elk[elknode].shape.width = g[lnode].size.x;
        elk[elknode].shape.height = g[lnode].size.y;
    }

    // Ports of the input graph are rejected by the importer, so no port has an ELK origin.

    let node_has_label_placement = !g[lnode]
        .props
        .get(LayeredOptions::NODE_LABELS_PLACEMENT)
        .is_empty();
    for llabel in g[lnode].labels.clone() {
        if node_has_label_placement
            || !g[llabel]
                .props
                .get(LayeredOptions::NODE_LABELS_PLACEMENT)
                .is_empty()
        {
            if let Some(Origin::ElkLabel(elklabel)) =
                g[llabel].props.get_opt(InternalProperties::ORIGIN)
            {
                let l = &g[llabel];
                let shape = &mut elk[elklabel].shape;
                shape.width = l.size.x;
                shape.height = l.size.y;
                shape.x = l.pos.x;
                shape.y = l.pos.y;
            }
        }
    }
}

/// `applyEdgeLayout(ledge, routing, offset, additionalPadding)`.
fn apply_edge_layout(
    g: &mut LGraphArena,
    elk: &mut ElkGraph,
    ledge: EdgeId,
    routing: EdgeRouting,
    offset: KVector,
    _additional_padding: Spacing,
) -> Result<(), ElkError> {
    let Some(Origin::ElkEdge(elkedge)) = g[ledge].props.get_opt(InternalProperties::ORIGIN) else {
        return Ok(());
    };

    let mut edge_offset = offset;
    edge_offset.add(calculate_hierarchical_offset(g, ledge)?);

    let source = g[ledge].source.expect("a source");
    let target = g[ledge].target.expect("a target");
    let source_node = g[source].owner.expect("a node");
    let target_node = g[target].owner.expect("a node");
    let source_point = if l_graph_util::is_descendant(g, target_node, source_node) {
        return Err(ElkError::unsupported("an edge into a nested graph"));
    } else {
        g.port_absolute_anchor(source)
    };
    let mut target_point = g.port_absolute_anchor(target);
    if let Some(target_offset) = g[ledge].props.get_opt(InternalProperties::TARGET_OFFSET) {
        target_point.add(target_offset);
    }

    // The bend points of the layered edge itself get the end points and the offset.
    let bend_points = &mut g[ledge].bend_points;
    bend_points.add_first(source_point);
    bend_points.add_last(target_point);
    bend_points.offset(edge_offset);
    let bend_points = bend_points.clone();

    let section = elk.first_edge_section_reset(elkedge);
    let first_source = elk[elkedge].sources[0];
    let first_target = elk[elkedge].targets[0];
    elk[section].incoming_shape = Some(first_source);
    elk[section].outgoing_shape = Some(first_target);
    elk_util::apply_vector_chain(elk, &bend_points, section)?;

    for llabel in g[ledge].labels.clone() {
        let Some(Origin::ElkLabel(elklabel)) = g[llabel].props.get_opt(InternalProperties::ORIGIN)
        else {
            continue;
        };
        let l = &g[llabel];
        let shape = &mut elk[elklabel].shape;
        shape.width = l.size.x;
        shape.height = l.size.y;
        shape.x = l.pos.x + edge_offset.x;
        shape.y = l.pos.y + edge_offset.y;
        let include = l.props.get(LabelDummySwitcher::INCLUDE_LABEL);
        elk[elklabel]
            .props
            .set(LabelDummySwitcher::INCLUDE_LABEL, include);
    }

    // The property's default is an empty chain, which getProperty stores: never null.
    let junction_points = g[ledge].props.get_mut(LayeredOptions::JUNCTION_POINTS);
    junction_points.offset(edge_offset);
    let junction_points = junction_points.clone();
    elk[elkedge]
        .props
        .set(LayeredOptions::JUNCTION_POINTS, junction_points);

    if routing == EdgeRouting::Splines {
        elk[elkedge]
            .props
            .set(LayeredOptions::EDGE_ROUTING, EdgeRouting::Splines);
    } else {
        elk[elkedge]
            .props
            .set_opt(LayeredOptions::EDGE_ROUTING, None);
    }
    Ok(())
}

/// `calculateHierarchicalOffset(ledge)`: zero for an edge without a coordinate system origin.
fn calculate_hierarchical_offset(g: &LGraphArena, ledge: EdgeId) -> Result<KVector, ElkError> {
    if g[ledge]
        .props
        .get_opt(InternalProperties::COORDINATE_SYSTEM_ORIGIN)
        .is_some()
    {
        return Err(ElkError::unsupported("edges across hierarchy levels"));
    }
    Ok(KVector::new(0.0, 0.0))
}

/// `applyParentNodeLayout(lgraph)`.
fn apply_parent_node_layout(
    g: &mut LGraphArena,
    elk: &mut ElkGraph,
    lgraph: GraphId,
) -> Result<(), ElkError> {
    let Some(Origin::ElkNode(elknode)) = g[lgraph].props.get_opt(InternalProperties::ORIGIN) else {
        return Ok(());
    };
    let size_constraints_included_port_labels = elk[elknode]
        .props
        .get(LayeredOptions::NODE_SIZE_CONSTRAINTS)
        .contains(SizeConstraint::PortLabels);

    if g[lgraph].parent_node.is_none() {
        let graph_props = g[lgraph].props.get(InternalProperties::GRAPH_PROPERTIES);
        let actual_graph_size = g.actual_size(lgraph);
        if graph_props.contains(GraphProperties::ExternalPorts) {
            return Err(ElkError::unsupported("external ports"));
        } else if !elk[elknode]
            .props
            .get(LayeredOptions::NODE_SIZE_FIXED_GRAPH_SIZE)
        {
            elk_util::resize_node(
                elk,
                elknode,
                actual_graph_size.x,
                actual_graph_size.y,
                true,
                true,
            )?;
        }
    }

    if size_constraints_included_port_labels {
        elk[elknode].props.set(
            LayeredOptions::NODE_SIZE_CONSTRAINTS,
            EnumSet::of(&[SizeConstraint::PortLabels]),
        );
    } else {
        elk[elknode].props.set(
            LayeredOptions::NODE_SIZE_CONSTRAINTS,
            SizeConstraint::fixed(),
        );
    }
    Ok(())
}
