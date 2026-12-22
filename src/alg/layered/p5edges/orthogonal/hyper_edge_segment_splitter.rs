// Copyright (c) 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p5edges/
// orthogonal/HyperEdgeSegmentSplitter.java. Changes: the reference back to the routing generator
// is a parameter of the methods that use it (the splitter keeps no other state); the segments
// live in the generator's arena (HyperEdgeSegments). The LinkedHashSet of segments to split is
// GWT's, with the segments' own hashCode and equals (by mark, SegmentByMark); its stream sorted
// by length is GWT's merge sort (Stream.sorted), and the sorted coordinates of findFreeAreas are
// GWT's Arrays.sort(double[]) (DoubleStream.sorted).

use super::hyper_edge_segment::{DependencyId, HyperEdgeSegments, SegmentByMark, SegmentId};
use super::hyper_edge_segment_dependency;
use super::orthogonal_routing_generator::{count_crossings, OrthogonalRoutingGenerator};
use crate::java::lang::{double, math};
use crate::java::util::{sort, sort_doubles, LinkedHashSet};

/// `HyperEdgeSegmentSplitter`: splits segments to break critical dependency cycles, so that
/// their horizontal segments do not overlap.
#[derive(Clone, Copy, Debug, Default)]
pub struct HyperEdgeSegmentSplitter;

impl HyperEdgeSegmentSplitter {
    /// `new HyperEdgeSegmentSplitter(routingGenerator)`.
    pub fn new() -> Self {
        HyperEdgeSegmentSplitter
    }

    /// `splitSegments(dependenciesToResolve, segments, criticalConflictThreshold)`: splits one of
    /// the two segments of each dependency, adding the new segments to the list.
    pub fn split_segments(
        &self,
        routing_generator: &OrthogonalRoutingGenerator,
        graph: &mut HyperEdgeSegments,
        dependencies_to_resolve: &[DependencyId],
        segments: &mut Vec<SegmentId>,
        critical_conflict_threshold: f64,
    ) {
        // Only start preparations if there's going to be things to do
        if dependencies_to_resolve.is_empty() {
            return;
        }

        // Collect all relevant spaces between horizontal segments that are large enough to house
        // another horizontal segment without causing additional conflicts
        let mut free_areas = find_free_areas(graph, segments, critical_conflict_threshold);

        // For each dependency, choose which segment to split
        let segments_to_split = decide_which_segments_to_split(graph, dependencies_to_resolve);

        // Split the segments in order from smalles to largest. The smallest ones need to be split
        // first since they have fewer options for where to put their horizontal connecting
        // segments.
        let mut sorted: Vec<SegmentId> = segments_to_split.iter().map(|s| s.segment).collect();
        sort(&mut sorted, |hes1, hes2| {
            double::compare(graph[*hes1].length(), graph[*hes2].length())
        });
        for segment in sorted {
            self.split(
                routing_generator,
                graph,
                segment,
                segments,
                &mut free_areas,
                critical_conflict_threshold,
            );
        }
    }

    /// `split(segment, segments, freeAreas, criticalConflictThreshold)`: splits the segment at
    /// the best position.
    fn split(
        &self,
        routing_generator: &OrthogonalRoutingGenerator,
        graph: &mut HyperEdgeSegments,
        segment: SegmentId,
        segments: &mut Vec<SegmentId>,
        free_areas: &mut Vec<FreeArea>,
        critical_conflict_threshold: f64,
    ) {
        // Split the segment at the best position and add the new segment to our list
        let split_position = compute_position_to_split_and_update_free_areas(
            graph,
            segment,
            free_areas,
            critical_conflict_threshold,
        );
        let split_partner = graph.split_at(segment, split_position);
        segments.push(split_partner);

        // Update the dependencies to reflect the new situation
        self.update_dependencies(routing_generator, graph, segment, segments);
    }

    /// `updateDependencies(segment, segments)`: the critical dependencies of the split, and the
    /// dependencies of the segment and its split partner with every other segment.
    fn update_dependencies(
        &self,
        routing_generator: &OrthogonalRoutingGenerator,
        graph: &mut HyperEdgeSegments,
        segment: SegmentId,
        segments: &[SegmentId],
    ) {
        let split_causing_segment = graph[segment]
            .split_by()
            .expect("a segment split by another");
        let split_partner = graph[segment].split_partner().expect("a split segment");

        // The segment currently has no dependencies at all. We first need for the segments to be
        // ordered like this:
        //    segment ---> split-causing segment ---> split partner
        hyper_edge_segment_dependency::create_and_add_critical(
            graph,
            segment,
            split_causing_segment,
        );
        hyper_edge_segment_dependency::create_and_add_critical(
            graph,
            split_causing_segment,
            split_partner,
        );

        // Now we just need to re-introduce dependencies to other segments
        for &other_segment in segments {
            // We already have our dependencies between our three segments involved in the
            // conflict settled
            if other_segment != split_causing_segment
                && other_segment != segment
                && other_segment != split_partner
            {
                routing_generator.create_dependency_if_necessary(graph, other_segment, segment);
                routing_generator.create_dependency_if_necessary(
                    graph,
                    other_segment,
                    split_partner,
                );
            }
        }
    }
}

