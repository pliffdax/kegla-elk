// Copyright (c) 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/options/
// Spacings.java. Changes: the spacing options are a Rust enum instead of IProperty constants;
// the graph is an index into the arena, which the lookups take as an argument; a lookup of a
// node type pair without an option, a NullPointerException in Java, panics.

use super::layered_options as LayeredOptions;
use crate::alg::layered::graph::{GraphId, LGraphArena, NodeId, NodeType};
use crate::graph::properties::Properties;
use crate::java::lang::math;
use crate::java::util::JavaEnum;

/// The spacing options Spacings refers to (`IProperty<Double>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpacingProperty {
    NodeNode,
    NodeNodeBetweenLayers,
    EdgeNode,
    EdgeNodeBetweenLayers,
    EdgeEdge,
    EdgeEdgeBetweenLayers,
    LabelNode,
    PortPort,
    LabelPortVertical,
    LabelPortHorizontal,
}

impl SpacingProperty {
    /// `holder.getProperty(property)`.
    pub fn get(self, p: &Properties) -> f64 {
        match self {
            SpacingProperty::NodeNode => p.get(LayeredOptions::SPACING_NODE_NODE),
            SpacingProperty::NodeNodeBetweenLayers => {
                p.get(LayeredOptions::SPACING_NODE_NODE_BETWEEN_LAYERS)
            }
            SpacingProperty::EdgeNode => p.get(LayeredOptions::SPACING_EDGE_NODE),
            SpacingProperty::EdgeNodeBetweenLayers => {
                p.get(LayeredOptions::SPACING_EDGE_NODE_BETWEEN_LAYERS)
            }
            SpacingProperty::EdgeEdge => p.get(LayeredOptions::SPACING_EDGE_EDGE),
            SpacingProperty::EdgeEdgeBetweenLayers => {
                p.get(LayeredOptions::SPACING_EDGE_EDGE_BETWEEN_LAYERS)
            }
            SpacingProperty::LabelNode => p.get(LayeredOptions::SPACING_LABEL_NODE),
            SpacingProperty::PortPort => p.get(LayeredOptions::SPACING_PORT_PORT),
            SpacingProperty::LabelPortVertical => {
                p.get(LayeredOptions::SPACING_LABEL_PORT_VERTICAL)
            }
            SpacingProperty::LabelPortHorizontal => {
                p.get(LayeredOptions::SPACING_LABEL_PORT_HORIZONTAL)
            }
        }
    }

    /// `holder.hasProperty(property)`.
    pub fn has(self, p: &Properties) -> bool {
        match self {
            SpacingProperty::NodeNode => p.has(LayeredOptions::SPACING_NODE_NODE),
            SpacingProperty::NodeNodeBetweenLayers => {
                p.has(LayeredOptions::SPACING_NODE_NODE_BETWEEN_LAYERS)
            }
            SpacingProperty::EdgeNode => p.has(LayeredOptions::SPACING_EDGE_NODE),
            SpacingProperty::EdgeNodeBetweenLayers => {
                p.has(LayeredOptions::SPACING_EDGE_NODE_BETWEEN_LAYERS)
            }
            SpacingProperty::EdgeEdge => p.has(LayeredOptions::SPACING_EDGE_EDGE),
            SpacingProperty::EdgeEdgeBetweenLayers => {
                p.has(LayeredOptions::SPACING_EDGE_EDGE_BETWEEN_LAYERS)
            }
            SpacingProperty::LabelNode => p.has(LayeredOptions::SPACING_LABEL_NODE),
            SpacingProperty::PortPort => p.has(LayeredOptions::SPACING_PORT_PORT),
            SpacingProperty::LabelPortVertical => {
                p.has(LayeredOptions::SPACING_LABEL_PORT_VERTICAL)
            }
            SpacingProperty::LabelPortHorizontal => {
                p.has(LayeredOptions::SPACING_LABEL_PORT_HORIZONTAL)
            }
        }
    }
}

const N: usize = 8;

/// `Spacings`: which spacing option applies between two node types, horizontally (between
/// layers) and vertically (within a layer).
#[derive(Debug)]
pub struct Spacings {
    graph: GraphId,
    node_type_spacing_options_horizontal: [[Option<SpacingProperty>; N]; N],
    node_type_spacing_options_vertical: [[Option<SpacingProperty>; N]; N],
}

impl Spacings {
    /// `new Spacings(graph)`.
    pub fn new(graph: GraphId) -> Self {
        debug_assert_eq!(NodeType::VALUES.len(), N);
        let mut s = Spacings {
            graph,
            node_type_spacing_options_horizontal: [[None; N]; N],
            node_type_spacing_options_vertical: [[None; N]; N],
        };
        s.precalculate_node_type_spacings();
        s
    }

