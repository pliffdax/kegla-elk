// Copyright (c) 2008, 2018 Kiel University and others.
// Copyright (c) 2018, 2020 TypeFox GmbH and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/RecursiveGraphLayoutEngine.java,
// with core/util/LayoutAlgorithmResolver.java and the node case of ElkUtil.printElementPath.
// Changes: functions on the ELK graph; the progress monitor and the deprecated-option replacer
// (no FlowCraft option is deprecated, and unknown ones are rejected on import) are left out;
// only ELK Layered can be executed, and hierarchical, top-down and inside-self-loop layouts are
// unsupported.

use crate::alg::layered::elk_layered::LayoutObserver;
use crate::alg::layered::layered_layout_provider;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::hierarchy_handling::HierarchyHandling;
use crate::error::{class, ElkError};
use crate::graph::elk_graph::{ElkElement, ElkGraph, ElkNodeId};
use crate::graph::properties::ResolvedAlgorithm;

/// The layout algorithms elkjs 0.11.1 registers (`knownLayoutAlgorithms()`), in order.
pub const KNOWN_ALGORITHM_IDS: [&str; 11] = [
    "org.eclipse.elk.fixed",
    "org.eclipse.elk.box",
    "org.eclipse.elk.random",
    "org.eclipse.elk.layered",
    "org.eclipse.elk.stress",
    "org.eclipse.elk.mrtree",
    "org.eclipse.elk.radial",
    "org.eclipse.elk.force",
    "org.eclipse.elk.sporeOverlap",
    "org.eclipse.elk.sporeCompaction",
    "org.eclipse.elk.rectpacking",
];

const LAYERED: &str = "org.eclipse.elk.layered";

/// `RecursiveGraphLayoutEngine.layout(layoutGraph, progressMonitor)`.
pub fn layout(
    elk: &mut ElkGraph,
    layout_graph: ElkNodeId,
    observer: &mut dyn LayoutObserver,
) -> Result<(), ElkError> {
    if !elk[layout_graph].props.has(CoreOptions::RESOLVED_ALGORITHM) {
        for element in elk.tree(layout_graph) {
            if let ElkElement::Node(n) = element {
                if !elk[n].props.get(CoreOptions::NO_LAYOUT) {
                    resolve_algorithm(elk, n)?;
                }
            }
        }
    }
    layout_recursively(elk, layout_graph, observer)
}

/// `LayoutMetaDataService.getAlgorithmDataBySuffix(suffix)`.
fn algorithm_by_suffix(suffix: &str) -> Option<&'static str> {
    if suffix.is_empty() {
        return None;
    }
    let mut found = None;
    for id in KNOWN_ALGORITHM_IDS {
        if id.ends_with(suffix)
            && (suffix.len() == id.len() || id.as_bytes()[id.len() - suffix.len() - 1] == b'.')
        {
            if found.is_some() {
                return None;
            }
            found = Some(id);
        }
    }
    found
}