/// `findFreeAreas(segments, criticalConflictThreshold)`: the spaces between horizontal segments
/// that are large enough for another one to slip in.
fn find_free_areas(
    graph: &HyperEdgeSegments,
    segments: &[SegmentId],
    critical_conflict_threshold: f64,
) -> Vec<FreeArea> {
    let mut free_areas = Vec::new();

    // Retrieve all positions where hyperedge segments connect to ports, and sort them
    let mut sorted_coordinates: Vec<f64> = segments
        .iter()
        .flat_map(|&s| graph[s].incoming_connection_coordinates().iter().copied())
        .chain(
            segments
                .iter()
                .flat_map(|&s| graph[s].outgoing_connection_coordinates().iter().copied()),
        )
        .collect();
    sort_doubles(&mut sorted_coordinates);

    // Go through each pair of coordinates and create free areas for those that are at least
    // twice the critical threshold
    for i in 1..sorted_coordinates.len() {
        if sorted_coordinates[i] - sorted_coordinates[i - 1] >= 2.0 * critical_conflict_threshold {
            free_areas.push(FreeArea::new(
                sorted_coordinates[i - 1] + critical_conflict_threshold,
                sorted_coordinates[i] - critical_conflict_threshold,
            ));
        }
    }

    free_areas
}

/// `decideWhichSegmentsToSplit(dependencies)`: one segment of each dependency whose segments
/// were not chosen yet, remembering the other one as the segment that caused the split.
fn decide_which_segments_to_split(
    graph: &mut HyperEdgeSegments,
    dependencies: &[DependencyId],
) -> LinkedHashSet<SegmentByMark> {
    // We want to be sure to have a stable iteration order, but we also want fast containment
    // checks
    let mut segments_to_split: LinkedHashSet<SegmentByMark> = LinkedHashSet::new();
    let key = |graph: &HyperEdgeSegments, segment: SegmentId| SegmentByMark {
        mark: graph[segment].mark,
        segment,
    };

    for &dependency in dependencies {
        let source_segment = graph[dependency].source().expect("a source");
        let target_segment = graph[dependency].target().expect("a target");

        // If either of the involved segments were already selected for splitting because of
        // another dependency, that's sufficient
        if segments_to_split.contains(&key(graph, source_segment))
            || segments_to_split.contains(&key(graph, target_segment))
        {
            continue;
        }

        // One segment will be split, and the other one will be remembered to have caused the
        // split. The latter will have to stay between the two segments the former will be split
        // into, or else we'll have overlaps again
        let mut segment_to_split = source_segment;
        let mut segment_causing_split = target_segment;

        // This is perfectly fine unless the segment to split represents a hyperedge and the other
        // does not. We prefer splitting regular edges since hyperedges have a higher chance of
        // causing additional crossings.
        if graph[source_segment].represents_hyperedge()
            && !graph[target_segment].represents_hyperedge()
        {
            segment_to_split = target_segment;
            segment_causing_split = source_segment;
        }

        segments_to_split.insert(key(graph, segment_to_split));
        graph[segment_to_split].set_split_by(Some(segment_causing_split));
    }

    segments_to_split
}

/// `computePositionToSplitAndUpdateFreeAreas(segment, freeAreas, criticalConflictThreshold)`: a
/// position to split the segment at; the area used is removed from the list or split in two.
fn compute_position_to_split_and_update_free_areas(
    graph: &mut HyperEdgeSegments,
    segment: SegmentId,
    free_areas: &mut Vec<FreeArea>,
    critical_conflict_threshold: f64,
) -> f64 {
    // We shall iterate over the available areas (which are sorted by ascending positions) and
    // find the index of the first and the last area we could use since they are in our
    // segment's reach
    let mut first_possible_area_index: i32 = -1;
    let mut last_possible_area_index: i32 = -1;

    for (i, curr_area) in free_areas.iter().enumerate() {
        if curr_area.start_position > graph[segment].end_coordinate() {
            // We're past the possible areas, so stop
            break;
        } else if curr_area.end_position >= graph[segment].start_coordinate() {
            // We've found a possible area; it might be the first
            if first_possible_area_index < 0 {
                first_possible_area_index = i as i32;
            }

            last_possible_area_index = i as i32;
        }
    }

    // Determine the position to split the segment at
    let mut split_position = center_of_segment(graph, segment);

    if first_possible_area_index >= 0 {
        // There are areas we can use
        let best_area_index = choose_best_area_index(
            graph,
            segment,
            free_areas,
            first_possible_area_index as usize,
            last_possible_area_index as usize,
        );

        // We'll use the best area's centre and update the area list
        split_position = center_of_area(&free_areas[best_area_index]);
        use_area(free_areas, best_area_index, critical_conflict_threshold);
    }

    split_position
}

