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
// orthogonal/HyperEdgeSegment.java. Changes: segments and their dependencies live in one arena
// (HyperEdgeSegments) and refer to each other by index, so the methods that follow references
// (addPortPositions, simulateSplit, splitAt, isDummy) are the arena's; the routing strategy a
// segment keeps is its RoutingDirection (None for the self loop router's segments, Java's null),
// which names the strategy whose getPortPositionOnHyperNode and getSourcePortSide it calls; the
// LinkedLists of connection coordinates are vectors. insertSorted reads each element with
// floatValue(), which GWT compiles to the value itself (no rounding to single precision), so it
// compares the double. compareTo, equals and hashCode are by mark: compareTo where Java sorts
// segments in a TreeSet (HyperEdgeCycleDetector), equals and hashCode in the splitter's
// LinkedHashSet (SegmentByMark). toString (debug output) is left out.

use super::direction::base_routing_direction_strategy;
use super::direction::routing_direction::RoutingDirection;
use super::hyper_edge_segment_dependency::{self, DependencyType, HyperEdgeSegmentDependency};
use crate::alg::layered::graph::{LGraphArena, PortId};
use crate::java::lang::math;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{HashKey, HashMap, JavaHash};

/// A segment, by its index in [`HyperEdgeSegments`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SegmentId(pub usize);

/// A dependency, by its index in [`HyperEdgeSegments`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DependencyId(pub usize);

/// `HyperEdgeSegment`: a vertical segment of a hyperedge, a node of the conflict graph.
#[derive(Debug)]
pub struct HyperEdgeSegment {
    routing_strategy: Option<RoutingDirection>,
    ports: Vec<PortId>,
    /// `mark`: used by `HyperEdgeCycleDetector` and as the segment's ordering.
    pub mark: i32,
    routing_slot: i32,
    start_position: f64,
    end_position: f64,
    incoming_connection_coordinates: Vec<f64>,
    outgoing_connection_coordinates: Vec<f64>,
    outgoing_segment_dependencies: Vec<DependencyId>,
    out_dep_weight: i32,
    critical_out_dep_weight: i32,
    incoming_segment_dependencies: Vec<DependencyId>,
    in_dep_weight: i32,
    critical_in_dep_weight: i32,
    split_partner: Option<SegmentId>,
    split_by: Option<SegmentId>,
}

impl HyperEdgeSegment {
    /// `new HyperEdgeSegment(routingStrategy)`.
    fn new(routing_strategy: Option<RoutingDirection>) -> Self {
        HyperEdgeSegment {
            routing_strategy,
            ports: Vec::new(),
            mark: 0,
            routing_slot: 0,
            start_position: f64::NAN,
            end_position: f64::NAN,
            incoming_connection_coordinates: Vec::new(),
            outgoing_connection_coordinates: Vec::new(),
            outgoing_segment_dependencies: Vec::new(),
            out_dep_weight: 0,
            critical_out_dep_weight: 0,
            incoming_segment_dependencies: Vec::new(),
            in_dep_weight: 0,
            critical_in_dep_weight: 0,
            split_partner: None,
            split_by: None,
        }
    }

    /// `getPorts()`.
    pub fn ports(&self) -> &[PortId] {
        &self.ports
    }

    /// `getRoutingSlot()`.
    pub fn routing_slot(&self) -> i32 {
        self.routing_slot
    }

    /// `setRoutingSlot(slot)`.
    pub fn set_routing_slot(&mut self, slot: i32) {
        self.routing_slot = slot;
    }

    /// `getStartCoordinate()`.
    pub fn start_coordinate(&self) -> f64 {
        self.start_position
    }

    /// `getEndCoordinate()`.
    pub fn end_coordinate(&self) -> f64 {
        self.end_position
    }

    /// `getIncomingConnectionCoordinates()`.
    pub fn incoming_connection_coordinates(&self) -> &[f64] {
        &self.incoming_connection_coordinates
    }

    /// `getOutgoingConnectionCoordinates()`.
    pub fn outgoing_connection_coordinates(&self) -> &[f64] {
        &self.outgoing_connection_coordinates
    }

    /// `getIncomingConnectionCoordinates()`, to change it.
    pub fn incoming_connection_coordinates_mut(&mut self) -> &mut Vec<f64> {
        &mut self.incoming_connection_coordinates
    }

