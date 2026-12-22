// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/
// LayeredLayoutProvider.java and graph/transform/ElkGraphTransformer.java (importGraph,
// applyLayout). Changes: a function taking the ELK graph and a layout observer; compound layout
// (hierarchy handling INCLUDE_CHILDREN) and the white-box test methods are left out.

use crate::alg::layered::elk_layered::{ElkLayered, LayoutObserver};
use crate::alg::layered::graph::transform::elk_graph_importer::ElkGraphImporter;
use crate::alg::layered::graph::transform::elk_graph_layout_transferrer;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::core::options::hierarchy_handling::HierarchyHandling;
use crate::error::ElkError;
use crate::graph::elk_graph::{ElkGraph, ElkNodeId};

/// `LayeredLayoutProvider.layout(elkgraph, progressMonitor)`.
pub fn layout(
    elk: &mut ElkGraph,
    elkgraph: ElkNodeId,
    observer: &mut dyn LayoutObserver,
) -> Result<(), ElkError> {
    let (mut g, layered_graph) = ElkGraphImporter::new(elk).import_graph(elkgraph)?;

    if elk[elkgraph].props.get(LayeredOptions::HIERARCHY_HANDLING)
        == HierarchyHandling::IncludeChildren
    {
        return Err(ElkError::unsupported("hierarchy handling INCLUDE_CHILDREN"));
    }
    ElkLayered::new().do_layout(&mut g, elk, layered_graph, observer)?;

    elk_graph_layout_transferrer::apply_layout(&mut g, elk, layered_graph)
}
