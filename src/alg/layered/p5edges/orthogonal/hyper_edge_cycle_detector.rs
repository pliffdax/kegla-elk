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
// orthogonal/HyperEdgeCycleDetector.java. Changes: functions on the segments' arena; the
// LinkedLists of sources and sinks are VecDeques; the TreeSet of unprocessed segments (ordered by
// HyperEdgeSegment.compareTo, the mark) is a BTreeMap from each segment's mark when it was added
// to the segment, and remove(segment) removes the entry of the segment's current mark, which is
// what a TreeSet whose elements' marks do not change while they are in it does (they do not: a
// segment's mark is changed only after it was removed; a segment that sits in the sources or
// sinks twice is removed again under its new mark, which matches no entry unless that mark equals
// the initial mark of an unprocessed segment, a case Java's tree would answer from its corrupted
// order and this map does not model).

use std::collections::{BTreeMap, VecDeque};

use super::hyper_edge_segment::{DependencyId, HyperEdgeSegments, SegmentId};
use super::hyper_edge_segment_dependency::DependencyType;
use crate::java::util::Random;

/// `detectCycles(segments, criticalOnly, random)`: dependencies whose removal or reversal makes
/// the conflict graph acyclic.
pub fn detect_cycles(
    graph: &mut HyperEdgeSegments,
    segments: &[SegmentId],
    critical_only: bool,
    random: &mut Random,
) -> Vec<DependencyId> {
    let mut result: Vec<DependencyId> = Vec::new();

    let mut sources: VecDeque<SegmentId> = VecDeque::new();
    let mut sinks: VecDeque<SegmentId> = VecDeque::new();

    // initialize values for the algorithm
    initialize(graph, segments, &mut sources, &mut sinks, critical_only);

    // assign marks to all nodes
    compute_linear_ordering_marks(
        graph,
        segments,
        &mut sources,
        &mut sinks,
        critical_only,
        random,
    );

    // process edges that point left: remove those of zero weight, reverse the others
    for &source in segments {
        for &out_dependency in graph[source].outgoing_segment_dependencies() {
            // Only consider critical dependencies, if required
            if !critical_only || graph[out_dependency].dependency_type() == DependencyType::Critical
            {
                let target = graph[out_dependency].target().expect("a target");
                if graph[source].mark > graph[target].mark {
                    result.push(out_dependency);
                }
            }
        }
    }

    result
}

/// `initialize(segments, sources, sinks, criticalOnly)`: marks every segment from -1 to
/// `-segments.size()`, computes its weights and files it among the sources or sinks.
fn initialize(
    graph: &mut HyperEdgeSegments,
    segments: &[SegmentId],
    sources: &mut VecDeque<SegmentId>,
    sinks: &mut VecDeque<SegmentId>,
    critical_only: bool,
) {
    let mut next_mark = -1;
    for &segment in segments {
        graph[segment].mark = next_mark;
        next_mark -= 1;

        // Sum up the weights of our critical dependencies
        let critical_in_weight: i32 = graph[segment]
            .incoming_segment_dependencies()
            .iter()
            .filter(|&&dep| graph[dep].dependency_type() == DependencyType::Critical)
            .map(|&dep| graph[dep].weight())
            .sum();

        let critical_out_weight: i32 = graph[segment]
            .outgoing_segment_dependencies()
            .iter()
            .filter(|&&dep| graph[dep].dependency_type() == DependencyType::Critical)
            .map(|&dep| graph[dep].weight())
            .sum();

        // If we're only considering critical dependencies, we'll ignore the others
        let mut in_weight = critical_in_weight;
        let mut out_weight = critical_out_weight;

        if !critical_only {
            // Just sum up everything
            in_weight = graph[segment]
                .incoming_segment_dependencies()
                .iter()
                .map(|&dep| graph[dep].weight())
                .sum();

            out_weight = graph[segment]
                .outgoing_segment_dependencies()
                .iter()
                .map(|&dep| graph[dep].weight())
                .sum();
        }

        // Apply the weight
        let s = &mut graph[segment];
        s.set_in_weight(in_weight);
        s.set_critical_in_weight(critical_in_weight);
        s.set_out_weight(out_weight);
        s.set_critical_out_weight(critical_out_weight);

        // Add the segment to either sources or sinks if the corresponding weight is zero
        if out_weight == 0 {
            sinks.push_back(segment);
        } else if in_weight == 0 {
            sources.push_back(segment);
        }
    }
}

