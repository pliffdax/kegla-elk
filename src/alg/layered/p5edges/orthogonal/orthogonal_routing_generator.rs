// Copyright (c) 2010, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p5edges/
// orthogonal/OrthogonalRoutingGenerator.java. Changes: each routeEdges call keeps its segments
// and their dependencies in one arena (HyperEdgeSegments, see hyper_edge_segment.rs), and the
// static methods that take segments are functions on it; the progress monitor, the debug prefix
// and the debug output (elkjs-exclude) are left out; the splitter, which keeps only a reference
// back to the generator, is a unit struct whose methods are passed the generator. The
// LinkedLists of connection coordinates are slices. minimumDifference sorts the boxed Doubles
// with GWT's merge sort by Double.compare (Stream.sorted, natural order) and drops the later of
// two neighbours equal by `==` (Stream.distinct, a HashSet of Doubles: after that sort, the
// values that are `==` to one another are neighbours, -0 just before 0, and NaN equals nothing).

use super::direction::base_routing_direction_strategy::BaseRoutingDirectionStrategy;
use super::direction::routing_direction::RoutingDirection;
use super::hyper_edge_cycle_detector;
use super::hyper_edge_segment::{HyperEdgeSegments, SegmentId};
use super::hyper_edge_segment_dependency;
use super::hyper_edge_segment_splitter::HyperEdgeSegmentSplitter;
use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::options::port_side::PortSide;
use crate::java::lang::object::IdentityKey;
use crate::java::lang::{double, math};
use crate::java::util::{sort, HashMap, Random};

/// `TOLERANCE`: differences below this tolerance value are treated as zero.
pub const TOLERANCE: f64 = 1e-3;

/// `CRITICAL_CONFLICTS_DETECTED`: a special return value used by the conflict counting method.
const CRITICAL_CONFLICTS_DETECTED: i32 = -1;

/// `CONFLICT_THRESHOLD_FACTOR`: factor for edge spacing used to determine the conflict
/// threshold (determined experimentally).
const CONFLICT_THRESHOLD_FACTOR: f64 = 0.5;
/// `CRITICAL_CONFLICT_THRESHOLD_FACTOR`: factor to compute the critical conflict threshold
/// (determined experimentally).
const CRITICAL_CONFLICT_THRESHOLD_FACTOR: f64 = 0.2;

/// `CONFLICT_PENALTY`: weight penalty for (non-critical) conflicts.
const CONFLICT_PENALTY: i32 = 1;
/// `CROSSING_PENALTY`: weight penalty for crossings.
const CROSSING_PENALTY: i32 = 16;

/// `OrthogonalRoutingGenerator`: routes edges between two layers with orthogonal bend points,
/// after Sander's hyperedge routing.
#[derive(Debug)]
pub struct OrthogonalRoutingGenerator {
    /// we'll be using this thing to split hyper edge segments, if necessary.
    segment_splitter: Option<HyperEdgeSegmentSplitter>,
    /// routing direction strategy.
    routing_strategy: BaseRoutingDirectionStrategy,
    /// spacing between edges.
    edge_spacing: f64,
    /// Threshold at which horizontal line segments are considered to be too close to one
    /// another: a constant fraction of the edge spacing.
    conflict_threshold: f64,
    /// Threshold at which horizontal line segments are considered to overlap: a fraction of the
    /// minimum distance between two horizontal segments, set for each pair of layers.
    critical_conflict_threshold: f64,
}

impl OrthogonalRoutingGenerator {
    /// `new OrthogonalRoutingGenerator(direction, edgeSpacing, debugPrefix)`.
    pub fn new(direction: RoutingDirection, edge_spacing: f64) -> Self {
        OrthogonalRoutingGenerator {
            segment_splitter: None,
            routing_strategy: BaseRoutingDirectionStrategy::for_routing_direction(direction),
            edge_spacing,
            conflict_threshold: CONFLICT_THRESHOLD_FACTOR * edge_spacing,
            critical_conflict_threshold: 0.0,
        }
    }

