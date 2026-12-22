// Copyright (c) 2012, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// LabelDummySwitcher.java. Changes: functions on the arena; the progress monitor is left out;
// the EnumMap of label dummy infos is an array by the strategy's ordinal; LabelDummyInfo holds
// node ids. The left long edge dummies are kept in their gathering order and read reversed, as
// Guava's Lists.reverse view does, including its IndexOutOfBoundsException for a negative index
// ("index (-5) must not be negative", which elkjs reports when the long edge's leftmost layer
// lies right of its rightmost one); an index past the right dummies fails with GWT ArrayList's
// message. A label dummy without an incoming or outgoing edge, which Java answers with a
// NoSuchElementException, is not reached by the corpus and panics.

#![allow(non_camel_case_types)]

use crate::alg::layered::graph::{
    l_graph_util, GraphId, LGraphArena, LayerId, NodeId, NodeType, PortId,
};
use crate::alg::layered::options::center_edge_label_placement_strategy::CenterEdgeLabelPlacementStrategy;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::options::alignment::Alignment;
use crate::error::ElkError;
use crate::java::lang::math;
use crate::java::util::{sort, JavaEnum};
use crate::properties;

properties! {
    INCLUDE_LABEL: bool => include_label = false; "edgelabelcenterednessanalysis.includelabel"
}

/// `java.lang.IndexOutOfBoundsException`.
const INDEX_OUT_OF_BOUNDS_EXCEPTION: &str = "java.lang.IndexOutOfBoundsException";

/// `LabelDummySwitcher`: moves each label dummy to the layer its placement strategy chooses
/// among the layers its long edge spans, swapping it with the long edge dummy there.
#[derive(Debug, Default)]
pub struct LabelDummySwitcher {
    /// `layerWidths`: by layer id.
    layer_widths: Vec<f64>,
}

/// `LabelDummyInfo`: a label dummy with the long edge dummies of its edge.
#[derive(Debug)]
struct LabelDummyInfo {
    label_dummy: NodeId,
    placement_strategy: CenterEdgeLabelPlacementStrategy,
    /// `leftLongEdgeDummies` before `Lists.reverse`: from the label dummy leftwards.
    left_long_edge_dummies_gathered: Vec<NodeId>,
    right_long_edge_dummies: Vec<NodeId>,
    leftmost_layer_id: i32,
    rightmost_layer_id: i32,
}

impl LabelDummyInfo {
    /// `new LabelDummyInfo(labelDummy, defaultPlacementStrategy)`.
    fn new(
        g: &LGraphArena,
        label_dummy: NodeId,
        default_placement_strategy: CenterEdgeLabelPlacementStrategy,
    ) -> Self {
        let mut info = LabelDummyInfo {
            label_dummy,
            placement_strategy: default_placement_strategy,
            left_long_edge_dummies_gathered: Vec::new(),
            right_long_edge_dummies: Vec::new(),
            leftmost_layer_id: 0,
            rightmost_layer_id: 0,
        };

        // Gather long edge dummies that are part of the label dummy's edge and find the end layer
        // IDs
        info.gather_left_long_edge_dummies(g);
        info.gather_right_long_edge_dummies(g);

        let layer_id = |n: NodeId| g[g[n].layer.expect("a node in a layer")].id;
        info.leftmost_layer_id = match info.left_long_edge_dummies_gathered.last() {
            None => layer_id(label_dummy),
            Some(&first) => layer_id(first),
        };
        info.rightmost_layer_id = match info.right_long_edge_dummies.last() {
            None => layer_id(label_dummy),
            Some(&last) => layer_id(last),
        };

        // Check if the label wants to deviate from the default placement strategy
        for label in g[label_dummy]
            .props
            .get_opt(InternalProperties::REPRESENTED_LABELS)
            .expect("a label dummy's represented labels")
        {
            // Take the first override we can find
            if g[label]
                .props
                .has(LayeredOptions::EDGE_LABELS_CENTER_LABEL_PLACEMENT_STRATEGY)
            {
                info.placement_strategy = g[label]
                    .props
                    .get(LayeredOptions::EDGE_LABELS_CENTER_LABEL_PLACEMENT_STRATEGY);
                break;
            }
        }
        info
    }