/// `LayoutAlgorithmResolver.resolveAlgorithm(node)`.
fn resolve_algorithm(elk: &mut ElkGraph, node: ElkNodeId) -> Result<(), ElkError> {
    let algorithm_id = elk[node].props.get_opt(CoreOptions::ALGORITHM);
    if let Some(id) = algorithm_id.as_deref().and_then(algorithm_by_suffix) {
        elk[node]
            .props
            .set(CoreOptions::RESOLVED_ALGORITHM, ResolvedAlgorithm(id));
        return Ok(());
    }
    let must_resolve = !elk[node].props.has(CoreOptions::RESOLVED_ALGORITHM)
        && (!elk[node].children.is_empty()
            || elk[node].props.get(CoreOptions::INSIDE_SELF_LOOPS_ACTIVATE));
    if must_resolve {
        match algorithm_id.as_deref() {
            None => {
                elk[node]
                    .props
                    .set(CoreOptions::RESOLVED_ALGORITHM, ResolvedAlgorithm(LAYERED));
            }
            Some(id) if id.trim().is_empty() => {
                elk[node]
                    .props
                    .set(CoreOptions::RESOLVED_ALGORITHM, ResolvedAlgorithm(LAYERED));
            }
            Some(id) => {
                return Err(ElkError::java(
                    class::UNSUPPORTED_CONFIGURATION_EXCEPTION,
                    format!(
                        "Layout algorithm '{id}' not found for {}",
                        print_element_path(elk, node)
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// `ElkUtil.printElementPath(node, builder)` for a node.
fn print_element_path(elk: &ElkGraph, node: ElkNodeId) -> String {
    let mut out = match elk[node].parent {
        Some(p) => format!("{} > ", print_element_path(elk, p)),
        None => "Root ".to_owned(),
    };
    out.push_str("Node");
    if let Some(id) = elk[node].identifier.as_deref().filter(|s| !s.is_empty()) {
        out.push(' ');
        out.push_str(id);
        return out;
    }
    for &label in &elk[node].labels {
        if let Some(text) = elk[label].text.as_deref().filter(|s| !s.is_empty()) {
            out.push(' ');
            out.push_str(text);
            return out;
        }
    }
    out
}

/// `layoutRecursively(layoutNode, testController, progressMonitor)`.
fn layout_recursively(
    elk: &mut ElkGraph,
    layout_node: ElkNodeId,
    observer: &mut dyn LayoutObserver,
) -> Result<(), ElkError> {
    if elk[layout_node].props.get(CoreOptions::NO_LAYOUT) {
        return Ok(());
    }
    let has_children = !elk[layout_node].children.is_empty();
    if elk[layout_node]
        .props
        .get(CoreOptions::INSIDE_SELF_LOOPS_ACTIVATE)
    {
        return Err(ElkError::unsupported("inside self loops"));
    }
    if !has_children {
        return Ok(());
    }

    let Some(algorithm) = elk[layout_node]
        .props
        .get_opt(CoreOptions::RESOLVED_ALGORITHM)
    else {
        return Err(ElkError::java(
            class::UNSUPPORTED_CONFIGURATION_EXCEPTION,
            "Resolved algorithm is not set; apply a LayoutAlgorithmResolver before computing layout.",
        ));
    };

    // evaluateHierarchyHandlingInheritance(layoutNode)
    if elk[layout_node].props.get(CoreOptions::HIERARCHY_HANDLING) == HierarchyHandling::Inherit {
        let handling = match elk[layout_node].parent {
            None => HierarchyHandling::SeparateChildren,
            Some(p) => elk[p].props.get(CoreOptions::HIERARCHY_HANDLING),
        };
        elk[layout_node]
            .props
            .set(CoreOptions::HIERARCHY_HANDLING, handling);
    }

    if elk[layout_node].props.get(CoreOptions::HIERARCHY_HANDLING)
        == HierarchyHandling::IncludeChildren
    {
        return Err(ElkError::unsupported("hierarchy handling INCLUDE_CHILDREN"));
    }
    if elk[layout_node].props.get(CoreOptions::TOPDOWN_LAYOUT) {
        return Err(ElkError::unsupported("top-down layout"));
    }
    for child in elk[layout_node].children.clone() {
        layout_recursively(elk, child, observer)?;
        // applyConfiguredNodeScaling(child): the scale factor is 1 unless set, and it cannot be.
        if elk[child].props.get(CoreOptions::SCALE_FACTOR) != 1.0 {
            return Err(ElkError::unsupported("elk.scaleFactor"));
        }
    }

    // executeAlgorithm(layoutNode, algorithmData, ...)
    if algorithm.0 != LAYERED {
        return Err(ElkError::unsupported(format!(
            "layout algorithm {}",
            algorithm.0
        )));
    }
    layered_layout_provider::layout(elk, layout_node, observer)
}
