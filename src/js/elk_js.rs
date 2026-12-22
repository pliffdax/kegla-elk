// Copyright (c) 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from elkjs 0.11.1,
// src/java/org/eclipse/elk/js/ElkJs.java (layout), as compiled into lib/elk-worker.js
// (layout_10). Changes: only the layout command, called as FlowCraft calls elk.layout(graph):
// no global layout options and no logging; the JSON graph is a value that is returned with the
// layout written into it, as elkjs returns the object it was given.

use crate::alg::layered::elk_layered::{LayoutObserver, NoObserver};
use crate::core::recursive_graph_layout_engine;
use crate::error::ElkError;
use crate::graph::elk_graph::ElkGraph;
use crate::graph::json::json_importer::JsonImporter;
use crate::java::lang::object::IdentityHashCounter;
use crate::trace::Json;

/// `elk.layout(graph)`: the graph with positions, sizes and edge sections, as elkjs 0.11.1
/// returns it (without its `$H` keys), or the error it rejects with.
pub fn layout(graph: &Json) -> Result<Json, ElkError> {
    layout_with_observer(graph, &mut NoObserver)
}

/// [`layout`], with an observer of ELK Layered's processors (see [`LayoutObserver`]).
pub fn layout_with_observer(
    graph: &Json,
    observer: &mut dyn LayoutObserver,
) -> Result<Json, ElkError> {
    if !matches!(graph, Json::Obj(_)) {
        return Err(ElkError::unsupported("a graph that is not a JSON object"));
    }
    // The object as JSON.parse made it: array-index keys first.
    let mut graph = graph.clone();
    graph.normalize_js_key_order();

    let mut elk = ElkGraph::new(IdentityHashCounter::new());
    let mut importer = JsonImporter::new();
    let elk_graph = importer.transform(&mut elk, &graph)?;

    // elk.layout(graph) passes `layoutOptions || {}`: a configurator without options, which
    // changes nothing.

    recursive_graph_layout_engine::layout(&mut elk, elk_graph, observer)?;

    // graph.put("logging", null) sets the key to undefined, which JSON.stringify leaves out.
    if graph.has_key("logging") {
        graph.remove_key("logging");
    }

    importer.transfer_layout(&elk, elk_graph, &mut graph)?;
    Ok(graph)
}