    /// `gatherLeftLongEdgeDummies()`.
    fn gather_left_long_edge_dummies(&mut self, g: &LGraphArena) {
        let mut source = self.label_dummy;
        loop {
            source = first_predecessor(g, source);
            if g[source].node_type == NodeType::LongEdge {
                self.left_long_edge_dummies_gathered.push(source);
            }
            if g[source].node_type != NodeType::LongEdge {
                break;
            }
        }

        // The list is currently not in the order we would expect, so produce a reversed version
        // (read through left_long_edge_dummy)
    }

    /// `gatherRightLongEdgeDummies()`.
    fn gather_right_long_edge_dummies(&mut self, g: &LGraphArena) {
        let mut target = self.label_dummy;
        loop {
            target = first_successor(g, target);
            if g[target].node_type == NodeType::LongEdge {
                self.right_long_edge_dummies.push(target);
            }
            if g[target].node_type != NodeType::LongEdge {
                break;
            }
        }
    }

    /// `leftLongEdgeDummies.size()`.
    fn left_count(&self) -> i32 {
        self.left_long_edge_dummies_gathered.len() as i32
    }

    /// `leftLongEdgeDummies.get(index)` of the reversed view: Guava's `checkElementIndex`.
    fn left_long_edge_dummy(&self, index: i32) -> Result<NodeId, ElkError> {
        let size = self.left_count();
        if index < 0 {
            return Err(ElkError::java(
                INDEX_OUT_OF_BOUNDS_EXCEPTION,
                format!("index ({index}) must not be negative"),
            ));
        }
        if index >= size {
            return Err(ElkError::java(
                INDEX_OUT_OF_BOUNDS_EXCEPTION,
                format!("index ({index}) must be less than size ({size})"),
            ));
        }
        Ok(self.left_long_edge_dummies_gathered[(size - 1 - index) as usize])
    }

    /// `totalDummyCount()`.
    fn total_dummy_count(&self) -> i32 {
        self.rightmost_layer_id - self.leftmost_layer_id + 1
    }

    /// `ithDummyNode(i)`.
    fn ith_dummy_node(&self, i: i32) -> Result<NodeId, ElkError> {
        if i < self.left_count() {
            // The i-th dummy is a long edge dummy to the label dummy's left
            self.left_long_edge_dummy(i)
        } else if i == self.left_count() {
            // The i-th dummy is the label dummy itself
            Ok(self.label_dummy)
        } else {
            // the i-th dummy is a long edge dummy to the label dummy's right
            let index = i - self.left_count() - 1;
            let size = self.right_long_edge_dummies.len();
            self.right_long_edge_dummies
                .get(index as usize)
                .copied()
                .ok_or_else(|| {
                    ElkError::java(
                        INDEX_OUT_OF_BOUNDS_EXCEPTION,
                        format!("Index: {index}, Size: {size}"),
                    )
                })
        }
    }
}

/// `node.getIncomingEdges().iterator().next().getSource().getNode()`.
fn first_predecessor(g: &LGraphArena, node: NodeId) -> NodeId {
    let edge = g.node_incoming_edges(node)[0];
    let source = g[edge].source.expect("a source");
    g[source].owner.expect("a port of a node")
}

/// `node.getOutgoingEdges().iterator().next().getTarget().getNode()`.
fn first_successor(g: &LGraphArena, node: NodeId) -> NodeId {
    let edge = g.node_outgoing_edges(node)[0];
    let target = g[edge].target.expect("a target");
    g[target].owner.expect("a port of a node")
}

impl ILayoutProcessor for LabelDummySwitcher {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        // The default placement strategy to be assumed if no more specific strategy is
        let default_placement_strategy = g[layered_graph]
            .props
            .get(LayeredOptions::EDGE_LABELS_CENTER_LABEL_PLACEMENT_STRATEGY);

        // Assign layer IDs
        assign_ids_to_layers(g, layered_graph);

        // Collect label dummy infos by placement strategy
        let mut label_dummy_infos =
            gather_label_dummy_infos(g, layered_graph, default_placement_strategy);

        // If at least one width-based strategy is active, calculate layers widths. After this
        // point, layer widths are either all zero or equal to each layer's widest non-dummy node
        self.layer_widths = vec![0.0; g[layered_graph].layers.len()];