    /// `getOutgoingConnectionCoordinates()`, to change it.
    pub fn outgoing_connection_coordinates_mut(&mut self) -> &mut Vec<f64> {
        &mut self.outgoing_connection_coordinates
    }

    /// `getOutgoingSegmentDependencies()`.
    pub fn outgoing_segment_dependencies(&self) -> &[DependencyId] {
        &self.outgoing_segment_dependencies
    }

    /// `getIncomingSegmentDependencies()`.
    pub fn incoming_segment_dependencies(&self) -> &[DependencyId] {
        &self.incoming_segment_dependencies
    }

    /// `getOutWeight()`.
    pub fn out_weight(&self) -> i32 {
        self.out_dep_weight
    }

    /// `setOutWeight(outWeight)`.
    pub fn set_out_weight(&mut self, out_weight: i32) {
        self.out_dep_weight = out_weight;
    }

    /// `getCriticalOutWeight()`.
    pub fn critical_out_weight(&self) -> i32 {
        self.critical_out_dep_weight
    }

    /// `setCriticalOutWeight(outWeight)`.
    pub fn set_critical_out_weight(&mut self, out_weight: i32) {
        self.critical_out_dep_weight = out_weight;
    }

    /// `getInWeight()`.
    pub fn in_weight(&self) -> i32 {
        self.in_dep_weight
    }

    /// `setInWeight(inWeight)`.
    pub fn set_in_weight(&mut self, in_weight: i32) {
        self.in_dep_weight = in_weight;
    }

    /// `getCriticalInWeight()`.
    pub fn critical_in_weight(&self) -> i32 {
        self.critical_in_dep_weight
    }

    /// `setCriticalInWeight(inWeight)`.
    pub fn set_critical_in_weight(&mut self, in_weight: i32) {
        self.critical_in_dep_weight = in_weight;
    }

    /// `getSplitPartner()`.
    pub fn split_partner(&self) -> Option<SegmentId> {
        self.split_partner
    }

    /// `setSplitPartner(splitPartner)`.
    pub fn set_split_partner(&mut self, split_partner: Option<SegmentId>) {
        self.split_partner = split_partner;
    }

    /// `getSplitBy()`.
    pub fn split_by(&self) -> Option<SegmentId> {
        self.split_by
    }

    /// `setSplitBy(splitBy)`.
    pub fn set_split_by(&mut self, split_by: Option<SegmentId>) {
        self.split_by = split_by;
    }

    /// `getLength()`.
    pub fn length(&self) -> f64 {
        self.end_coordinate() - self.start_coordinate()
    }

    /// `representsHyperedge()`: more than two connections.
    pub fn represents_hyperedge(&self) -> bool {
        self.incoming_connection_coordinates().len() + self.outgoing_connection_coordinates().len()
            > 2
    }

    /// `isDummy()`: a split partner that was not split itself.
    pub fn is_dummy(&self) -> bool {
        self.split_partner.is_some() && self.split_by.is_none()
    }

    /// `recomputeExtent()`: start and end from the connection coordinates.
    pub fn recompute_extent(&mut self) {
        self.start_position = f64::NAN;
        self.end_position = f64::NAN;

        let incoming = std::mem::take(&mut self.incoming_connection_coordinates);
        self.recompute_extent_of(&incoming);
        self.incoming_connection_coordinates = incoming;
        let outgoing = std::mem::take(&mut self.outgoing_connection_coordinates);
        self.recompute_extent_of(&outgoing);
        self.outgoing_connection_coordinates = outgoing;
    }

    /// `recomputeExtent(positions)`.
    fn recompute_extent_of(&mut self, positions: &[f64]) {
        // this code assumes that the positions are sorted ascendingly
        if let (Some(&first), Some(&last)) = (positions.first(), positions.last()) {
            // set new start position
            if self.start_position.is_nan() {
                self.start_position = first;
            } else {
                self.start_position = math::min(self.start_position, first);
            }

            // set new end position
            if self.end_position.is_nan() {
                self.end_position = last;
            } else {
                self.end_position = math::max(self.end_position, last);
            }
        }
    }

