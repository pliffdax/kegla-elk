// Copyright (c) 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// EndLabelSorter.java. Changes: functions on the arena; the progress monitor is left out; the
// node's END_LABELS is the cell system and port map EndLabelPreprocessor made (see
// end_label_preprocessor.rs). The HashMap from edges to label groups is GWT's, keyed by each
// edge's identity hash (drawn where Java hashes the edge), a label without END_LABEL_EDGE under
// the null key (hash code 0). A port with sortable labels but no label cell, a
// NullPointerException in Java, panics.

use crate::alg::layered::graph::l_graph_adapters::LLabelAdapter;
use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeId, NodeType, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::error::ElkError;
use crate::java::lang::double;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{sort, HashKey, HashMap, JavaHash};

/// `EndLabelSorter`: sorts the end labels of ports with several labelled edges so that they
/// follow the order of the edges.
#[derive(Debug, Default)]
pub struct EndLabelSorter;

impl ILayoutProcessor for EndLabelSorter {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        for node in g.layered_nodes(layered_graph) {
            if g[node].node_type == NodeType::Normal {
                process_node(g, node);
            }
        }

        Ok(())
    }
}

// Node Processing and Initialization

/// `processNode(node)`.
fn process_node(g: &mut LGraphArena, node: NodeId) {
    let mut initialize_method_called = false;

    if g[node].props.has(InternalProperties::END_LABELS) {
        let label_cell_map = g[node]
            .props
            .get_opt(InternalProperties::END_LABELS)
            .expect("end labels");

        // Iterate over all ports and check for each port if it requires its labels to be sorted
        for port in g[node].ports.clone() {
            if needs_sorting(g, port) {
                // Check if we need to initialize
                if !initialize_method_called {
                    let graph = g.node_graph(node).expect("a node in a graph");
                    initialize(g, graph);
                    initialize_method_called = true;
                }

                let key = g.port_key(port);
                let mut end_labels = label_cell_map.borrow_mut();
                let cell = *end_labels
                    .map
                    .get(&key)
                    .expect("java.lang.NullPointerException: a port's label cell");
                sort_port(g, end_labels.cells.label_cell_labels_mut(cell));
            }
        }
    }
}

/// `needsSorting(port)`: whether two or more of the port's edges have end labels at it.
fn needs_sorting(g: &LGraphArena, port: PortId) -> bool {
    let mut edges_with_end_labels = 0;

    for &in_edge in &g[port].incoming_edges {
        let head_labels = g[in_edge].labels.iter().any(|&label| {
            g[label].props.get(LayeredOptions::EDGE_LABELS_PLACEMENT) == EdgeLabelPlacement::Head
        });
        if head_labels {
            edges_with_end_labels += 1;
        }
    }

    for &out_edge in &g[port].outgoing_edges {
        let tail_labels = g[out_edge].labels.iter().any(|&label| {
            g[label].props.get(LayeredOptions::EDGE_LABELS_PLACEMENT) == EdgeLabelPlacement::Tail
        });
        if tail_labels {
            edges_with_end_labels += 1;
        }
    }

    edges_with_end_labels >= 2
}

/// `initialize(lGraph)`: ascending ids for nodes and ports.
fn initialize(g: &mut LGraphArena, l_graph: GraphId) {
    // Give nodes and ports ascending IDs
    let mut next_element_id = 0;
    for node in g.layered_nodes(l_graph) {
        g[node].id = next_element_id;
        next_element_id += 1;

        for port in g[node].ports.clone() {
            g[port].id = next_element_id;
            next_element_id += 1;
        }
    }
}

// Sorting

/// `sort(port, portLabelCell)`: the cell's labels, regrouped by edge in the comparator's order.
fn sort_port(g: &LGraphArena, port_label_cell_labels: &mut Vec<LLabelAdapter>) {
    let mut label_groups = create_label_groups(g, port_label_cell_labels);
    sort(&mut label_groups, |group1, group2| {
        label_group_comparator(g, group1, group2)
    });

    // Re-add the label cell's labels in the proper order. We directly access the cell's label list
    // here, which won't case the cell to recompute its size
    port_label_cell_labels.clear();
    for group in label_groups {
        port_label_cell_labels.extend(group.labels);
    }
}

/// A key of `edgeToGroupMap`: an edge by its identity hash, or null.
#[derive(Clone, Copy, Debug)]
struct EdgeKey(Option<IdentityKey<EdgeId>>);

impl JavaHash for EdgeKey {
    fn hash_key(&self) -> HashKey<'_> {
        match &self.0 {
            Some(key) => key.hash_key(),
            None => HashKey::Code(0),
        }
    }

    fn java_equals(&self, other: &Self) -> bool {
        self.0.map(|k| k.object) == other.0.map(|k| k.object)
    }
}

/// `createLabelGroups(portLabelCell)`.
fn create_label_groups(g: &LGraphArena, labels: &[LLabelAdapter]) -> Vec<LabelGroup> {
    let mut edge_to_group_map: HashMap<EdgeKey, LabelGroup> = HashMap::new();

    // Make sure every label is contained in a label group
    for &label in labels {
        let edge = label.props(g).get_opt(InternalProperties::END_LABEL_EDGE);
        let key = EdgeKey(edge.map(|e| IdentityKey::new(g[e].hash.get(&g.hashes), e)));

        // Create a new label group for the edge if we see it for the first time. Note that this
        // works even if the label didn't have an END_LABEL_EDGE property set
        if !edge_to_group_map.contains_key(&key) {
            edge_to_group_map.insert(key, LabelGroup::new(edge));
        }

        edge_to_group_map
            .get_mut(&key)
            .expect("a label group")
            .labels
            .push(label);
    }

    edge_to_group_map.values().cloned().collect()
}

/// `LabelGroup`: the labels of one edge.
#[derive(Clone, Debug)]
struct LabelGroup {
    edge: Option<EdgeId>,
    labels: Vec<LLabelAdapter>,
}

impl LabelGroup {
    /// `new LabelGroup(edge)`.
    fn new(edge: Option<EdgeId>) -> Self {
        LabelGroup {
            edge,
            labels: Vec::new(),
        }
    }
}

/// `LABEL_GROUP_COMPARATOR`.
fn label_group_comparator(g: &LGraphArena, group1: &LabelGroup, group2: &LabelGroup) -> i32 {
    let edge1 = group1
        .edge
        .expect("java.lang.NullPointerException: a label group without an edge");
    let edge2 = group2
        .edge
        .expect("java.lang.NullPointerException: a label group without an edge");
    let source = |e: EdgeId| g[e].source.expect("a source");
    let target = |e: EdgeId| g[e].target.expect("a target");

    // If they are not connected to the same source port, use the difference as a basis for the
    // comparison
    let source_port_diff = double::compare_int(g[source(edge1)].id, g[source(edge2)].id);
    if source_port_diff != 0 {
        return source_port_diff;
    }

    // They are connected to the same source port. Sort by target node, if that makes a
    // difference.
    let node_of = |p: PortId| g[p].owner.expect("a port of a node");
    let target_node_diff =
        double::compare_int(g[node_of(target(edge1))].id, g[node_of(target(edge2))].id);
    if target_node_diff != 0 {
        return target_node_diff;
    }

    // They are connected to the same source port and to the same target node. Compare target
    // ports, but backwards. Since western ports are ordered from bottom to top, not sorting
    // backwards would yield the opposite of our desires.
    double::compare_int(g[target(edge2)].id, g[target(edge1)].id)
}
