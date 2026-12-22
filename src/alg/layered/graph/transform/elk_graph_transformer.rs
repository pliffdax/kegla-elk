// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/transform/
// ElkGraphTransformer.java. Changes: importGraph and applyLayout are the importer's and the
// transferrer's entry points (elk_graph_importer.rs, elk_graph_layout_transferrer.rs); this file
// keeps getOriginIdentifier, which takes the ELK graph that holds the identifiers.

use crate::alg::layered::graph::Origin;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::graph::elk_graph::{ElkElement, ElkGraph};
use crate::graph::properties::Properties;

/// `ElkGraphTransformer.getOriginIdentifier(element)`: the identifier path of the element's
/// origin in the ELK graph (`root.child`), or `None` if the origin is not an ELK element or has
/// no identifier.
pub fn origin_identifier(elk: &ElkGraph, props: &Properties) -> Option<String> {
    let element = match props.get_opt(InternalProperties::ORIGIN)? {
        Origin::ElkNode(n) => ElkElement::Node(n),
        Origin::ElkPort(p) => ElkElement::Port(p),
        Origin::ElkEdge(e) => ElkElement::Edge(e),
        Origin::ElkLabel(l) => ElkElement::Label(l),
        _ => return None,
    };
    identifier(elk, element)
}

fn identifier(elk: &ElkGraph, element: ElkElement) -> Option<String> {
    let id = elk.identifier(element)?;
    if id.is_empty() {
        return None;
    }
    if let Some(container) = elk.container(element) {
        if !matches!(container, ElkElement::Section(_)) {
            if let Some(parent_id) = identifier(elk, container) {
                return Some(format!("{parent_id}.{id}"));
            }
        }
    }
    Some(id.to_owned())
}
