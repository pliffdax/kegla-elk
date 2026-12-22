// Copyright (c) 2016, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/util/IndividualSpacings.java.
// Changes: only `getIndividualOrInherited(NodeAdapter, IProperty)`, on the LGraph adapters (the
// one adapter implementation the ported code uses), in two forms: one for values Java does not
// clone, and one for `Cloneable` defaults (`ElkPadding`, `ElkMargin`), which the graph's
// `getProperty` stores on the graph the first time it returns them, as `MapPropertyHolder`
// does. The individual spacings holder is a `Properties`; the class's parsing and `toString` are
// left out.

use crate::alg::layered::graph::l_graph_adapters::LNodeAdapter;
use crate::alg::layered::graph::LGraphArena;
use crate::core::options::core_options as CoreOptions;
use crate::graph::properties::Defaulted;

/// `IndividualSpacings.getIndividualOrInherited(node, property)`: the node's individual value of
/// the property if it has one, else its graph's, else the property's default.
pub fn get_individual_or_inherited<P: Defaulted>(
    g: &LGraphArena,
    node: &LNodeAdapter,
    property: P,
) -> P::Value {
    let mut result = None;
    if let Some(individual_spacings) = node.props(g).get_opt(CoreOptions::SPACING_INDIVIDUAL) {
        if individual_spacings.has(property) {
            result = Some(individual_spacings.get(property));
        }
    }
    if result.is_none() {
        if let Some(graph) = node.get_graph() {
            result = Some(g[graph].props.get(property));
        }
    }
    result.unwrap_or_else(P::default_value)
}

/// [`get_individual_or_inherited`] for a property whose default is `Cloneable`: the graph's
/// `getProperty` stores the default it returns.
pub fn get_individual_or_inherited_cloneable<P: Defaulted>(
    g: &mut LGraphArena,
    node: &LNodeAdapter,
    property: P,
) -> P::Value {
    let mut result = None;
    if let Some(individual_spacings) = node.props(g).get_opt(CoreOptions::SPACING_INDIVIDUAL) {
        if individual_spacings.has(property) {
            result = Some(individual_spacings.get(property));
        }
    }
    if result.is_none() {
        if let Some(graph) = node.get_graph() {
            result = Some(g[graph].props.get_mut(property).clone());
        }
    }
    result.unwrap_or_else(P::default_value)
}