    /// `compareTo(other)`: by mark.
    pub fn compare_to(&self, other: &HyperEdgeSegment) -> i32 {
        self.mark - other.mark
    }
}

/// `insertSorted(list, value)`: inserts the value before the first greater element, unless an
/// equal one is present.
fn insert_sorted(list: &mut Vec<f64>, value: f64) {
    let mut index = 0;
    while index < list.len() {
        let next = list[index];
        index += 1;
        #[allow(clippy::float_cmp)]
        if next == value {
            // an exactly equal value is already present in the list
            return;
        } else if next > value {
            index -= 1;
            break;
        }
    }
    list.insert(index, value);
}

/// A segment as a key of a GWT hash container: `hashCode()` and `equals()` by mark.
#[derive(Clone, Copy, Debug)]
pub struct SegmentByMark {
    pub mark: i32,
    pub segment: SegmentId,
}

impl JavaHash for SegmentByMark {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Code(self.mark)
    }
    fn java_equals(&self, other: &Self) -> bool {
        self.mark == other.mark
    }
}

/// The segments and dependencies of one conflict graph.
#[derive(Debug, Default)]
pub struct HyperEdgeSegments {
    pub segments: Vec<HyperEdgeSegment>,
    pub dependencies: Vec<HyperEdgeSegmentDependency>,
}

impl std::ops::Index<SegmentId> for HyperEdgeSegments {
    type Output = HyperEdgeSegment;
    fn index(&self, id: SegmentId) -> &HyperEdgeSegment {
        &self.segments[id.0]
    }
}

impl std::ops::IndexMut<SegmentId> for HyperEdgeSegments {
    fn index_mut(&mut self, id: SegmentId) -> &mut HyperEdgeSegment {
        &mut self.segments[id.0]
    }
}

impl std::ops::Index<DependencyId> for HyperEdgeSegments {
    type Output = HyperEdgeSegmentDependency;
    fn index(&self, id: DependencyId) -> &HyperEdgeSegmentDependency {
        &self.dependencies[id.0]
    }
}

impl HyperEdgeSegments {
    /// `new HyperEdgeSegment(routingStrategy)` with no routing strategy (`null`, as the routing
    /// slot assigner makes them).
    pub fn new_segment(&mut self) -> SegmentId {
        self.new_segment_with(None)
    }

    /// `new HyperEdgeSegment(routingStrategy)`.
    pub fn new_segment_with(&mut self, routing_strategy: Option<RoutingDirection>) -> SegmentId {
        let id = SegmentId(self.segments.len());
        self.segments.push(HyperEdgeSegment::new(routing_strategy));
        id
    }

    /// `addPortPositions(port, hyperEdgeSegmentMap)`: adds the port and, recursively, every port
    /// connected to it that the map does not have yet.
    pub fn add_port_positions(
        &mut self,
        segment: SegmentId,
        g: &LGraphArena,
        port: PortId,
        hyper_edge_segment_map: &mut HashMap<IdentityKey<PortId>, SegmentId>,
    ) {
        hyper_edge_segment_map.insert(g.port_key(port), segment);
        self[segment].ports.push(port);
        let routing_strategy = self[segment]
            .routing_strategy
            .expect("a segment of the edge router has a routing strategy");
        let port_pos =
            base_routing_direction_strategy::port_position_on_hyper_node(routing_strategy, g, port);

        // add the new port position to the respective list
        if g[port].side == base_routing_direction_strategy::source_port_side(routing_strategy) {
            insert_sorted(&mut self[segment].incoming_connection_coordinates, port_pos);
        } else {
            insert_sorted(&mut self[segment].outgoing_connection_coordinates, port_pos);
        }

        // update start and end coordinates
        self[segment].recompute_extent();

        // add connected ports
        for other_port in g.port_connected_ports(port) {
            if !hyper_edge_segment_map.contains_key(&g.port_key(other_port)) {
                self.add_port_positions(segment, g, other_port, hyper_edge_segment_map);
            }
        }
    }

