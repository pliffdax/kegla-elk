// Copyright (c) 2012, 2022 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/components/
// SimpleRowGraphPlacer.java. Changes: functions on the arena; `(float) Math.sqrt(...)` and the
// float literals are doubles, as GWT computes them; connected component compaction
// (COMPACTION_CONNECTED_COMPONENTS, never set by FlowCraft) is unsupported and panics.

use super::abstract_graph_placer::{move_graph, move_graphs, offset_graph};
use super::component_ordering_strategy::ComponentOrderingStrategy;
use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::java::lang::{double, math};
use crate::java::util::sort;

/// `combine(components, target)`: places the components in rows and moves their nodes into
/// `target`.
pub fn combine(g: &mut LGraphArena, components: &mut [GraphId], target: GraphId) {
    if components.len() == 1 {
        let source = components[0];
        if source != target {
            g[target].layerless_nodes.clear();
            move_graph(g, target, source, 0.0, 0.0);
            let props = g[source].props.clone();
            g[target].props.copy_properties(&props);
            let padding = g[source].padding;
            g[target].padding.copy(&padding);
            g[target].size.x = g[source].size.x;
            g[target].size.y = g[source].size.y;
        }
        return;
    } else if components.is_empty() {
        g[target].layerless_nodes.clear();
        g[target].size.x = 0.0;
        g[target].size.y = 0.0;
        return;
    }
    debug_assert!(!components.contains(&target));

    sort_components(g, components, target);

    let first_component = components[0];
    g[target].layerless_nodes.clear();
    let props = g[first_component].props.clone();
    g[target].props.copy_properties(&props);

    let mut max_row_width = 0.0 /* 0.0f */;
    let mut total_area = 0.0 /* 0.0f */;
    for &graph in components.iter() {
        let size = g[graph].size;
        max_row_width = math::max(max_row_width, size.x);
        total_area += size.x * size.y;
    }
    max_row_width = math::max(
        max_row_width,
        total_area.sqrt() * g[target].props.get(LayeredOptions::ASPECT_RATIO),
    );
    let component_spacing = g[target]
        .props
        .get(LayeredOptions::SPACING_COMPONENT_COMPONENT);

    place_components(g, components, target, max_row_width, component_spacing);

    if g[first_component]
        .props
        .get(LayeredOptions::COMPACTION_CONNECTED_COMPONENTS)
    {
        unimplemented!(
            "connected components compaction (elk.layered.compaction.connectedComponents)"
        );
    }

    move_graphs(g, target, components, 0.0, 0.0);
}

/// `sortComponents(components, target)`: by the sum of the nodes' priorities, descending, then
/// by area, ascending.
pub fn sort_components(g: &mut LGraphArena, components: &mut [GraphId], target: GraphId) {
    if g[target]
        .props
        .get(LayeredOptions::CONSIDER_MODEL_ORDER_COMPONENTS)
        == ComponentOrderingStrategy::None
    {
        for &graph in components.iter() {
            let mut priority: i32 = 0;
            for &node in &g[graph].layerless_nodes {
                priority += g[node].props.get(LayeredOptions::PRIORITY);
            }
            g[graph].id = priority;
        }

        let keys: Vec<(GraphId, i32, f64)> = components
            .iter()
            .map(|&c| (c, g[c].id, g[c].size.x * g[c].size.y))
            .collect();
        let mut keyed = keys;
        sort(&mut keyed, |graph1, graph2| {
            let prio = graph2.1 - graph1.1;
            if prio == 0 {
                double::compare(graph1.2, graph2.2)
            } else {
                prio
            }
        });
        for (slot, (c, _, _)) in components.iter_mut().zip(keyed) {
            *slot = c;
        }
    }
}

/// `placeComponents(components, target, maxRowWidth, componentSpacing)`.
pub fn place_components(
    g: &mut LGraphArena,
    components: &[GraphId],
    target: GraphId,
    max_row_width: f64,
    component_spacing: f64,
) {
    let mut xpos = 0.0;
    let mut ypos = 0.0;
    let mut highest_box = 0.0;
    let mut broadest_row = component_spacing;
    for &graph in components {
        let size = g[graph].size;
        if xpos + size.x > max_row_width {
            xpos = 0.0;
            ypos += highest_box + component_spacing;
            highest_box = 0.0;
        }
        let offset = g[graph].offset;
        offset_graph(g, graph, xpos + offset.x, ypos + offset.y);
        g[graph].offset.reset();
        broadest_row = math::max(broadest_row, xpos + size.x);
        highest_box = math::max(highest_box, size.y);
        xpos += size.x + component_spacing;
    }

    g[target].size.x = broadest_row;
    g[target].size.y = ypos + highest_box;
}