    /// `routeEdges(monitor, layeredGraph, sourceLayerNodes, sourceLayerIndex, targetLayerNodes,
    /// startPos)`: routes the edges between the two layers (either may be absent) and returns
    /// the number of routing slots used.
    pub fn route_edges(
        &mut self,
        g: &mut LGraphArena,
        layered_graph: GraphId,
        source_layer_nodes: Option<&[NodeId]>,
        target_layer_nodes: Option<&[NodeId]>,
        start_pos: f64,
    ) -> i32 {
        // Keep track of our hyperedge segements, and which ports they were created for
        let mut graph = HyperEdgeSegments::default();
        let mut port_to_edge_segment_map: HashMap<IdentityKey<PortId>, SegmentId> = HashMap::new();
        let mut edge_segments: Vec<SegmentId> = Vec::new();

        // create hyperedge segments for eastern output ports of the left layer and for western
        // output ports of the right layer
        let source_side = self.routing_strategy.get_source_port_side();
        self.create_hyper_edge_segments(
            g,
            &mut graph,
            source_layer_nodes,
            source_side,
            &mut edge_segments,
            &mut port_to_edge_segment_map,
        );
        let target_side = self.routing_strategy.get_target_port_side();
        self.create_hyper_edge_segments(
            g,
            &mut graph,
            target_layer_nodes,
            target_side,
            &mut edge_segments,
            &mut port_to_edge_segment_map,
        );

        // Our critical conflict threshold is a fraction of the minimum distance between two
        // horizontal hyperedge segments
        self.critical_conflict_threshold = CRITICAL_CONFLICT_THRESHOLD_FACTOR
            * minimum_horizontal_segment_distance(&graph, &edge_segments);

        // create dependencies for the hyperedge segment ordering graph and note how many
        // critical dependencies have been created
        let mut critical_dependency_count = 0;
        for first_idx in 0..edge_segments.len().saturating_sub(1) {
            let first_segment = edge_segments[first_idx];
            for &second_segment in &edge_segments[first_idx + 1..] {
                critical_dependency_count +=
                    self.create_dependency_if_necessary(&mut graph, first_segment, second_segment);
            }
        }

        // if there are at least two critical dependencies, there may be critical cycles that
        // need to be broken
        let random = g[layered_graph]
            .props
            .get_opt(InternalProperties::RANDOM)
            .expect("the graph's random generator");
        if critical_dependency_count >= 2 {
            self.break_critical_cycles(&mut graph, &mut edge_segments, &mut random.borrow_mut());
        }

        // break non-critical cycles
        break_non_critical_cycles(&mut graph, &edge_segments, &mut random.borrow_mut());

        // assign ranks to the edge segments
        topological_numbering(&mut graph, &edge_segments);

        // set bend points with appropriate coordinates
        let mut rank_count = -1;
        for &node in &edge_segments {
            // edges that are just straight lines don't take up a slot and don't need bend points
            if (graph[node].start_coordinate() - graph[node].end_coordinate()).abs() < TOLERANCE {
                continue;
            }

            rank_count = math::max_int(rank_count, graph[node].routing_slot());

            self.routing_strategy.calculate_bend_points(
                g,
                &graph,
                node,
                start_pos,
                self.edge_spacing,
            );
        }

        // release the created resources
        self.routing_strategy.clear_created_junction_points();
        rank_count + 1
    }

    /// `createHyperEdgeSegments(nodes, portSide, hyperEdges, portToHyperEdgeSegmentMap)`: a
    /// segment for each output port on the side that no segment has yet.
    fn create_hyper_edge_segments(
        &self,
        g: &LGraphArena,
        graph: &mut HyperEdgeSegments,
        nodes: Option<&[NodeId]>,
        port_side: PortSide,
        hyper_edges: &mut Vec<SegmentId>,
        port_to_hyper_edge_segment_map: &mut HashMap<IdentityKey<PortId>, SegmentId>,
    ) {
        if let Some(nodes) = nodes {
            for &node in nodes {
                // getPorts(PortType.OUTPUT, portSide)
                let ports: Vec<PortId> = g[node]
                    .ports
                    .iter()
                    .copied()
                    .filter(|&p| !g[p].outgoing_edges.is_empty() && g[p].side == port_side)
                    .collect();
                for port in ports {
                    let hyper_edge = port_to_hyper_edge_segment_map.get(&g.port_key(port));
                    if hyper_edge.is_none() {
                        let hyper_edge =
                            graph.new_segment_with(Some(self.routing_strategy.direction()));
                        hyper_edges.push(hyper_edge);
                        graph.add_port_positions(
                            hyper_edge,
                            g,
                            port,
                            port_to_hyper_edge_segment_map,
                        );
                    }
                }
            }
        }
    }