        for &strategy in CenterEdgeLabelPlacementStrategy::VALUES {
            if strategy.uses_label_size_information()
                && !label_dummy_infos[strategy.ordinal()].is_empty()
            {
                // We have found an active width-based strategy
                self.calculate_layer_widths(g, layered_graph);
                break;
            }
        }

        // Work through the non-width-based strategies first. They might change the width of
        // layers, which might influence size-based strategies later on
        for &strategy in CenterEdgeLabelPlacementStrategy::VALUES {
            if !strategy.uses_label_size_information() {
                self.process_strategy(g, &mut label_dummy_infos[strategy.ordinal()])?;
            }
        }

        // Now execute size-based strategies
        for &strategy in CenterEdgeLabelPlacementStrategy::VALUES {
            if strategy.uses_label_size_information() {
                self.process_strategy(g, &mut label_dummy_infos[strategy.ordinal()])?;
            }
        }

        // Reset data
        self.layer_widths = Vec::new();
        Ok(())
    }
}

/// `assignIdsToLayers(layeredGraph)`.
fn assign_ids_to_layers(g: &mut LGraphArena, layered_graph: GraphId) {
    for (layer_index, layer) in g[layered_graph].layers.clone().into_iter().enumerate() {
        g[layer].id = layer_index as i32;
    }
}

/// `gatherLabelDummyInfos(layeredGraph, defaultPlacementStrategy)`: the label dummies by
/// placement strategy (by its ordinal), in layer order.
fn gather_label_dummy_infos(
    g: &LGraphArena,
    layered_graph: GraphId,
    default_placement_strategy: CenterEdgeLabelPlacementStrategy,
) -> Vec<Vec<LabelDummyInfo>> {
    // Initialize the map with empty lists
    let mut infos: Vec<Vec<LabelDummyInfo>> = CenterEdgeLabelPlacementStrategy::VALUES
        .iter()
        .map(|_| Vec::new())
        .collect();

    // From the graph's nodes, filter out the label dummies and add them to the appropriate lists
    for label_dummy in g.layered_nodes(layered_graph) {
        if g[label_dummy].node_type == NodeType::Label {
            let dummy_info = LabelDummyInfo::new(g, label_dummy, default_placement_strategy);
            infos[dummy_info.placement_strategy.ordinal()].push(dummy_info);
        }
    }

    infos
}

impl LabelDummySwitcher {
    /// `calculateLayerWidths(layeredGraph)`.
    fn calculate_layer_widths(&mut self, g: &LGraphArena, layered_graph: GraphId) {
        for &layer in &g[layered_graph].layers {
            self.layer_widths[g[layer].id as usize] =
                l_graph_util::find_max_non_dummy_node_width(g, layer, false);
        }
    }

    /// `processStrategy(labelDummyInfos)`.
    fn process_strategy(
        &mut self,
        g: &mut LGraphArena,
        label_dummy_infos: &mut [LabelDummyInfo],
    ) -> Result<(), ElkError> {
        // There might not be anything to do for this strategy
        if label_dummy_infos.is_empty() {
            return Ok(());
        }

        // Check if the strategy has a special processing method
        if label_dummy_infos[0].placement_strategy
            == CenterEdgeLabelPlacementStrategy::SpaceEfficientLayer
        {
            self.compute_space_efficient_assignment(g, label_dummy_infos)?;
        } else {
            // Execute the strategy for each label dummy
            for label_dummy_info in label_dummy_infos.iter() {
                match label_dummy_info.placement_strategy {
                    CenterEdgeLabelPlacementStrategy::CenterLayer => {
                        let target = self.find_center_layer_target_id(g, label_dummy_info);
                        self.assign_layer(g, label_dummy_info, target)?;
                    }
                    CenterEdgeLabelPlacementStrategy::MedianLayer => {
                        let target = find_median_layer_target_id(label_dummy_info);
                        self.assign_layer(g, label_dummy_info, target)?;
                    }
                    CenterEdgeLabelPlacementStrategy::WidestLayer => {
                        let target = self.find_widest_layer_target_id(label_dummy_info);
                        self.assign_layer(g, label_dummy_info, target)?;
                    }
                    CenterEdgeLabelPlacementStrategy::HeadLayer => {
                        set_end_layer_node_alignment(g, label_dummy_info);
                        let target = find_end_layer_target_id(g, label_dummy_info, true);
                        self.assign_layer(g, label_dummy_info, target)?;
                    }
                    CenterEdgeLabelPlacementStrategy::TailLayer => {
                        set_end_layer_node_alignment(g, label_dummy_info);
                        let target = find_end_layer_target_id(g, label_dummy_info, false);
                        self.assign_layer(g, label_dummy_info, target)?;
                    }
                    CenterEdgeLabelPlacementStrategy::SpaceEfficientLayer => {}
                }

                update_long_edge_source_label_dummy_info(g, label_dummy_info);
            }
        }
        Ok(())
    }

