// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `org.eclipse.elk.alg.layered.intermediate.loops.routing`: how self loops are routed around
//! their node. The polyline and spline self loop routers (and their base class
//! `AbstractSelfLoopRouter`) are not ported: FlowCraft routes orthogonally.

pub mod label_placer;
pub mod orthogonal_self_loop_router;
pub mod routing_director;
pub mod routing_slot_assigner;
