// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `org.eclipse.elk.alg.layered.p5edges.orthogonal`: orthogonal edge routing (slice S8; the
//! self loop router's routing slot assigner reuses the segments, their dependencies and the
//! cycle breaking).

pub mod direction;
pub mod hyper_edge_cycle_detector;
pub mod hyper_edge_segment;
pub mod hyper_edge_segment_dependency;
pub mod hyper_edge_segment_splitter;
pub mod orthogonal_routing_generator;