    /// `findWidestLayerTargetId(labelDummyInfo)`.
    fn find_widest_layer_target_id(&self, label_dummy_info: &LabelDummyInfo) -> i32 {
        // Find the widest layer among those the long edge dummies are placed in
        let mut widest_layer_index = label_dummy_info.leftmost_layer_id;

        let mut index = widest_layer_index + 1;
        while index <= label_dummy_info.rightmost_layer_id {
            if self.layer_widths[index as usize] > self.layer_widths[widest_layer_index as usize] {
                widest_layer_index = index;
            }
            index += 1;
        }

        // Return the dummy node in the widest layer
        widest_layer_index
    }

    /// `findCenterLayerTargetId(labelDummyInfo)`.
    fn find_center_layer_target_id(
        &self,
        g: &LGraphArena,
        label_dummy_info: &LabelDummyInfo,
    ) -> i32 {
        // Sum up the widths of all the layers this thing spans
        let layer_width_sums = self.compute_layer_width_sums(g, label_dummy_info);

        // Find the first layer that exceeds half the width
        let threshold = layer_width_sums[layer_width_sums.len() - 1] / 2.0;

        for (i, &sum) in layer_width_sums.iter().enumerate() {
            if sum >= threshold {
                return label_dummy_info.leftmost_layer_id + i as i32;
            }
        }

        // This should actually not happen
        label_dummy_info.leftmost_layer_id + label_dummy_info.left_count()
    }

    /// `computeLayerWidthSums(labelDummyInfo)`.
    fn compute_layer_width_sums(
        &self,
        g: &LGraphArena,
        label_dummy_info: &LabelDummyInfo,
    ) -> Vec<f64> {
        // The minimum space that we think will be left between
        let lgraph = g
            .node_graph(label_dummy_info.label_dummy)
            .expect("a node in a graph");
        let edge_node_spacing = g[lgraph]
            .props
            .get(LayeredOptions::SPACING_EDGE_NODE_BETWEEN_LAYERS)
            * 2.0;
        let node_node_spacing = g[lgraph]
            .props
            .get(LayeredOptions::SPACING_NODE_NODE_BETWEEN_LAYERS);
        let min_space_between_layers = math::max(edge_node_spacing, node_node_spacing);

        // The array that will hold the accumulated widths
        let mut layer_width_sums = vec![0.0; label_dummy_info.total_dummy_count() as usize];

        let mut current_width_sum = -min_space_between_layers;
        let mut current_index = 0;

        let layer_id = |n: NodeId| g[g[n].layer.expect("a node in a layer")].id as usize;
        for &left_dummy in label_dummy_info
            .left_long_edge_dummies_gathered
            .iter()
            .rev()
        {
            current_width_sum += self.layer_widths[layer_id(left_dummy)] + min_space_between_layers;
            layer_width_sums[current_index] = current_width_sum;
            current_index += 1;
        }

        current_width_sum +=
            self.layer_widths[layer_id(label_dummy_info.label_dummy)] + min_space_between_layers;
        layer_width_sums[current_index] = current_width_sum;
        current_index += 1;

        for &right_dummy in &label_dummy_info.right_long_edge_dummies {
            current_width_sum +=
                self.layer_widths[layer_id(right_dummy)] + min_space_between_layers;
            layer_width_sums[current_index] = current_width_sum;
            current_index += 1;
        }

        layer_width_sums
    }

