// Copyright (c) 2014, 2019 Kiel University and others.
// Copyright (c) 2014, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/
// LGraphAdapters.java, with the interfaces it implements from
// plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/util/adapters/GraphAdapters.java.
// Changes: the adapters are small Copy structs naming an element of the arena, and every method
// takes the arena; `GraphAdapters`' interfaces are not traits, since the LGraph adapters are the
// only implementation the ported code uses (the ElkGraph adapters serve hierarchy). The lists
// of label, port and edge adapters are built on each call instead of once (the code that uses
// them changes no list while it holds one); the list of node adapters is built once, as in
// Java. `getProperty` is `props(g)`. `sortPortList` and `PortComparator` have no caller in the
// ported code and are left out.

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, LabelId, NodeId, NodeType, PortId};
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::core::math::kvector::KVector;
use crate::core::math::spacing::Spacing;
use crate::core::options::port_side::PortSide;
use crate::graph::properties::Properties;

/// `LGraphAdapters.adapt(graph, transparentNorthSouthEdges, transparentCommentNodes,
/// nodeFilter)`.
pub fn adapt(
    graph: GraphId,
    transparent_north_south_edges: bool,
    transparent_comment_nodes: bool,
    node_filter: fn(&LGraphArena, NodeId) -> bool,
) -> LGraphAdapter {
    LGraphAdapter {
        element: graph,
        node_adapters: None,
        transparent_north_south_edges,
        transparent_comment_nodes,
        node_filter,
    }
}

/// `LGraphAdapters.adapt(graph, transparentNorthSouthEdges)`: every node, no comment nodes.
pub fn adapt_all(graph: GraphId, transparent_north_south_edges: bool) -> LGraphAdapter {
    adapt(graph, transparent_north_south_edges, false, |_, _| true)
}

/// `LGraphAdapter`: the layered graph seen through `GraphAdapter`.
#[derive(Debug)]
pub struct LGraphAdapter {
    pub element: GraphId,
    node_adapters: Option<Vec<LNodeAdapter>>,
    transparent_north_south_edges: bool,
    transparent_comment_nodes: bool,
    node_filter: fn(&LGraphArena, NodeId) -> bool,
}

impl LGraphAdapter {
    /// `getSize()`.
    pub fn get_size(&self, g: &LGraphArena) -> KVector {
        g[self.element].size
    }

