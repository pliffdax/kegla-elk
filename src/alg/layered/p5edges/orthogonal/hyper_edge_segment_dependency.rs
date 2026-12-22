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
// orthogonal/HyperEdgeSegmentDependency.java. Changes: an element of the segments' arena
// (HyperEdgeSegments, see hyper_edge_segment.rs), so creation, removal, reversal and the setters,
// which change the segments' lists, are functions on the arena; toString is left out.

use super::hyper_edge_segment::{DependencyId, HyperEdgeSegments, SegmentId};
use crate::java_enum;

java_enum! {
    /// `HyperEdgeSegmentDependency.DependencyType`.
    pub enum DependencyType {
        Regular = "REGULAR",
        Critical = "CRITICAL",
    }
}

/// `CRITICAL_DEPENDENCY_WEIGHT`: non-zero weight used for critical dependencies.
pub const CRITICAL_DEPENDENCY_WEIGHT: i32 = 1;

/// `HyperEdgeSegmentDependency`: the source segment wants a lower routing slot than the target.
#[derive(Debug)]
pub struct HyperEdgeSegmentDependency {
    pub(super) dependency_type: DependencyType,
    pub(super) source: Option<SegmentId>,
    pub(super) target: Option<SegmentId>,
    pub(super) weight: i32,
}

impl HyperEdgeSegmentDependency {
    /// `getType()`.
    pub fn dependency_type(&self) -> DependencyType {
        self.dependency_type
    }

    /// `getSource()`.
    pub fn source(&self) -> Option<SegmentId> {
        self.source
    }

    /// `getTarget()`.
    pub fn target(&self) -> Option<SegmentId> {
        self.target
    }

    /// `getWeight()`.
    pub fn weight(&self) -> i32 {
        self.weight
    }
}

/// `createAndAddRegular(source, target, weight)`.
pub fn create_and_add_regular(
    segments: &mut HyperEdgeSegments,
    source: SegmentId,
    target: SegmentId,
    weight: i32,
) -> DependencyId {
    segments.new_dependency(DependencyType::Regular, source, target, weight)
}

/// `createAndAddCritical(source, target)`.
pub fn create_and_add_critical(
    segments: &mut HyperEdgeSegments,
    source: SegmentId,
    target: SegmentId,
) -> DependencyId {
    segments.new_dependency(
        DependencyType::Critical,
        source,
        target,
        CRITICAL_DEPENDENCY_WEIGHT,
    )
}

/// `remove()`: takes the dependency out of its segments' lists.
pub fn remove(segments: &mut HyperEdgeSegments, dependency: DependencyId) {
    segments.dependency_set_source(dependency, None);
    segments.dependency_set_target(dependency, None);
}

/// `reverse()`: swaps the dependency's source and target.
pub fn reverse(segments: &mut HyperEdgeSegments, dependency: DependencyId) {
    let old_source = segments[dependency].source;
    let old_target = segments[dependency].target;

    segments.dependency_set_source(dependency, old_target);
    segments.dependency_set_target(dependency, old_source);
}
