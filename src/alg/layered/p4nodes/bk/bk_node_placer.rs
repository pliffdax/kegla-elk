// Copyright (c) 2012, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p4nodes/bk/
// BKNodePlacer.java. Changes: no progress monitor, so the debug output (elkjs's monitor does not
// log) and getClasses, which only it calls, are left out; the neighbourhood information and the
// layouts are passed to the methods instead of being fields; the set of marked edges is GWT's
// HashSet keyed by each edge's identity hash and getBlocks's map GWT's LinkedHashMap keyed by
// each root's, drawn where Java hashes; Arrays.sort(double[]) is sort_doubles; unboxing a null
// Double throws NullPointerException as in elkjs, so process() returns that error.

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, NodeId, NodeType};
use crate::alg::layered::intermediate::intermediate_processor_strategy::IntermediateProcessorStrategy;
use crate::alg::layered::layered_phases::LayeredPhases;
use crate::alg::layered::options::fixed_alignment::FixedAlignment;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::p4nodes::bk::bk_aligned_layout::{
    idx, BKAlignedLayout, HDirection, VDirection,
};
use crate::alg::layered::p4nodes::bk::bk_aligner::{edge_key, BKAligner};
use crate::alg::layered::p4nodes::bk::bk_compactor::BKCompactor;
use crate::alg::layered::p4nodes::bk::neighborhood_information::NeighborhoodInformation;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::alg::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::error::ElkError;
use crate::java::lang::math;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{sort_doubles, HashSet, LinkedHashMap};

/// `getLayoutProcessorConfiguration(graph)`: `HIERARCHY_PROCESSING_ADDITIONS` for a graph with
/// external ports, else none.
pub fn layout_processor_configuration(
    g: &LGraphArena,
    graph: GraphId,
) -> Option<LayoutProcessorConfiguration> {
    if g[graph]
        .props
        .get(InternalProperties::GRAPH_PROPERTIES)
        .contains(GraphProperties::ExternalPorts)
    {
        let mut c = LayoutProcessorConfiguration::create();
        c.add_before(
            LayeredPhases::P5EdgeRouting,
            IntermediateProcessorStrategy::HierarchicalPortPositionProcessor,
        );
        Some(c)
    } else {
        None
    }
}

/// The minimum number of layers we need to have conflicts.
const MIN_LAYERS_FOR_CONFLICTS: usize = 3;

/// `BKNodePlacer`: node placement after Brandes and Köpf, extended to cope with ports, node sizes
/// and node margins: type 1 conflicts are marked, then for each of the four combinations of
/// directions the nodes are grouped into blocks, shifted inside them and the blocks placed, and
/// one layout is chosen (the smallest) or the four are balanced.
#[derive(Debug, Default)]
pub struct BKNodePlacer {
    /// `lGraph`.
    l_graph: Option<GraphId>,
    /// `markedEdges`: the edges involved in type 1 conflicts.
    marked_edges: HashSet<IdentityKey<EdgeId>>,
    /// `produceBalancedLayout`.
    produce_balanced_layout: bool,
}

impl BKNodePlacer {
    pub fn new() -> Self {
        Self::default()
    }