    /// `createDependencyIfNecessary(he1, he2)`: the dependencies between the two segments that
    /// their conflicts and crossings call for; returns the number of critical ones added. The
    /// splitter calls it too.
    pub(super) fn create_dependency_if_necessary(
        &self,
        graph: &mut HyperEdgeSegments,
        he1: SegmentId,
        he2: SegmentId,
    ) -> i32 {
        // check if at least one of the two nodes is just a straight line; those don't create
        // dependencies since they don't take up a slot
        if (graph[he1].start_coordinate() - graph[he1].end_coordinate()).abs() < TOLERANCE
            || (graph[he2].start_coordinate() - graph[he2].end_coordinate()).abs() < TOLERANCE
        {
            return 0;
        }

        // compare number of conflicts for both variants
        let conflicts1 = self.count_conflicts(
            graph[he1].outgoing_connection_coordinates(),
            graph[he2].incoming_connection_coordinates(),
        );
        let conflicts2 = self.count_conflicts(
            graph[he2].outgoing_connection_coordinates(),
            graph[he1].incoming_connection_coordinates(),
        );

        let critical_conflicts_detected =
            conflicts1 == CRITICAL_CONFLICTS_DETECTED || conflicts2 == CRITICAL_CONFLICTS_DETECTED;
        let mut critical_dependency_count = 0;

        if critical_conflicts_detected {
            // Check which critical dependencies have to be added
            if conflicts1 == CRITICAL_CONFLICTS_DETECTED {
                // hyperedge 1 MUST NOT be left of hyperedge 2, since that would cause critical
                // conflicts
                hyper_edge_segment_dependency::create_and_add_critical(graph, he2, he1);
                critical_dependency_count += 1;
            }

            if conflicts2 == CRITICAL_CONFLICTS_DETECTED {
                // hyperedge 2 MUST NOT be left of hyperedge 1, since that would cause critical
                // conflicts
                hyper_edge_segment_dependency::create_and_add_critical(graph, he1, he2);
                critical_dependency_count += 1;
            }
        } else {
            // we did not detect critical conflicts, so count the number of crossings for both
            // variants
            let mut crossings1 = count_crossings(
                graph[he1].outgoing_connection_coordinates(),
                graph[he2].start_coordinate(),
                graph[he2].end_coordinate(),
            );
            crossings1 += count_crossings(
                graph[he2].incoming_connection_coordinates(),
                graph[he1].start_coordinate(),
                graph[he1].end_coordinate(),
            );
            let mut crossings2 = count_crossings(
                graph[he2].outgoing_connection_coordinates(),
                graph[he1].start_coordinate(),
                graph[he1].end_coordinate(),
            );
            crossings2 += count_crossings(
                graph[he1].incoming_connection_coordinates(),
                graph[he2].start_coordinate(),
                graph[he2].end_coordinate(),
            );

            // compute the penalty; crossings are deemed worse than (non-critical) conflicts
            let dep_value1 = CONFLICT_PENALTY * conflicts1 + CROSSING_PENALTY * crossings1;
            let dep_value2 = CONFLICT_PENALTY * conflicts2 + CROSSING_PENALTY * crossings2;

            if dep_value1 < dep_value2 {
                // hyperedge 1 wants to be left of hyperedge 2
                hyper_edge_segment_dependency::create_and_add_regular(
                    graph,
                    he1,
                    he2,
                    dep_value2 - dep_value1,
                );
            } else if dep_value1 > dep_value2 {
                // hyperedge 2 wants to be left of hyperedge 1
                hyper_edge_segment_dependency::create_and_add_regular(
                    graph,
                    he2,
                    he1,
                    dep_value1 - dep_value2,
                );
            } else if dep_value1 > 0 && dep_value2 > 0 {
                // create two dependencies with zero weight
                hyper_edge_segment_dependency::create_and_add_regular(graph, he1, he2, 0);
                hyper_edge_segment_dependency::create_and_add_regular(graph, he2, he1, 0);
            }
        }

        critical_dependency_count
    }