    /// `getProperty` / `hasProperty`: the graph's properties.
    pub fn props<'a>(&self, g: &'a LGraphArena) -> &'a Properties {
        &g[self.element].props
    }

    /// `getProperty` of a property whose default Java stores on first read (a `Cloneable`
    /// default): the graph's properties for changing.
    pub fn props_mut<'a>(&self, g: &'a mut LGraphArena) -> &'a mut Properties {
        &mut g[self.element].props
    }

    /// `getNodes()`: an adapter for each node of each layer that passes the filter (layerless
    /// nodes are ignored), followed, with transparent comment nodes, by its top and bottom
    /// comment boxes. Built on the first call and kept.
    pub fn get_nodes(&mut self, g: &LGraphArena) -> Vec<LNodeAdapter> {
        if self.node_adapters.is_none() {
            let mut node_adapters = Vec::new();
            // We completely ignore layerless nodes here since they are currently not of interest
            // to anyone using these adapters
            for &l in &g[self.element].layers {
                for &n in &g[l].nodes {
                    if (self.node_filter)(g, n) {
                        node_adapters.push(LNodeAdapter::new(
                            Some(self.element),
                            n,
                            self.transparent_north_south_edges,
                        ));
                        if self.transparent_comment_nodes {
                            if let Some(comments) =
                                g[n].props.get_opt(InternalProperties::TOP_COMMENTS)
                            {
                                for comment in comments {
                                    node_adapters.push(LNodeAdapter::new(
                                        Some(self.element),
                                        comment,
                                        false,
                                    ));
                                }
                            }
                            if let Some(comments) =
                                g[n].props.get_opt(InternalProperties::BOTTOM_COMMENTS)
                            {
                                for comment in comments {
                                    node_adapters.push(LNodeAdapter::new(
                                        Some(self.element),
                                        comment,
                                        false,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            self.node_adapters = Some(node_adapters);
        }
        self.node_adapters.clone().unwrap_or_default()
    }

    /// `getVolatileId()`.
    pub fn get_volatile_id(&self, g: &LGraphArena) -> i32 {
        g[self.element].id
    }
}

/// `LNodeAdapter`.
#[derive(Clone, Copy, Debug)]
pub struct LNodeAdapter {
    /// `parentGraphAdapter`: the graph of the adapter that made this one, if any.
    parent: Option<GraphId>,
    pub element: NodeId,
    transparent_north_south_edges: bool,
}

impl LNodeAdapter {
    pub fn new(
        parent: Option<GraphId>,
        element: NodeId,
        transparent_north_south_edges: bool,
    ) -> Self {
        LNodeAdapter {
            parent,
            element,
            transparent_north_south_edges,
        }
    }

    /// `getGraph()`: the graph adapter's graph, `None` for a node adapted on its own.
    pub fn get_graph(&self) -> Option<GraphId> {
        self.parent
    }

    /// `getSize()`.
    pub fn get_size(&self, g: &LGraphArena) -> KVector {
        g[self.element].size
    }

    /// `setSize(size)`.
    pub fn set_size(&self, g: &mut LGraphArena, size: KVector) {
        g[self.element].size.x = size.x;
        g[self.element].size.y = size.y;
    }

    /// `getPosition()`.
    pub fn get_position(&self, g: &LGraphArena) -> KVector {
        g[self.element].pos
    }

    /// `getProperty` / `hasProperty`.
    pub fn props<'a>(&self, g: &'a LGraphArena) -> &'a Properties {
        &g[self.element].props
    }

    /// The properties for a read that stores a `Cloneable` default, as `getProperty` does.
    pub fn props_mut<'a>(&self, g: &'a mut LGraphArena) -> &'a mut Properties {
        &mut g[self.element].props
    }

    /// `getLabels()`.
    pub fn get_labels(&self, g: &LGraphArena) -> Vec<LLabelAdapter> {
        g[self.element]
            .labels
            .iter()
            .map(|&l| LLabelAdapter { element: l })
            .collect()
    }

    /// `getPorts()`.
    pub fn get_ports(&self, g: &LGraphArena) -> Vec<LPortAdapter> {
        g[self.element]
            .ports
            .iter()
            .map(|&p| LPortAdapter::new(p, self.transparent_north_south_edges))
            .collect()
    }

    /// `getIncomingEdges()`: none, the layered graph has no edges connected to nodes directly.
    pub fn get_incoming_edges(&self) -> Vec<LEdgeAdapter> {
        // we have no directly connected edges
        Vec::new()
    }

    /// `getOutgoingEdges()`: none.
    pub fn get_outgoing_edges(&self) -> Vec<LEdgeAdapter> {
        // we have no directly connected edges
        Vec::new()
    }

    /// `isCompoundNode()`.
    pub fn is_compound_node(&self, g: &LGraphArena) -> bool {
        g[self.element].props.get(InternalProperties::COMPOUND_NODE)
    }

    /// `getPadding()`: a copy.
    pub fn get_padding(&self, g: &LGraphArena) -> Spacing {
        let l_padding = g[self.element].padding;
        Spacing::new(
            l_padding.top,
            l_padding.right,
            l_padding.bottom,
            l_padding.left,
        )
    }

    /// `setPadding(padding)`.
    pub fn set_padding(&self, g: &mut LGraphArena, padding: &Spacing) {
        let p = &mut g[self.element].padding;
        p.left = padding.left;
        p.top = padding.top;
        p.right = padding.right;
        p.bottom = padding.bottom;
    }

    /// `getMargin()`: a copy.
    pub fn get_margin(&self, g: &LGraphArena) -> Spacing {
        let lmargins = g[self.element].margin;
        Spacing::new(lmargins.top, lmargins.right, lmargins.bottom, lmargins.left)
    }

    /// `setMargin(margin)`.
    pub fn set_margin(&self, g: &mut LGraphArena, margin: &Spacing) {
        let m = &mut g[self.element].margin;
        m.left = margin.left;
        m.top = margin.top;
        m.right = margin.right;
        m.bottom = margin.bottom;
    }

    /// `getVolatileId()`.
    pub fn get_volatile_id(&self, g: &LGraphArena) -> i32 {
        g[self.element].id
    }

    /// `setVolatileId(volatileId)`.
    pub fn set_volatile_id(&self, g: &mut LGraphArena, volatile_id: i32) {
        g[self.element].id = volatile_id;
    }
}

/// `LPortAdapter`.
#[derive(Clone, Copy, Debug)]
pub struct LPortAdapter {
    pub element: PortId,
    transparent_north_south_edges: bool,
}

impl LPortAdapter {
    pub fn new(element: PortId, transparent_north_south_edges: bool) -> Self {
        LPortAdapter {
            element,
            transparent_north_south_edges,
        }
    }

    /// `getSize()`.
    pub fn get_size(&self, g: &LGraphArena) -> KVector {
        g[self.element].size
    }

    /// `getPosition()`.
    pub fn get_position(&self, g: &LGraphArena) -> KVector {
        g[self.element].pos
    }

    /// `setPosition(pos)`.
    pub fn set_position(&self, g: &mut LGraphArena, pos: KVector) {
        g[self.element].pos.x = pos.x;
        g[self.element].pos.y = pos.y;
    }

    /// `getProperty` / `hasProperty`.
    pub fn props<'a>(&self, g: &'a LGraphArena) -> &'a Properties {
        &g[self.element].props
    }

    /// `getSide()`.
    pub fn get_side(&self, g: &LGraphArena) -> PortSide {
        g[self.element].side
    }

    /// `getLabels()`.
    pub fn get_labels(&self, g: &LGraphArena) -> Vec<LLabelAdapter> {
        g[self.element]
            .labels
            .iter()
            .map(|&l| LLabelAdapter { element: l })
            .collect()
    }

    /// `getMargin()`: a copy.
    pub fn get_margin(&self, g: &LGraphArena) -> Spacing {
        let lmargins = g[self.element].margin;
        Spacing::new(lmargins.top, lmargins.right, lmargins.bottom, lmargins.left)
    }

    /// `setMargin(margin)`.
    pub fn set_margin(&self, g: &mut LGraphArena, margin: &Spacing) {
        let m = &mut g[self.element].margin;
        m.left = margin.left;
        m.top = margin.top;
        m.right = margin.right;
        m.bottom = margin.bottom;
    }

    /// `getIncomingEdges()`: the port's incoming edges, with transparent north/south edges
    /// those of its port dummy, then the incoming self loops the node's self loop holder keeps
    /// for the port. None for a port of a north/south port dummy with transparent edges.
    pub fn get_incoming_edges(&self, g: &LGraphArena) -> Vec<LEdgeAdapter> {
        self.edges(g, true)
    }

    /// `getOutgoingEdges()`: as [`get_incoming_edges`](Self::get_incoming_edges), outgoing.
    pub fn get_outgoing_edges(&self, g: &LGraphArena) -> Vec<LEdgeAdapter> {
        self.edges(g, false)
    }

    fn edges(&self, g: &LGraphArena, incoming: bool) -> Vec<LEdgeAdapter> {
        let port = &g[self.element];
        let node = port.owner.expect("a port of a node");
        if self.transparent_north_south_edges && g[node].node_type == NodeType::NorthSouthPort {
            return Vec::new();
        }
        let edges_of = |p: &crate::alg::layered::graph::LPort| -> Vec<EdgeId> {
            if incoming {
                p.incoming_edges.clone()
            } else {
                p.outgoing_edges.clone()
            }
        };
        let mut adapters: Vec<LEdgeAdapter> = edges_of(port)
            .into_iter()
            .map(|e| LEdgeAdapter { element: e })
            .collect();
        if self.transparent_north_south_edges {
            if let Some(port_dummy) = port.props.get_opt(InternalProperties::PORT_DUMMY) {
                let dummy_edges = if incoming {
                    g.node_incoming_edges(port_dummy)
                } else {
                    g.node_outgoing_edges(port_dummy)
                };
                adapters.extend(dummy_edges.into_iter().map(|e| LEdgeAdapter { element: e }));
            }
        }
        // Add the edge from the self loop holder if asked for one.
        if let Some(slh) = g[node].props.get_opt(InternalProperties::SELF_LOOP_HOLDER) {
            let slh = slh.borrow();
            if let Some(slp) = slh.sl_port_map_get(&g.port_key(self.element)) {
                let sl_port = &slh.ports()[slp];
                let sl_edges = if incoming {
                    sl_port.incoming_sl_edges()
                } else {
                    sl_port.outgoing_sl_edges()
                };
                for &sle in sl_edges {
                    adapters.push(LEdgeAdapter {
                        element: slh.edges()[sle].l_edge(),
                    });
                }
            }
        }
        adapters
    }

    /// `hasCompoundConnections()`.
    pub fn has_compound_connections(&self, g: &LGraphArena) -> bool {
        g[self.element]
            .props
            .get(InternalProperties::INSIDE_CONNECTIONS)
    }

    /// `getVolatileId()`.
    pub fn get_volatile_id(&self, g: &LGraphArena) -> i32 {
        g[self.element].id
    }

    /// `setVolatileId(volatileId)`.
    pub fn set_volatile_id(&self, g: &mut LGraphArena, volatile_id: i32) {
        g[self.element].id = volatile_id;
    }
}

/// `LLabelAdapter`.
#[derive(Clone, Copy, Debug)]
pub struct LLabelAdapter {
    pub element: LabelId,
}

impl LLabelAdapter {
    /// `getSize()`.
    pub fn get_size(&self, g: &LGraphArena) -> KVector {
        g[self.element].size
    }

    /// `getPosition()`.
    pub fn get_position(&self, g: &LGraphArena) -> KVector {
        g[self.element].pos
    }

    /// `setPosition(pos)`.
    pub fn set_position(&self, g: &mut LGraphArena, pos: KVector) {
        g[self.element].pos.x = pos.x;
        g[self.element].pos.y = pos.y;
    }

    /// `getProperty` / `hasProperty`.
    pub fn props<'a>(&self, g: &'a LGraphArena) -> &'a Properties {
        &g[self.element].props
    }

    /// `getText()`.
    pub fn get_text<'a>(&self, g: &'a LGraphArena) -> &'a str {
        &g[self.element].text
    }
}

/// `LEdgeAdapter`.
#[derive(Clone, Copy, Debug)]
pub struct LEdgeAdapter {
    pub element: EdgeId,
}

impl LEdgeAdapter {
    /// `getLabels()`.
    pub fn get_labels(&self, g: &LGraphArena) -> Vec<LLabelAdapter> {
        g[self.element]
            .labels
            .iter()
            .map(|&l| LLabelAdapter { element: l })
            .collect()
    }
}