    /// `computeSpaceEfficientAssignment(labelDummyInfos)`.
    fn compute_space_efficient_assignment(
        &mut self,
        g: &mut LGraphArena,
        label_dummy_infos: &[LabelDummyInfo],
    ) -> Result<(), ElkError> {
        // We start by assigning all label dummies that only have a single layer to choose from or
        // that can be assigned to a layer large enough for them and removing them from our list
        let mut non_trivial_labels = self.perform_trivial_assignments(g, label_dummy_infos)?;
        if non_trivial_labels.is_empty() {
            return Ok(());
        }

        // The remaining labels are not as easy to assign. Sort descendingly by size.
        sort(&mut non_trivial_labels, |&info1, &info2| {
            crate::java::lang::double::compare(
                g[info2.label_dummy].size.x,
                g[info1.label_dummy].size.x,
            )
        });

        let label_count = non_trivial_labels.len();
        for label_index in 0..label_count {
            let target = self.find_potentially_widest_layer(g, &non_trivial_labels, label_index);
            self.assign_layer(g, non_trivial_labels[label_index], target)?;
        }
        Ok(())
    }

    /// `performTrivialAssignments(labelDummyInfos)`: the labels left to assign.
    fn perform_trivial_assignments<'a>(
        &mut self,
        g: &mut LGraphArena,
        label_dummy_infos: &'a [LabelDummyInfo],
    ) -> Result<Vec<&'a LabelDummyInfo>, ElkError> {
        let mut remaining_labels = Vec::with_capacity(label_dummy_infos.len());

        for label_dummy_info in label_dummy_infos {
            if label_dummy_info.leftmost_layer_id == label_dummy_info.rightmost_layer_id {
                // Assign to only available layer and remove from list
                self.assign_layer(g, label_dummy_info, label_dummy_info.leftmost_layer_id)?;
            } else if !self.assign_to_wider_layer(g, label_dummy_info)? {
                // Ending up here means that we didn't find a layer wide enough for the node
                remaining_labels.push(label_dummy_info);
            }
        }

        Ok(remaining_labels)
    }

    /// `assignToWiderLayer(labelDummyInfo)`.
    fn assign_to_wider_layer(
        &mut self,
        g: &mut LGraphArena,
        label_dummy_info: &LabelDummyInfo,
    ) -> Result<bool, ElkError> {
        // Check if the label dummy can be assigned a layer that already is at least as wide as
        // the dummy
        let dummy_width = g[label_dummy_info.label_dummy].size.x;
        let graph = g
            .node_graph(label_dummy_info.label_dummy)
            .expect("a node in a graph");
        let valid_layers: Vec<_> = g[graph].layers[label_dummy_info.leftmost_layer_id as usize
            ..(label_dummy_info.rightmost_layer_id + 1) as usize]
            .to_vec();

        for layer in valid_layers {
            if g[layer].size.x >= dummy_width {
                let id = g[layer].id;
                self.assign_layer(g, label_dummy_info, id)?;
                return Ok(true);
            }
        }

        // Ending up here means that we didn't find a layer wide enough for our label
        Ok(false)
    }

    /// `findPotentiallyWidestLayer(labelDummyInfos, labelIndex)`.
    fn find_potentially_widest_layer(
        &self,
        g: &LGraphArena,
        label_dummy_infos: &[&LabelDummyInfo],
        label_index: usize,
    ) -> i32 {
        let label_count = label_dummy_infos.len();
        let label_dummy_info = label_dummy_infos[label_index];
        let label_dummy_width = g[label_dummy_info.label_dummy].size.x;

        // Iterate over the label's valid layers
        let mut widest_layer_index = label_dummy_info.leftmost_layer_id;
        let mut widest_layer_width = 0.0;

        let mut layer = label_dummy_info.leftmost_layer_id;
        while layer <= label_dummy_info.rightmost_layer_id {
            // If the layer is already at least as large as the current label, simply return that
            // layer
            if label_dummy_width <= self.layer_widths[layer as usize] {
                return layer;
            }

            // The initial potential width is less wide than the label (otherwise we would have
            // already returned)
            let mut potential_width = self.layer_widths[layer as usize];

            // Find the largest unassigned label that is part of this layer
            let mut largest_unassigned_label: Option<&LabelDummyInfo> = None;
            for &curr_label_info in &label_dummy_infos[label_index + 1..label_count] {
                // Check if the label can be placed in the current layer
                if curr_label_info.leftmost_layer_id <= layer
                    && curr_label_info.rightmost_layer_id >= layer
                {
                    largest_unassigned_label = Some(curr_label_info);
                }
            }

            // Update layer's potential size
            if let Some(largest) = largest_unassigned_label {
                potential_width = math::max(potential_width, g[largest.label_dummy].size.x);
            }

            // Update widest layer (if there are multiple widest layers, we use the leftmost one)
            if potential_width > widest_layer_width {
                widest_layer_index = layer;
                widest_layer_width = potential_width;
            }
            layer += 1;
        }

        widest_layer_index
    }

    /// `assignLayer(labelDummyInfo, targetLayerIndex)`.
    fn assign_layer(
        &mut self,
        g: &mut LGraphArena,
        label_dummy_info: &LabelDummyInfo,
        target_layer_index: i32,
    ) -> Result<(), ElkError> {
        // If the label dummy is not in the target layer yet, swap it with the long edge dummy
        // that is
        if target_layer_index != label_dummy_info.leftmost_layer_id + label_dummy_info.left_count()
        {
            let other = label_dummy_info
                .ith_dummy_node(target_layer_index - label_dummy_info.leftmost_layer_id)?;
            swap_nodes(g, label_dummy_info.label_dummy, other)?;
        }

        // Update the size information of the label dummy's new layer
        let label_dummy = label_dummy_info.label_dummy;
        let new_layer_id = g[g[label_dummy].layer.expect("a node in a layer")].id as usize;
        self.layer_widths[new_layer_id] =
            math::max(self.layer_widths[new_layer_id], g[label_dummy].size.x);

        for label in g[label_dummy]
            .props
            .get_opt(InternalProperties::REPRESENTED_LABELS)
            .expect("a label dummy's represented labels")
        {
            g[label].props.set(INCLUDE_LABEL, true);
        }
        Ok(())
    }
}