    /// `simulateSplit()`: two new segments as a split of this one would make them, without the
    /// connecting coordinate and without changing this one.
    pub fn simulate_split(&mut self, segment: SegmentId) -> (SegmentId, SegmentId) {
        let routing_strategy = self[segment].routing_strategy;
        let new_split = self.new_segment_with(routing_strategy);
        let new_split_partner = self.new_segment_with(routing_strategy);

        let incoming = self[segment].incoming_connection_coordinates.clone();
        self[new_split]
            .incoming_connection_coordinates
            .extend(incoming);
        self[new_split].split_by = self[segment].split_by;
        self[new_split].split_partner = Some(new_split_partner);
        self[new_split].recompute_extent();

        let outgoing = self[segment].outgoing_connection_coordinates.clone();
        self[new_split_partner]
            .outgoing_connection_coordinates
            .extend(outgoing);
        self[new_split_partner].split_partner = Some(new_split);
        self[new_split_partner].recompute_extent();

        (new_split, new_split_partner)
    }

    /// `splitAt(splitPosition)`: moves the outgoing connections to a new split partner, links
    /// the two at the position and removes every dependency of this segment.
    pub fn split_at(&mut self, segment: SegmentId, split_position: f64) -> SegmentId {
        let routing_strategy = self[segment].routing_strategy;
        let split_partner = self.new_segment_with(routing_strategy);
        self[segment].split_partner = Some(split_partner);
        self[split_partner].set_split_partner(Some(segment));

        // Move all target positions over to the new segment
        let outgoing = std::mem::take(&mut self[segment].outgoing_connection_coordinates);
        self[split_partner]
            .outgoing_connection_coordinates
            .extend(outgoing);

        // Link the two
        self[segment]
            .outgoing_connection_coordinates
            .push(split_position);
        self[split_partner]
            .incoming_connection_coordinates
            .push(split_position);

        // Recompute their outer coordinates
        self[segment].recompute_extent();
        self[split_partner].recompute_extent();

        // Clear dependencies so they can be regenerated later. We could try to be smart about
        // updating them, but that would be more complicated code, so this will do just fine
        while let Some(&dependency) = self[segment].incoming_segment_dependencies.first() {
            hyper_edge_segment_dependency::remove(self, dependency);
        }

        while let Some(&dependency) = self[segment].outgoing_segment_dependencies.first() {
            hyper_edge_segment_dependency::remove(self, dependency);
        }

        split_partner
    }

    /// `new HyperEdgeSegmentDependency(type, source, target, weight)`: the dependency, added to
    /// the dependency lists of its source and target.
    pub(super) fn new_dependency(
        &mut self,
        dependency_type: DependencyType,
        source: SegmentId,
        target: SegmentId,
        weight: i32,
    ) -> DependencyId {
        let id = DependencyId(self.dependencies.len());
        self.dependencies.push(HyperEdgeSegmentDependency {
            dependency_type,
            source: None,
            target: None,
            weight,
        });
        self.dependency_set_source(id, Some(source));
        self.dependency_set_target(id, Some(target));
        id
    }

    /// `HyperEdgeSegmentDependency.setSource(newSource)`: moves the dependency from its source's
    /// outgoing dependencies to the new source's.
    pub fn dependency_set_source(
        &mut self,
        dependency: DependencyId,
        new_source: Option<SegmentId>,
    ) {
        if let Some(source) = self.dependencies[dependency.0].source {
            remove_first(
                &mut self.segments[source.0].outgoing_segment_dependencies,
                dependency,
            );
        }

        self.dependencies[dependency.0].source = new_source;

        if let Some(source) = new_source {
            self.segments[source.0]
                .outgoing_segment_dependencies
                .push(dependency);
        }
    }

    /// `HyperEdgeSegmentDependency.setTarget(newTarget)`: moves the dependency from its target's
    /// incoming dependencies to the new target's.
    pub fn dependency_set_target(
        &mut self,
        dependency: DependencyId,
        new_target: Option<SegmentId>,
    ) {
        if let Some(target) = self.dependencies[dependency.0].target {
            remove_first(
                &mut self.segments[target.0].incoming_segment_dependencies,
                dependency,
            );
        }

        self.dependencies[dependency.0].target = new_target;

        if let Some(target) = new_target {
            self.segments[target.0]
                .incoming_segment_dependencies
                .push(dependency);
        }
    }
}

/// `List.remove(Object)`: removes the first occurrence.
fn remove_first<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if let Some(i) = list.iter().position(|x| *x == item) {
        list.remove(i);
    }
}