    fn precalculate_node_type_spacings(&mut self) {
        use NodeType::*;
        use SpacingProperty as P;
        self.both_same(Normal, P::NodeNode, P::NodeNodeBetweenLayers);
        self.both(Normal, LongEdge, P::EdgeNode, P::EdgeNodeBetweenLayers);
        self.vertical(Normal, NorthSouthPort, P::EdgeNode);
        self.vertical(Normal, ExternalPort, P::EdgeNode);
        self.both(Normal, Label, P::NodeNode, P::NodeNodeBetweenLayers);

        self.both_same(LongEdge, P::EdgeEdge, P::EdgeEdgeBetweenLayers);
        self.vertical(LongEdge, NorthSouthPort, P::EdgeEdge);
        self.vertical(LongEdge, ExternalPort, P::EdgeEdge);
        self.both(LongEdge, Label, P::EdgeNode, P::EdgeNodeBetweenLayers);

        self.vertical_same(NorthSouthPort, P::EdgeEdge);
        self.vertical(NorthSouthPort, ExternalPort, P::EdgeEdge);
        self.vertical(NorthSouthPort, Label, P::LabelNode);

        self.vertical_same(ExternalPort, P::PortPort);
        self.both(
            ExternalPort,
            Label,
            P::LabelPortVertical,
            P::LabelPortHorizontal,
        );

        self.both_same(Label, P::EdgeEdge, P::EdgeEdge);

        self.both_same(BreakingPoint, P::EdgeEdge, P::EdgeEdgeBetweenLayers);
        self.both(BreakingPoint, Normal, P::EdgeNode, P::EdgeNodeBetweenLayers);
        self.both(BreakingPoint, Label, P::EdgeNode, P::EdgeNodeBetweenLayers);
        self.both(
            BreakingPoint,
            LongEdge,
            P::EdgeNode,
            P::EdgeNodeBetweenLayers,
        );
    }

    /// `nodeTypeSpacing(nt, spacing)`.
    fn vertical_same(&mut self, nt: NodeType, spacing: SpacingProperty) {
        self.node_type_spacing_options_vertical[nt.ordinal()][nt.ordinal()] = Some(spacing);
    }

    /// `nodeTypeSpacing(nt, spacingVert, spacingHorz)`.
    fn both_same(&mut self, nt: NodeType, vert: SpacingProperty, horz: SpacingProperty) {
        self.node_type_spacing_options_vertical[nt.ordinal()][nt.ordinal()] = Some(vert);
        self.node_type_spacing_options_horizontal[nt.ordinal()][nt.ordinal()] = Some(horz);
    }

    /// `nodeTypeSpacing(n1, n2, spacing)`.
    fn vertical(&mut self, n1: NodeType, n2: NodeType, spacing: SpacingProperty) {
        self.node_type_spacing_options_vertical[n1.ordinal()][n2.ordinal()] = Some(spacing);
        self.node_type_spacing_options_vertical[n2.ordinal()][n1.ordinal()] = Some(spacing);
    }

    /// `nodeTypeSpacing(n1, n2, spacingVert, spacingHorz)`.
    fn both(&mut self, n1: NodeType, n2: NodeType, vert: SpacingProperty, horz: SpacingProperty) {
        self.node_type_spacing_options_vertical[n1.ordinal()][n2.ordinal()] = Some(vert);
        self.node_type_spacing_options_vertical[n2.ordinal()][n1.ordinal()] = Some(vert);
        self.node_type_spacing_options_horizontal[n1.ordinal()][n2.ordinal()] = Some(horz);
        self.node_type_spacing_options_horizontal[n2.ordinal()][n1.ordinal()] = Some(horz);
    }

    /// `getHorizontalSpacing(n1, n2)`.
    pub fn horizontal_spacing(&self, g: &LGraphArena, n1: NodeId, n2: NodeId) -> f64 {
        Self::local_spacing(g, n1, n2, &self.node_type_spacing_options_horizontal)
    }

    /// `getHorizontalSpacing(nt1, nt2)`.
    pub fn horizontal_spacing_types(&self, g: &LGraphArena, nt1: NodeType, nt2: NodeType) -> f64 {
        self.local_spacing_types(g, nt1, nt2, &self.node_type_spacing_options_horizontal)
    }

    /// `getVerticalSpacing(n1, n2)`.
    pub fn vertical_spacing(&self, g: &LGraphArena, n1: NodeId, n2: NodeId) -> f64 {
        Self::local_spacing(g, n1, n2, &self.node_type_spacing_options_vertical)
    }

    /// `getVerticalSpacing(nt1, nt2)`.
    pub fn vertical_spacing_types(&self, g: &LGraphArena, nt1: NodeType, nt2: NodeType) -> f64 {
        self.local_spacing_types(g, nt1, nt2, &self.node_type_spacing_options_vertical)
    }

    fn local_spacing(
        g: &LGraphArena,
        n1: NodeId,
        n2: NodeId,
        mapping: &[[Option<SpacingProperty>; N]; N],
    ) -> f64 {
        let t1 = g[n1].node_type;
        let t2 = g[n2].node_type;
        let option = mapping[t1.ordinal()][t2.ordinal()]
            .expect("a spacing option for the node types (Java: NullPointerException)");
        let s1 = Self::individual_or_default(g, n1, option);
        let s2 = Self::individual_or_default(g, n2, option);
        math::max(s1, s2)
    }

    fn local_spacing_types(
        &self,
        g: &LGraphArena,
        nt1: NodeType,
        nt2: NodeType,
        mapping: &[[Option<SpacingProperty>; N]; N],
    ) -> f64 {
        let option = mapping[nt1.ordinal()][nt2.ordinal()]
            .expect("a spacing option for the node types (Java: NullPointerException)");
        option.get(&g[self.graph].props)
    }

    /// `Spacings.getIndividualOrDefault(node, property)`: the node's individual spacing if it has
    /// one, else its graph's.
    pub fn individual_or_default(g: &LGraphArena, node: NodeId, property: SpacingProperty) -> f64 {
        if let Some(individual) = g[node].props.get_opt(LayeredOptions::SPACING_INDIVIDUAL) {
            if property.has(&individual) {
                return property.get(&individual);
            }
        }
        let graph = g.node_graph(node).expect("a node of a graph");
        property.get(&g[graph].props)
    }
}