    /// `countConflicts(posis1, posis2)`: the number of positions that come too close, or
    /// `CRITICAL_CONFLICTS_DETECTED` at the first pair that overlaps.
    fn count_conflicts(&self, posis1: &[f64], posis2: &[f64]) -> i32 {
        let mut conflicts = 0;

        if !posis1.is_empty() && !posis2.is_empty() {
            let mut iter1 = posis1.iter().copied();
            let mut iter2 = posis2.iter().copied();
            let mut pos1 = iter1.next().expect("a position");
            let mut pos2 = iter2.next().expect("a position");
            let mut rest1 = posis1.len() - 1;
            let mut rest2 = posis2.len() - 1;
            let mut has_more = true;

            loop {
                if pos1 > pos2 - self.critical_conflict_threshold
                    && pos1 < pos2 + self.critical_conflict_threshold
                {
                    // We're done as soon as we find a single critical conflict
                    return CRITICAL_CONFLICTS_DETECTED;
                } else if pos1 > pos2 - self.conflict_threshold
                    && pos1 < pos2 + self.conflict_threshold
                {
                    conflicts += 1;
                }

                if pos1 <= pos2 && rest1 > 0 {
                    pos1 = iter1.next().expect("a position");
                    rest1 -= 1;
                } else if pos2 <= pos1 && rest2 > 0 {
                    pos2 = iter2.next().expect("a position");
                    rest2 -= 1;
                } else {
                    has_more = false;
                }

                if !has_more {
                    break;
                }
            }
        }

        conflicts
    }

    /// `breakCriticalCycles(edgeSegments, random)`: finds critical cycles and splits a segment
    /// of each to avoid edge overlaps.
    fn break_critical_cycles(
        &mut self,
        graph: &mut HyperEdgeSegments,
        edge_segments: &mut Vec<SegmentId>,
        random: &mut Random,
    ) {
        let cycle_dependencies =
            hyper_edge_cycle_detector::detect_cycles(graph, edge_segments, true, random);

        // Lazy initialisation
        let segment_splitter = *self
            .segment_splitter
            .get_or_insert_with(HyperEdgeSegmentSplitter::new);

        segment_splitter.split_segments(
            self,
            graph,
            &cycle_dependencies,
            edge_segments,
            self.critical_conflict_threshold,
        );
    }
}

/// `minimumHorizontalSegmentDistance(edgeSegments)`: the minimum distance between any two
/// adjacent source connections and any two adjacent target connections.
fn minimum_horizontal_segment_distance(
    graph: &HyperEdgeSegments,
    edge_segments: &[SegmentId],
) -> f64 {
    let min_incoming_distance = minimum_difference(
        edge_segments
            .iter()
            .flat_map(|&segment| {
                graph[segment]
                    .incoming_connection_coordinates()
                    .iter()
                    .copied()
            })
            .collect(),
    );
    let min_outgoing_distance = minimum_difference(
        edge_segments
            .iter()
            .flat_map(|&segment| {
                graph[segment]
                    .outgoing_connection_coordinates()
                    .iter()
                    .copied()
            })
            .collect(),
    );

    math::min(min_incoming_distance, min_outgoing_distance)
}

/// `minimumDifference(numberStream)`: the smallest difference between any two numbers, or
/// `Double.MAX_VALUE` if there are fewer than two.
fn minimum_difference(mut number_stream: Vec<f64>) -> f64 {
    // sorted()
    sort(&mut number_stream, |a, b| double::compare(*a, *b));
    // distinct()
    let mut numbers: Vec<f64> = Vec::with_capacity(number_stream.len());
    for n in number_stream {
        #[allow(clippy::float_cmp)]
        let seen = numbers.last().is_some_and(|&last| last == n);
        if !seen {
            numbers.push(n);
        }
    }

    let mut min_difference = f64::MAX;

    if numbers.len() >= 2 {
        let mut current_number = numbers[0];

        for &next in &numbers[1..] {
            let previous_number = current_number;
            current_number = next;

            // This relies on the fact that the numbers are distinct and sorted ascendingly
            min_difference = math::min(min_difference, current_number - previous_number);
        }
    }

    min_difference
}