/// `findMedianLayerTargetId(labelDummyInfo)`.
fn find_median_layer_target_id(label_dummy_info: &LabelDummyInfo) -> i32 {
    // Find the median of the layers spanned by the long edge this label dummy is part of
    let layers = label_dummy_info.total_dummy_count();
    let lower_median = (layers - 1) / 2;

    label_dummy_info.leftmost_layer_id + lower_median
}

/// `findEndLayerTargetId(labelDummyInfo, headLayer)`.
fn find_end_layer_target_id(
    g: &LGraphArena,
    label_dummy_info: &LabelDummyInfo,
    head_layer: bool,
) -> i32 {
    let reversed = is_part_of_reversed_edge(g, label_dummy_info);

    if (head_layer && !reversed) || (!head_layer && reversed) {
        label_dummy_info.rightmost_layer_id
    } else {
        label_dummy_info.leftmost_layer_id
    }
}

/// `setEndLayerNodeAlignment(labelDummyInfo)`.
fn set_end_layer_node_alignment(g: &mut LGraphArena, label_dummy_info: &LabelDummyInfo) {
    let is_head_label =
        label_dummy_info.placement_strategy == CenterEdgeLabelPlacementStrategy::HeadLayer;
    let is_part_of_reversed_edge = is_part_of_reversed_edge(g, label_dummy_info);

    let alignment = if (is_head_label && !is_part_of_reversed_edge)
        || (!is_head_label && is_part_of_reversed_edge)
    {
        Alignment::Right
    } else {
        Alignment::Left
    };
    g[label_dummy_info.label_dummy]
        .props
        .set(LayeredOptions::ALIGNMENT, alignment);
}

/// `isPartOfReversedEdge(labelDummyInfo)`.
fn is_part_of_reversed_edge(g: &LGraphArena, label_dummy_info: &LabelDummyInfo) -> bool {
    // Find incoming and outgoing edge
    let incoming = g.node_incoming_edges(label_dummy_info.label_dummy)[0];
    let outgoing = g.node_outgoing_edges(label_dummy_info.label_dummy)[0];

    g[incoming].props.get(InternalProperties::REVERSED)
        || g[outgoing].props.get(InternalProperties::REVERSED)
}

