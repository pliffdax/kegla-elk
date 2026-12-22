// Copyright (c) 2010, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/alg/ILayoutProcessor.java.
// Changes: specialised to the layered graph arena; no progress monitor (elkjs's monitor only
// records names and times); a processor reports a failed layout as an error instead of throwing.

use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::error::ElkError;

/// `ILayoutProcessor<LGraph>`: one step of ELK Layered on one graph.
pub trait ILayoutProcessor {
    /// `process(graph, progressMonitor)`.
    fn process(&mut self, g: &mut LGraphArena, graph: GraphId) -> Result<(), ElkError>;
}