    /// `markConflicts(layeredGraph)`: marks every type 1 conflict (a non-inner segment crossing
    /// an inner segment, an inner segment being an edge between two long edge dummies), so that
    /// conflicts are later resolved in favour of long edges.
    fn mark_conflicts(
        &mut self,
        g: &LGraphArena,
        ni: &NeighborhoodInformation,
        layered_graph: GraphId,
    ) {
        let number_of_layers = g[layered_graph].layers.len();

        // Check if there are enough layers to detect conflicts
        if number_of_layers < MIN_LAYERS_FOR_CONFLICTS {
            return;
        }

        // We'll need the number of nodes in the different layers quite often in this method, so
        // save them up front
        let mut layer_size = vec![0usize; number_of_layers];
        for (layer_index, &layer) in g[layered_graph].layers.iter().enumerate() {
            layer_size[layer_index] = g[layer].nodes.len();
        }

        // The following call succeeds since there are at least 3 layers in the graph
        let mut layer_iterator = g[layered_graph].layers[2..].iter();
        for i in 1..number_of_layers - 1 {
            // The variable naming here follows the notation of the corresponding paper
            let current_layer = *layer_iterator.next().expect("a layer");
            let mut node_iterator = g[current_layer].nodes.iter();

            let mut k_0: i32 = 0;
            let mut l: usize = 0;

            for l_1 in 0..layer_size[i + 1] {
                // In the paper, l and i are indices for the layer and the position in the layer
                let v_l_i = *node_iterator.next().expect("a node"); // currentLayer.getNodes().get(l_1);

                if l_1 == (layer_size[i + 1] - 1)
                    || incident_to_inner_segment(g, ni, v_l_i, i as i32 + 1, i as i32)
                {
                    let mut k_1 = layer_size[i] as i32 - 1;
                    if incident_to_inner_segment(g, ni, v_l_i, i as i32 + 1, i as i32) {
                        let first = ni.left_neighbors[idx(g, v_l_i)][0].0;
                        k_1 = ni.node_index[idx(g, first)];
                    }

                    while l <= l_1 {
                        let v_l = g[current_layer].nodes[l];

                        if !incident_to_inner_segment(g, ni, v_l, i as i32 + 1, i as i32) {
                            for &(upper_neighbor, upper_edge) in &ni.left_neighbors[idx(g, v_l)] {
                                let k = ni.node_index[idx(g, upper_neighbor)];

                                if k < k_0 || k > k_1 {
                                    // Marked edge can't return null here, because the upper
                                    // neighbor relationship between v_l and upperNeighbor
                                    // enforces the existence of at least one edge between the
                                    // two nodes
                                    self.marked_edges.insert(edge_key(g, upper_edge));
                                }
                            }
                        }

                        l += 1;
                    }

                    k_0 = k_1;
                }
            }
        }
    }

    /// `createBalancedLayout(layouts, nodeCount)`: the median of the four layouts, aligned to
    /// the smallest one, inner shifts included.
    fn create_balanced_layout(
        &self,
        g: &LGraphArena,
        layouts: &[BKAlignedLayout],
        node_count: i32,
    ) -> Result<BKAlignedLayout, ElkError> {
        let l_graph = self.l_graph.expect("the graph");
        let no_of_layouts = layouts.len();
        let mut balanced = BKAlignedLayout::new(g, l_graph, node_count, None, None);
        let mut width = vec![0.0; no_of_layouts];
        let mut min = vec![0.0; no_of_layouts];
        let mut max = vec![0.0; no_of_layouts];
        let mut min_width_layout = 0;

        // Find the smallest layout
        for i in 0..no_of_layouts {
            min[i] = f64::from(i32::MAX);
            max[i] = f64::from(i32::MIN);
        }

        for i in 0..no_of_layouts {
            let bal = &layouts[i];
            width[i] = bal.layout_size(g)?;
            if width[min_width_layout] > width[i] {
                min_width_layout = i;
            }

            for &l in &g[l_graph].layers {
                for &n in &g[l].nodes {
                    let node_pos_y = bal.y_of(g, n)? + bal.inner_shift_of(g, n)?;
                    min[i] = math::min(min[i], node_pos_y);
                    max[i] = math::max(max[i], node_pos_y + g[n].size.y);
                }
            }
        }

        // Find the shift between the smallest and the four layouts
        let mut shift = vec![0.0; no_of_layouts];
        for i in 0..no_of_layouts {
            if layouts[i].vdir == Some(VDirection::Down) {
                shift[i] = min[min_width_layout] - min[i];
            } else {
                shift[i] = max[min_width_layout] - max[i];
            }
        }

        // Calculated y-coordinates for a balanced placement
        let mut calculated_ys = vec![0.0; no_of_layouts];
        for &layer in &g[l_graph].layers {
            for &node in &g[layer].nodes {
                for i in 0..no_of_layouts {
                    // it's important to include the innerShift here!
                    calculated_ys[i] =
                        layouts[i].y_of(g, node)? + layouts[i].inner_shift_of(g, node)? + shift[i];
                }

                sort_doubles(&mut calculated_ys);
                balanced.y[idx(g, node)] = Some((calculated_ys[1] + calculated_ys[2]) / 2.0);
                // since we include the inner shift in the calculation of a balanced y
                // coordinate we don't need it any more
                // note that after this step no further processing of the graph that
                // would include the inner shift is possible
                balanced.inner_shift[idx(g, node)] = Some(0.0);
            }
        }

        Ok(balanced)
    }
}

impl ILayoutProcessor for BKNodePlacer {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        self.l_graph = Some(layered_graph);

        // Precalculate some information that we require during the
        // following processes.
        let mut ni = NeighborhoodInformation::build_for(g, layered_graph);

        let (mut layouts, chosen) = self.place(g, &ni, layered_graph)?;