/// `computeLinearOrderingMarks(segments, sources, sinks, criticalOnly, random)`: mutually
/// different marks, sinks higher than sources.
fn compute_linear_ordering_marks(
    graph: &mut HyperEdgeSegments,
    segments: &[SegmentId],
    sources: &mut VecDeque<SegmentId>,
    sinks: &mut VecDeque<SegmentId>,
    critical_only: bool,
    random: &mut Random,
) {
    // Sets.newTreeSet(segments)
    let mut unprocessed: BTreeMap<i32, SegmentId> = BTreeMap::new();
    for &segment in segments {
        unprocessed.entry(graph[segment].mark).or_insert(segment);
    }
    let mut max_segments: Vec<SegmentId> = Vec::new();

    // We'll mark sinks with marks < markBase and sources with marks > markBase. Sink marks will
    // later be offset to be higher than the source marks, but this way, the sink marks will
    // reflect the order in which the sinks were discovered and added.
    let mark_base = segments.len() as i32;
    let mut next_sink_mark = mark_base - 1;
    let mut next_source_mark = mark_base + 1;

    while !unprocessed.is_empty() {
        while let Some(sink) = sinks.pop_front() {
            unprocessed.remove(&graph[sink].mark);
            graph[sink].mark = next_sink_mark;
            next_sink_mark -= 1;
            update_neighbors(graph, sink, sources, sinks, critical_only);
        }

        while let Some(source) = sources.pop_front() {
            unprocessed.remove(&graph[source].mark);
            graph[source].mark = next_source_mark;
            next_source_mark += 1;
            update_neighbors(graph, source, sources, sinks, critical_only);
        }

        // If any segments are still unprocessed, they are neither source nor sink. Assemble the
        // list of segments with the highest out flow (out weight - in weight), to be placed
        // among the sources. If we're looking at both, critical and non-critical dependencies,
        // we must be sure that critical dependencies will always point rightwards; we thus stop
        // immediately once we find one
        let mut max_outflow = i32::MIN;
        for &segment in unprocessed.values() {
            // If we're not only regarding critical dependencies, we must ensure that critical
            // dependencies will always point to the right to prevent them from being reversed
            // later on. Thus, once we find a single segment that still has an outgoing critical
            // dependency and no incoming ones, we'll take that and leave!
            if !critical_only
                && graph[segment].critical_out_weight() > 0
                && graph[segment].critical_in_weight() <= 0
            {
                max_segments.clear();
                max_segments.push(segment);
                break;
            }

            let outflow = graph[segment].out_weight() - graph[segment].in_weight();
            if outflow >= max_outflow {
                if outflow > max_outflow {
                    max_segments.clear();
                    max_outflow = outflow;
                }
                max_segments.push(segment);
            }
        }

        // If there are segments with maximal out flow, select one randomly; this might yield new
        // sources and sinks
        if !max_segments.is_empty() {
            let max_node =
                max_segments[random.next_int_bounded(max_segments.len() as i32) as usize];
            unprocessed.remove(&graph[max_node].mark);
            graph[max_node].mark = next_source_mark;
            next_source_mark += 1;
            update_neighbors(graph, max_node, sources, sinks, critical_only);
            max_segments.clear();
        }
    }

    // shift ranks that are left of the mark base so that sinks now have higher marks than sources
    let shift_base = segments.len() as i32 + 1;
    for &node in segments {
        if graph[node].mark < mark_base {
            graph[node].mark += shift_base;
        }
    }
}

/// `updateNeighbors(node, sources, sinks, criticalOnly)`: removes the node's weight from its
/// unmarked neighbours, simulating its removal, and files those that become sources or sinks.
fn update_neighbors(
    graph: &mut HyperEdgeSegments,
    node: SegmentId,
    sources: &mut VecDeque<SegmentId>,
    sinks: &mut VecDeque<SegmentId>,
    critical_only: bool,
) {
    // process following nodes
    for dep in graph[node].outgoing_segment_dependencies().to_vec() {
        let dependency_type = graph[dep].dependency_type();
        if !critical_only || dependency_type == DependencyType::Critical {
            let target = graph[dep].target().expect("a target");
            let weight = graph[dep].weight();
            if graph[target].mark < 0 && weight > 0 {
                // Remove weight (and possibly critical weight) from the target
                let t = &mut graph[target];
                t.set_in_weight(t.in_weight() - weight);
                if dependency_type == DependencyType::Critical {
                    t.set_critical_in_weight(t.critical_in_weight() - weight);
                }

                if t.in_weight() <= 0 && t.out_weight() > 0 {
                    sources.push_back(target);
                }
            }
        }
    }

    // process preceding nodes
    for dep in graph[node].incoming_segment_dependencies().to_vec() {
        let dependency_type = graph[dep].dependency_type();
        if !critical_only || dependency_type == DependencyType::Critical {
            let source = graph[dep].source().expect("a source");
            let weight = graph[dep].weight();
            if graph[source].mark < 0 && weight > 0 {
                // Remove weight (and possibly critical weight) from the source
                let s = &mut graph[source];
                s.set_out_weight(s.out_weight() - weight);
                if dependency_type == DependencyType::Critical {
                    s.set_critical_out_weight(s.critical_out_weight() - weight);
                }

                if s.out_weight() <= 0 && s.in_weight() > 0 {
                    sinks.push_back(source);
                }
            }
        }
    }
}