/// `chooseBestAreaIndex(segment, freeAreas, fromIndex, toIndex)`: the best area between the two
/// indices (both inclusive).
fn choose_best_area_index(
    graph: &mut HyperEdgeSegments,
    segment: SegmentId,
    free_areas: &[FreeArea],
    from_index: usize,
    to_index: usize,
) -> usize {
    let mut best_area_index = from_index;

    if from_index < to_index {
        // We have more areas to choose from, so rate them and find the best one. We need to
        // simulate splitting the segment so that we can count potential crossings
        let (split_segment, split_partner) = graph.simulate_split(segment);

        let mut best_area = free_areas[best_area_index];
        let mut best_rating = rate_area(graph, segment, split_segment, split_partner, &best_area);

        for (i, &curr_area) in free_areas
            .iter()
            .enumerate()
            .take(to_index + 1)
            .skip(from_index + 1)
        {
            // Determine how good our current area is
            let curr_rating = rate_area(graph, segment, split_segment, split_partner, &curr_area);

            if is_better(&curr_area, &curr_rating, &best_area, &best_rating) {
                best_area = curr_area;
                best_rating = curr_rating;
                best_area_index = i;
            }
        }
    }

    best_area_index
}

/// `rateArea(segment, splitSegment, splitPartner, area)`: what connecting the split segments
/// through the area would cause.
fn rate_area(
    graph: &mut HyperEdgeSegments,
    segment: SegmentId,
    split_segment: SegmentId,
    split_partner: SegmentId,
    area: &FreeArea,
) -> AreaRating {
    // The area's centre would be used to link the two split segments, so we need to add that to
    // their incident connections
    let area_centre = center_of_area(area);

    graph[split_segment]
        .outgoing_connection_coordinates_mut()
        .clear();
    graph[split_segment]
        .outgoing_connection_coordinates_mut()
        .push(area_centre);

    graph[split_partner]
        .incoming_connection_coordinates_mut()
        .clear();
    graph[split_partner]
        .incoming_connection_coordinates_mut()
        .push(area_centre);

    // We need to count the dependencies and crossings that the split partners would cause with
    // the original segments incident dependencies
    let mut rating = AreaRating::new(0, 0);

    for &dependency in graph[segment].incoming_segment_dependencies() {
        let other_segment = graph[dependency].source().expect("a source");

        update_considering_both_orderings(graph, &mut rating, split_segment, other_segment);
        update_considering_both_orderings(graph, &mut rating, split_partner, other_segment);
    }

    for &dependency in graph[segment].outgoing_segment_dependencies() {
        let other_segment = graph[dependency].target().expect("a target");

        update_considering_both_orderings(graph, &mut rating, split_segment, other_segment);
        update_considering_both_orderings(graph, &mut rating, split_partner, other_segment);
    }

    // There will be two additional dependencies: splitSegment --> splitBySegment -->
    // splitPartner. The order between the three will not change, so we only have to count
    // crossings for this concrete order
    rating.dependencies += 2;

    let split_by = graph[segment]
        .split_by()
        .expect("a segment split by another");
    rating.crossings += count_crossings_for_single_ordering(graph, split_segment, split_by);
    rating.crossings += count_crossings_for_single_ordering(graph, split_by, split_partner);

    rating
}

/// `updateConsideringBothOrderings(rating, s1, s2)`: the dependencies and crossings to expect
/// between the two segments, from the crossings of both orders.
fn update_considering_both_orderings(
    graph: &HyperEdgeSegments,
    rating: &mut AreaRating,
    s1: SegmentId,
    s2: SegmentId,
) {
    let crossings_s1_left_of_s2 = count_crossings_for_single_ordering(graph, s1, s2);
    let crossings_s2_left_of_s1 = count_crossings_for_single_ordering(graph, s2, s1);

    if crossings_s1_left_of_s2 == crossings_s2_left_of_s1 {
        // If the crossings are the same, we're only interested if there are more than 0
        if crossings_s1_left_of_s2 > 0 {
            // Both orderings generate the same number of crossings (more than 0), so we have a
            // two-cycle
            rating.dependencies += 2;
            rating.crossings += crossings_s1_left_of_s2;
        }
    } else {
        // One order is better than the other, so there will be a single dependency
        rating.dependencies += 1;
        rating.crossings += math::min_int(crossings_s1_left_of_s2, crossings_s2_left_of_s1);
    }
}