        // Apply calculated positions to nodes.
        for layer in g[layered_graph].layers.clone() {
            for node in g[layer].nodes.clone() {
                let chosen_layout = match &chosen {
                    Chosen::Balanced(b) => b,
                    Chosen::Layout(i) => &layouts[*i],
                };
                let y = chosen_layout.y_of(g, node)? + chosen_layout.inner_shift_of(g, node)?;
                g[node].pos.y = y;
            }
        }

        // cleanup
        for bal in layouts.iter_mut() {
            bal.cleanup();
        }
        ni.cleanup();
        self.marked_edges.clear();
        Ok(())
    }
}

/// The layout `process` chose: the balanced one, or one of the list.
enum Chosen {
    Balanced(BKAlignedLayout),
    Layout(usize),
}

impl BKNodePlacer {
    /// `process` from after the neighbourhood information to the choice of a layout, which only
    /// reads the graph: the layouts and the one chosen.
    fn place(
        &mut self,
        g: &LGraphArena,
        ni: &NeighborhoodInformation,
        layered_graph: GraphId,
    ) -> Result<(Vec<BKAlignedLayout>, Chosen), ElkError> {
        // a balanced layout is desired if
        //  a) no specific alignment is set and straight edges are not desired
        //  b) a balanced alignment is enforced
        let align = g[layered_graph]
            .props
            .get(LayeredOptions::NODE_PLACEMENT_BK_FIXED_ALIGNMENT);
        let favor_straight_edges = g[layered_graph]
            .props
            .get_opt(LayeredOptions::NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES)
            .expect("favorStraightEdges, which the graph configurator sets");
        self.produce_balanced_layout = (align == FixedAlignment::None && !favor_straight_edges)
            || align == FixedAlignment::Balanced;

        // Phase which marks type 1 conflicts, no difference between the directions so only
        // one run is required.
        self.mark_conflicts(g, ni, layered_graph);

        // Initialize four layouts which result from the two possible directions respectively.
        let node_count = ni.node_count;
        let new_layout =
            |vdir, hdir| BKAlignedLayout::new(g, layered_graph, node_count, Some(vdir), Some(hdir));
        let mut layouts: Vec<BKAlignedLayout> = Vec::with_capacity(4);
        match g[layered_graph]
            .props
            .get(LayeredOptions::NODE_PLACEMENT_BK_FIXED_ALIGNMENT)
        {
            FixedAlignment::Leftdown => {
                layouts.push(new_layout(VDirection::Down, HDirection::Left));
            }
            FixedAlignment::Leftup => {
                layouts.push(new_layout(VDirection::Up, HDirection::Left));
            }
            FixedAlignment::Rightdown => {
                layouts.push(new_layout(VDirection::Down, HDirection::Right));
            }
            FixedAlignment::Rightup => {
                layouts.push(new_layout(VDirection::Up, HDirection::Right));
            }
            _ => {
                let leftdown = new_layout(VDirection::Down, HDirection::Left);
                let leftup = new_layout(VDirection::Up, HDirection::Left);
                let rightdown = new_layout(VDirection::Down, HDirection::Right);
                let rightup = new_layout(VDirection::Up, HDirection::Right);
                layouts.push(rightdown);
                layouts.push(rightup);
                layouts.push(leftdown);
                layouts.push(leftup);
            }
        }

        let aligner = BKAligner::new(layered_graph);
        for bal in layouts.iter_mut() {
            // Phase which determines the nodes' memberships in blocks. This happens in four
            // different ways, either from processing the nodes from the first layer to the last
            // or vice versa.
            aligner.vertical_alignment(g, ni, bal, &self.marked_edges);

            // Additional phase which is not included in the original Brandes-Koepf Algorithm.
            // It makes sure that the connected ports within a block are aligned to avoid
            // unnecessary bend points. Also, the required size of each block is determined.
            aligner.inside_block_shift(g, bal)?;
        }

        let mut compacter = BKCompactor::new(g, layered_graph);
        for bal in layouts.iter_mut() {
            // This phase determines the y coordinates of the blocks and thus the vertical
            // coordinates of all nodes.
            compacter.horizontal_compaction(g, ni, bal)?;
        }

        // Choose a layout from the four calculated layouts. Layouts that contain errors are
        // skipped. The layout with the smallest size is selected. If more than one smallest
        // layout exists, the first one of the competing layouts is selected.

        // If layout options chose to use the balanced layout, it is calculated and added here.
        // If it is broken for any reason, one of the four other layouts is selected by the
        // given criteria.
        if self.produce_balanced_layout {
            let balanced = self.create_balanced_layout(g, &layouts, ni.node_count)?;
            if check_order_constraint(g, layered_graph, &balanced)? {
                return Ok((layouts, Chosen::Balanced(balanced)));
            }
        }

        // Either if no balanced layout is requested, or, if the balanced layout
        // violates order constraints, pick the one with the smallest height
        let mut chosen_layout: Option<usize> = None;
        for (i, bal) in layouts.iter().enumerate() {
            if check_order_constraint(g, layered_graph, bal)? {
                let take = match chosen_layout {
                    None => true,
                    Some(c) => layouts[c].layout_size(g)? > bal.layout_size(g)?,
                };
                if take {
                    chosen_layout = Some(i);
                }
            }
        }

        // If no layout is correct (which should never happen but is not strictly impossible),
        // the RIGHTDOWN layout is chosen by default (there has to be at least one layout in the
        // list).
        let chosen = chosen_layout.unwrap_or(0);
        Ok((layouts, Chosen::Layout(chosen)))
    }
}