/// The first port of the node with incoming (`input`) or outgoing edges:
/// `node.getPorts(PortType.INPUT / OUTPUT).iterator().next()`.
fn first_port_with_edges(g: &LGraphArena, node: NodeId, input: bool) -> PortId {
    g[node]
        .ports
        .iter()
        .copied()
        .find(|&p| {
            if input {
                !g[p].incoming_edges.is_empty()
            } else {
                !g[p].outgoing_edges.is_empty()
            }
        })
        .expect("java.util.NoSuchElementException")
}

/// `swapNodes(labelDummy, longEdgeDummy)`: exchanges the layers and the edges of the two
/// dummies, keeping the positions inside the layers.
fn swap_nodes(
    g: &mut LGraphArena,
    label_dummy: NodeId,
    long_edge_dummy: NodeId,
) -> Result<(), ElkError> {
    // Find the layers and the positions inside the layers of the dummy nodes. We need the
    // positions later since we run after crossing minimization and have to keep the order of
    // nodes the same. An alternative for this method would be not to change the layers and
    // connections of the two nodes but to switch all of their properties instead, but we reckon
    // that might actually be more work
    let layer1 = g[label_dummy].layer.expect("a node in a layer");
    let layer2 = g[long_edge_dummy].layer.expect("a node in a layer");

    let index_of = |g: &LGraphArena, layer: LayerId, node: NodeId| {
        g[layer]
            .nodes
            .iter()
            .position(|&n| n == node)
            .expect("the node in its layer")
    };
    let dummy1_layer_position = index_of(g, layer1, label_dummy);
    let dummy2_layer_position = index_of(g, layer2, long_edge_dummy);

    // Detect incoming and outgoing ports of the nodes (this of course assumes that there's just
    // one of each kind, which should be true for long edge and label dummy nodes)
    let input_port1 = first_port_with_edges(g, label_dummy, true);
    let output_port1 = first_port_with_edges(g, label_dummy, false);
    let input_port2 = first_port_with_edges(g, long_edge_dummy, true);
    let output_port2 = first_port_with_edges(g, long_edge_dummy, false);

    // Store incoming and outgoing edges
    let incoming_edges1 = g[input_port1].incoming_edges.clone();
    let outgoing_edges1 = g[output_port1].outgoing_edges.clone();
    let incoming_edges2 = g[input_port2].incoming_edges.clone();
    let outgoing_edges2 = g[output_port2].outgoing_edges.clone();

    // Put first dummy into second dummy's layer and reroute second dummy's edges to first dummy
    g.node_set_layer_at(label_dummy, dummy2_layer_position, Some(layer2))
        .map_err(ElkError::illegal_argument)?;
    for edge in incoming_edges2 {
        g.edge_set_target(edge, Some(input_port1));
    }
    for edge in outgoing_edges2 {
        g.edge_set_source(edge, Some(output_port1));
    }

    // Put second dummy into first dummy's layer and reroute first dummy's edges to second dummy
    g.node_set_layer_at(long_edge_dummy, dummy1_layer_position, Some(layer1))
        .map_err(ElkError::illegal_argument)?;
    for edge in incoming_edges1 {
        g.edge_set_target(edge, Some(input_port2));
    }
    for edge in outgoing_edges1 {
        g.edge_set_source(edge, Some(output_port2));
    }
    Ok(())
}

/// `updateLongEdgeSourceLabelDummyInfo(labelDummyInfo)`.
fn update_long_edge_source_label_dummy_info(
    g: &mut LGraphArena,
    label_dummy_info: &LabelDummyInfo,
) {
    // Predecessors
    do_update_long_edge_label_dummy_info(g, label_dummy_info.label_dummy, first_predecessor, true);

    // We may want to do things to the successors as well at some point
}

/// `doUpdateLongEdgeLabelDummyInfo(labelDummy, nextElement, value)`.
fn do_update_long_edge_label_dummy_info(
    g: &mut LGraphArena,
    label_dummy: NodeId,
    next_element: fn(&LGraphArena, NodeId) -> NodeId,
    value: bool,
) {
    let mut long_edge_dummy = next_element(g, label_dummy);
    while g[long_edge_dummy].node_type == NodeType::LongEdge {
        g[long_edge_dummy]
            .props
            .set(InternalProperties::LONG_EDGE_BEFORE_LABEL_DUMMY, value);
        long_edge_dummy = next_element(g, long_edge_dummy);
    }
}