/// `countCrossingsForSingleOrdering(left, right)`: the crossings between a left and a right
/// segment.
fn count_crossings_for_single_ordering(
    graph: &HyperEdgeSegments,
    left: SegmentId,
    right: SegmentId,
) -> i32 {
    count_crossings(
        graph[left].outgoing_connection_coordinates(),
        graph[right].start_coordinate(),
        graph[right].end_coordinate(),
    ) + count_crossings(
        graph[right].incoming_connection_coordinates(),
        graph[left].start_coordinate(),
        graph[left].end_coordinate(),
    )
}

/// `isBetter(currArea, currRating, bestArea, bestRating)`: fewer crossings, then fewer
/// dependencies, then a larger area.
fn is_better(
    curr_area: &FreeArea,
    curr_rating: &AreaRating,
    best_area: &FreeArea,
    best_rating: &AreaRating,
) -> bool {
    if curr_rating.crossings < best_rating.crossings {
        // First criterion: number of crossings
        return true;
    } else if curr_rating.crossings == best_rating.crossings {
        if curr_rating.dependencies < best_rating.dependencies {
            // Second criterion: number of dependencies
            return true;
        } else if curr_rating.dependencies == best_rating.dependencies
            && curr_area.size > best_area.size
        {
            // Third criterion: size
            return true;
        }
    }

    false
}

/// `useArea(freeAreas, usedAreaIndex, criticalConflictThreshold)`: removes the used area and
/// puts back the parts of it that remain usable.
fn use_area(
    free_areas: &mut Vec<FreeArea>,
    used_area_index: usize,
    critical_conflict_threshold: f64,
) {
    let old_area = free_areas[used_area_index];
    free_areas.remove(used_area_index);

    if old_area.size / 2.0 >= critical_conflict_threshold {
        // We will probably insert new areas. Keep track of where to insert them
        let mut insert_index = used_area_index;

        // This area is large enough to split and still have enough space to the position we're
        // now using for our latest segment
        let old_area_centre = center_of_area(&old_area);

        // Create the two new areas (and be doubly sure that double precision does not bite us)
        let new_end1 = old_area_centre - critical_conflict_threshold;
        if old_area.start_position <= old_area_centre - critical_conflict_threshold {
            let new_area1 = FreeArea::new(old_area.start_position, new_end1);
            free_areas.insert(insert_index, new_area1);
            insert_index += 1;
        }

        let new_start2 = old_area_centre + critical_conflict_threshold;
        if new_start2 <= old_area.end_position {
            let new_area2 = FreeArea::new(new_start2, old_area.end_position);
            free_areas.insert(insert_index, new_area2);
        }
    }
}

/// `center(HyperEdgeSegment)`.
fn center_of_segment(graph: &HyperEdgeSegments, s: SegmentId) -> f64 {
    center(graph[s].start_coordinate(), graph[s].end_coordinate())
}

/// `center(FreeArea)`.
fn center_of_area(a: &FreeArea) -> f64 {
    center(a.start_position, a.end_position)
}

/// `center(p1, p2)`.
fn center(p1: f64, p2: f64) -> f64 {
    (p1 + p2) / 2.0
}

/// `FreeArea`: a free area between two horizontal edge segments, which can be used to route new
/// horizontal segments that connect the two parts of a split segment.
#[derive(Clone, Copy, Debug)]
struct FreeArea {
    /// Start of the free area.
    start_position: f64,
    /// End of the free area.
    end_position: f64,
    /// Convenience variable that stores the size of the area.
    size: f64,
}

impl FreeArea {
    fn new(start_position: f64, end_position: f64) -> Self {
        FreeArea {
            start_position,
            end_position,
            size: end_position - start_position,
        }
    }
}

/// `AreaRating`: what would happen if a given segment was connected to its split partner
/// through an area.
#[derive(Clone, Copy, Debug)]
struct AreaRating {
    /// The number of dependencies caused by using this area.
    dependencies: i32,
    /// The number of crossings using this area would cause.
    crossings: i32,
}

impl AreaRating {
    fn new(dependencies: i32, crossings: i32) -> Self {
        AreaRating {
            dependencies,
            crossings,
        }
    }
}