/// `incidentToInnerSegment(node, layer1, layer2)`: whether `node`, in layer `layer1`, is part of
/// a long edge coming from layer `layer2` (left of it).
fn incident_to_inner_segment(
    g: &LGraphArena,
    ni: &NeighborhoodInformation,
    node: NodeId,
    layer1: i32,
    layer2: i32,
) -> bool {
    if g[node].node_type == NodeType::LongEdge {
        for edge in g.node_incoming_edges(node) {
            let source_node = g[g[edge].source.expect("a source")].owner.expect("a node");
            let source_node_type = g[source_node].node_type;

            if source_node_type == NodeType::LongEdge
                && ni.layer_index[g[g[source_node].layer.expect("a layer")].id as usize] == layer2
                && ni.layer_index[g[g[node].layer.expect("a layer")].id as usize] == layer1
            {
                return true;
            }
        }
    }
    false
}

/// `getEdge(source, target)`: an edge between the two nodes, if any.
pub(crate) fn get_edge(g: &LGraphArena, source: NodeId, target: NodeId) -> Option<EdgeId> {
    for edge in g.node_connected_edges(source) {
        let edge_target = g[g[edge].target.expect("a target")].owner;
        let edge_source = g[g[edge].source.expect("a source")].owner;
        if edge_target == Some(target) || edge_source == Some(target) {
            return Some(edge);
        }
    }

    None
}

/// `getBlocks(bal)`: every block of a layout, by root, in the order of the roots' first nodes.
pub(crate) fn get_blocks(
    g: &LGraphArena,
    bal: &BKAlignedLayout,
) -> LinkedHashMap<IdentityKey<NodeId>, Vec<NodeId>> {
    let mut blocks: LinkedHashMap<IdentityKey<NodeId>, Vec<NodeId>> = LinkedHashMap::new();

    for &layer in &g[bal.layered_graph].layers {
        for &node in &g[layer].nodes {
            let root = bal.root_of(g, node);
            blocks
                .get_or_insert_with(g.node_key(root), Vec::new)
                .push(node);
        }
    }

    blocks
}

/// `checkOrderConstraint(layeredGraph, bal, monitor)`: whether every node is placed in its
/// layer's order and no two nodes overlap.
fn check_order_constraint(
    g: &LGraphArena,
    layered_graph: GraphId,
    bal: &BKAlignedLayout,
) -> Result<bool, ElkError> {
    // Flag indicating whether the layout is feasible or not
    let mut feasible = true;

    // Iterate over the layers
    for &layer in &g[layered_graph].layers {
        // Current Y position in the layer
        let mut pos = f64::NEG_INFINITY;

        // Iterate through the layer's nodes
        for &node in &g[layer].nodes {
            // For the layout to be correct, both the node's top border and its bottom border
            // must be beyond the current position in the layer
            let top = bal.y_of(g, node)? + bal.inner_shift_of(g, node)? - g[node].margin.top;
            let bottom = bal.y_of(g, node)?
                + bal.inner_shift_of(g, node)?
                + g[node].size.y
                + g[node].margin.bottom;

            if top > pos && bottom > pos {
                // Update the position inside the layer
                pos = bal.y_of(g, node)?
                    + bal.inner_shift_of(g, node)?
                    + g[node].size.y
                    + g[node].margin.bottom;
            } else {
                // We've found an overlap
                feasible = false;
                break;
            }
        }

        // Don't bother continuing if we've already determined that the layout is infeasible
        if !feasible {
            break;
        }
    }

    Ok(feasible)
}