/// `countCrossings(posis, start, end)`: the number of positions in the critical area.
pub(super) fn count_crossings(posis: &[f64], start: f64, end: f64) -> i32 {
    let mut crossings = 0;
    for &pos in posis {
        if pos > end {
            break;
        } else if pos >= start {
            crossings += 1;
        }
    }
    crossings
}

/// `breakNonCriticalCycles(edgeSegments, random)`: removes the zero-weight dependencies of the
/// cycles the detector finds and reverses the others. The self loop router uses it as well.
pub fn break_non_critical_cycles(
    graph: &mut HyperEdgeSegments,
    edge_segments: &[SegmentId],
    random: &mut Random,
) {
    let cycle_dependencies =
        hyper_edge_cycle_detector::detect_cycles(graph, edge_segments, false, random);

    for cycle_dependency in cycle_dependencies {
        if graph[cycle_dependency].weight() == 0 {
            // Simply remove this dependency. This assumes that only two-cycles will have
            // dependency weight 0
            hyper_edge_segment_dependency::remove(graph, cycle_dependency);
        } else {
            hyper_edge_segment_dependency::reverse(graph, cycle_dependency);
        }
    }
}

/// `topologicalNumbering(segments)`: routing slots by a topological numbering, with the
/// segments whose horizontal segments all point right moved as far right as possible.
fn topological_numbering(graph: &mut HyperEdgeSegments, segments: &[SegmentId]) {
    // determine sources, targets, incoming count and outgoing count; targets are only added to
    // the list if they only connect westward ports (that is, if all their horizontal segments
    // point to the right)
    let mut sources: Vec<SegmentId> = Vec::new();
    let mut rightward_targets: Vec<SegmentId> = Vec::new();
    for &node in segments {
        let in_weight = graph[node].incoming_segment_dependencies().len() as i32;
        graph[node].set_in_weight(in_weight);
        let out_weight = graph[node].outgoing_segment_dependencies().len() as i32;
        graph[node].set_out_weight(out_weight);

        if graph[node].in_weight() == 0 {
            sources.push(node);
        }

        if graph[node].out_weight() == 0 && graph[node].incoming_connection_coordinates().is_empty()
        {
            rightward_targets.push(node);
        }
    }

    let mut max_rank = -1;

    // assign ranks using topological numbering
    while !sources.is_empty() {
        let node = sources.remove(0);
        for dep in graph[node].outgoing_segment_dependencies().to_vec() {
            let target = graph[dep].target().expect("a target");
            let slot = math::max_int(graph[target].routing_slot(), graph[node].routing_slot() + 1);
            graph[target].set_routing_slot(slot);
            max_rank = math::max_int(max_rank, graph[target].routing_slot());

            let in_weight = graph[target].in_weight() - 1;
            graph[target].set_in_weight(in_weight);
            if graph[target].in_weight() == 0 {
                sources.push(target);
            }
        }
    }

    // If we stopped here, hyperedge segments that don't have any horizontal segments pointing
    // leftward would be ranked just like every other hyperedge segments. This would move back
    // edges too far away from their target node. To remedy that, we move all hyperedge segments
    // with horizontal segments only pointing rightwards as far right as possible.
    if max_rank > -1 {
        // assign all target nodes with horizontal segments pointing to the right the rightmost
        // rank
        for &node in &rightward_targets {
            graph[node].set_routing_slot(max_rank);
        }

        // let all other segments with horizontal segments pointing rightwards move as far right
        // as possible
        while !rightward_targets.is_empty() {
            let node = rightward_targets.remove(0);

            // The node only has connections to western ports
            for dep in graph[node].incoming_segment_dependencies().to_vec() {
                let source = graph[dep].source().expect("a source");
                if !graph[source].incoming_connection_coordinates().is_empty() {
                    continue;
                }

                let slot =
                    math::min_int(graph[source].routing_slot(), graph[node].routing_slot() - 1);
                graph[source].set_routing_slot(slot);

                let out_weight = graph[source].out_weight() - 1;
                graph[source].set_out_weight(out_weight);
                if graph[source].out_weight() == 0 {
                    rightward_targets.push(source);
                }
            }
        }
    }
}
