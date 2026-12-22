// Copyright (c) 2016, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p4nodes/
// NetworkSimplexPlacer.java. Changes: the fields one `process` call sets and `cleanup` clears
// are a run's state (`Run`), dropped at its end; the progress monitor is left out; the network
// simplex graph's origins are `Elem` (a layered node or port), and `NEdge.of(lEdge)` is
// `NEdge::of()`, since ELK's builder ignores that origin; `portMap` and
// `flexibleWhereSpacePermitsEdges` are GWT's `HashMap` and `HashSet`, which elkjs constructs for
// them (the Java source asks Guava for linked ones; the map is only looked up and the set's order
// decides nothing), the ports keyed by identity hash drawn where Java hashes them, the network
// simplex edges by their index; the streams are loops in the stream's order (lazy, so a filter
// sees what earlier elements' actions changed); `getPortSideView` is read through the node's
// cache as Java reads it, stale or not; the `assert` of `transformEdge` is left out, as GWT
// compiles it out; `Path` is a `Vec` of edges with its methods as functions;
// `getIndividualOrDefault` of `SPACING_PORTS_SURROUNDING` stores the graph's `Cloneable` default,
// as `getProperty` does, and so does the node's `getProperty` of it in `isFlexibleNode`.

use std::rc::Rc;

use crate::alg::layered::graph::{EdgeId, GraphId, LGraphArena, LayerId, NodeId, NodeType, PortId};
use crate::alg::layered::intermediate::intermediate_processor_strategy::IntermediateProcessorStrategy;
use crate::alg::layered::layered_phases::LayeredPhases;
use crate::alg::layered::options::graph_properties::GraphProperties;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::node_flexibility::NodeFlexibility;
use crate::alg::layered::options::spacings::{SpacingProperty, Spacings};
use crate::core::alg::i_layout_processor::ILayoutProcessor;
use crate::core::alg::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::core::math::spacing::Spacing;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::node_label_placement::NodeLabelPlacement;
use crate::core::options::port_constraints::PortConstraints;
use crate::core::options::port_side::PortSide;
use crate::error::ElkError;
use crate::java::lang::math;
use crate::java::lang::object::IdentityKey;
use crate::java::util::{HashKey, HashMap, HashSet, JavaHash};
use crate::networksimplex::{NEdge, NEdgeId, NGraph, NNode, NNodeId, NetworkSimplex};

/// `getLayoutProcessorConfiguration(graph)`: `HIERARCHY_PROCESSING_ADDITIONS` for a graph with
/// external ports, else none.
pub fn layout_processor_configuration(
    g: &LGraphArena,
    graph: GraphId,
) -> Option<LayoutProcessorConfiguration> {
    if g[graph]
        .props
        .get(InternalProperties::GRAPH_PROPERTIES)
        .contains(GraphProperties::ExternalPorts)
    {
        let mut c = LayoutProcessorConfiguration::create();
        c.add_before(
            LayeredPhases::P5EdgeRouting,
            IntermediateProcessorStrategy::HierarchicalPortPositionProcessor,
        );
        Some(c)
    } else {
        None
    }
}

// - - - - - - edge weights used in the auxiliary network simplex graph - - - - - -
/// Basis for the weight of edges.
const EDGE_WEIGHT_BASE: f64 = 4.0;
/// Smaller weight than default, since horizontal edges are more important.
const SMALL_EDGE_WEIGHT: f64 = 0.1;
/// If this factor is smaller than one straight long edges are deemed more important than
/// straight (node) paths (longer than two) identified during `preferStraightEdges`.
const LONG_EDGE_VS_PATH_FACTOR: f64 = 2.0;

/// Large weight to be applied if nodes must not change in size.
const NODE_SIZE_WEIGHT_STATIC: f64 = 10000.0;
/// Large weight to be applied if nodes must not change in size.
const NODE_SIZE_WEIGHT_FLEXIBLE: f64 = 1.0;

/// Epsilon for double equality testing.
const EPSILON: f64 = 0.00001;

/// Indicates that the node has not been visited yet.
const VISITED: i32 = -1;
/// Indicates that a node is not a `JUNCTION`.
const OTHER: i32 = 0;
/// A junction has either an incoming degree larger than two, an outgoing degree larger than two,
/// or both. Or it is a leaf node, i.e. has exactly one incident edge.
const JUNCTION: i32 = 2;

/// The element of the layered graph a network simplex node stands for (Java's
/// `LGraphElement` origin).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elem {
    Node(NodeId),
    Port(PortId),
}

/// A network simplex edge as a key of a GWT `HashSet` (it inherits `Object.hashCode()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NEdgeKey(NEdgeId);

impl JavaHash for NEdgeKey {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Identity(self.0 .0 as u64)
    }

    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

/// Implements the node placement strategy as described by Gansner et al. in the following paper.
/// It is based on the idea to convert the problem into an auxiliary graph which is layered using
/// the network simplex algorithm.
///
/// - Emden R. Gansner, Eleftherios Koutsofios, Stephen C. North, Kiem-Phong Vo, A technique for
///   drawing directed graphs. *Software Engineering* 19(3), pp. 214-230, 1993.
///
/// **Restrictions.** In this approach node positions are represented by layers, and layers are
/// integral. This means in particular that we cannot support rational positions, neither for
/// nodes nor for ports. In case such values are present in the graph we resolve them as follows:
/// nodes: the position, height, margin, and spacing of a node are summed and ceiled; ports: a
/// port's position is altered to the closest integer position.
///
/// **Favor straight edges.** The way the auxiliary graph is built allows for symmetric optimal
/// solutions, which may result in edge "stair-cases". With
/// `NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES` set, we *try* to improve this by additionally reducing
/// the number of bends.
///
/// **North/south ports and inverted ports.** Inverted ports are connected to a dummy node within
/// the same layer by an in-layer edge. In-layer edges are mostly ignored. However, to keep the
/// edges short an edge is added to the network simplex graph. North/south ports are realized
/// using dummy nodes within the same layer as the port's parent node; extra edges with a rather
/// small weight are added for them.
///
/// **Flexible ports.** Setting `NODE_PLACEMENT_NETWORK_SIMPLEX_NODE_FLEXIBILITY` on a node allows
/// to either reposition the ports on the node's border or even to increase the node's height.
/// The option only takes effect if initial port constraints are at most `FIXED_ORDER` and, in
/// case of `PORT_POSITION`, if the node is tall enough for the ports to be moved at all.
///
/// Edge weights: "regular edge" 4, 8, 32 (as opposed to 1, 2, 8 of the original paper); "node
/// size edge" flexible 1, static 10000; "port spacing edge" 0; "in-layer edge" 4; "north-south
/// edge" 0.1.
#[derive(Debug, Default)]
pub struct NetworkSimplexPlacer;

impl NetworkSimplexPlacer {
    pub fn new() -> Self {
        NetworkSimplexPlacer
    }
}

/// `NodeRep`.
#[derive(Clone, Copy, Debug)]
struct NodeRep {
    origin: NodeId,
    /// The 'head' of the node, that is the border with the lower y coordinate.
    head: NNodeId,
    /// The 'tail' of a node. That is, the border with the larger y coordinate.
    tail: NNodeId,
    /// True if `origin`'s `NodeFlexibility` doesn't equal `NodeFlexibility.NONE`.
    is_flexible: bool,
}

/// `EdgeRep`.
#[derive(Clone, Copy, Debug)]
struct EdgeRep {
    #[allow(dead_code)]
    origin: EdgeId,
    left: NEdgeId,
    right: NEdgeId,
}

impl EdgeRep {
    /// `isStraight()`: whether the edge's source and the edge's target have the same y
    /// coordinate.
    fn is_straight(&self, n: &NGraph<Elem>) -> bool {
        self.not_straight_by(n) == 0
    }

    /// `notStraightBy()`: the y coordinate difference between the edge's source and the edge's
    /// target (positive if the source has a larger y coordinate than the target, negative if
    /// lower, zero if the edge is straight).
    fn not_straight_by(&self, n: &NGraph<Elem>) -> i32 {
        let left = n.edge(self.left);
        let right = n.edge(self.right);
        (n.node(left.target).layer - left.delta) - (n.node(right.target).layer - right.delta)
    }
}

/// `Path`, a list of edges.
type Path = Vec<EdgeId>;

/// The state of one `process` call: the fields Java sets in `process` and `prepare` and clears in
/// `cleanup`.
struct Run<'a> {
    /// The `LGraph` to be handled.
    g: &'a mut LGraphArena,
    l_graph: GraphId,
    /// The spacings of the graph.
    spacings: Rc<Spacings>,
    /// The internally used network simplex graph.
    n_graph: NGraph<Elem>,
    /// Mapping of the internal representations of nodes, indexed by `LNode.id`.
    node_reps: Vec<Option<NodeRep>>,
    /// Mapping of the internal representations of edges, indexed by `LEdge.id`.
    edge_reps: Vec<Option<EdgeRep>>,
    /// Mapping of network simplex nodes to the graph elements they represent.
    port_map: HashMap<IdentityKey<PortId>, NNodeId>,
    /// Node count of `l_graph`.
    node_count: usize,
    edge_count: usize,
    // used for edge straightening
    /// Internal book keeping array for the case that `NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES` is
    /// used. Indexed by `LNode.id`.
    node_state: Vec<i32>,
    two_paths: Vec<Path>,
    crossing: Vec<bool>,
    // used for a special version of node flexibility
    flexible_where_space_permits_edges: HashSet<NEdgeKey>,
}

impl ILayoutProcessor for NetworkSimplexPlacer {
    fn process(&mut self, g: &mut LGraphArena, layered_graph: GraphId) -> Result<(), ElkError> {
        let spacings = g[layered_graph]
            .props
            .get_opt(InternalProperties::SPACINGS)
            .expect("the graph's spacings (GraphConfigurator)");
        let mut run = Run {
            g,
            l_graph: layered_graph,
            spacings,
            n_graph: NGraph::new(),
            node_reps: Vec::new(),
            edge_reps: Vec::new(),
            port_map: HashMap::new(),
            node_count: 0,
            edge_count: 0,
            node_state: Vec::new(),
            two_paths: Vec::new(),
            crossing: Vec::new(),
            flexible_where_space_permits_edges: HashSet::new(),
        };
        run.process();
        Ok(())
    }
}

impl Run<'_> {
    fn process(&mut self) {
        // -------------------------------
        // #1 build the auxiliary graph
        // -------------------------------
        self.prepare();

        self.build_initial_auxiliary_graph();

        self.insert_north_south_auxiliary_edges();
        self.insert_in_layer_edge_auxiliary_edges();

        if self.g[self.l_graph]
            .props
            .get_opt(LayeredOptions::NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES)
            .expect(
                "java.lang.NullPointerException: favorStraightEdges (GraphConfigurator sets it)",
            )
        {
            self.prefer_straight_edges();
        }

        // make sure the ngraph is connected. Cases where this doesn't have to be the case include
        //  hierarchical nodes with unconnected ports that are (in the case of hierarchical
        //  layout) converted into unconnected dummy nodes
        self.n_graph.make_connected();

        // --------------------------------
        // #2 execute the network simplex
        // --------------------------------
        // compared to NetworkSimplexLayerer a significantly larger iteration limit is selected
        // here because the node placement uses an auxiliary graph with larger node and edge
        // count
        let iter_limit = self.g[self.l_graph].props.get(LayeredOptions::THOROUGHNESS)
            * self.n_graph.nodes.len() as i32;

        NetworkSimplex::for_graph(&mut self.n_graph)
            .with_iteration_limit(iter_limit)
            .with_balancing(false)
            .execute();

        // every individual node can be 'flexible where space permits'. thus we cannot check for
        // the property here but must rely on the fact that the affected nodes have been
        // collected before. In fact, the edges that represent the size of the node were collected
        if !self.flexible_where_space_permits_edges.is_empty() {
            self.insert_flexible_where_space_auxiliary_edges();
            // now the nodes may resize -> alter the weights
            let edges: Vec<NEdgeKey> = self
                .flexible_where_space_permits_edges
                .iter()
                .copied()
                .collect();
            for edge in edges {
                self.n_graph.edge_mut(edge.0).weight = NODE_SIZE_WEIGHT_FLEXIBLE;
            }

            // run network simplex a second time
            NetworkSimplex::for_graph(&mut self.n_graph)
                .with_iteration_limit(iter_limit)
                .with_balancing(false)
                .execute();
        }

        // post process 'two paths' that have been identified during the previous call of
        // preferStraightEdges()
        if self.g[self.l_graph]
            .props
            .get_opt(LayeredOptions::NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES)
            .expect(
                "java.lang.NullPointerException: favorStraightEdges (GraphConfigurator sets it)",
            )
        {
            self.post_process_two_paths();
        }

        // --------------------------------
        // #3 apply positions
        // --------------------------------
        self.apply_positions();

        // cleanup(): the run's state is dropped with it.
    }

    /// The nodes of the graph, layer by layer.
    fn layered_nodes(&self) -> Vec<NodeId> {
        self.g[self.l_graph]
            .layers
            .iter()
            .flat_map(|&l| self.g[l].nodes.iter().copied())
            .collect()
    }

    // --------------------------------------------------------------------------------------------
    //                                         Preparation
    // --------------------------------------------------------------------------------------------
    fn prepare(&mut self) {
        self.n_graph = NGraph::new();

        // "integerify" port anchor and port positions
        //   note that margin.top and margin.bottom are not required to be integral
        //   since they do not influence the offset calculation for the edges
        // ... while we're at it, we assign ids to the nodes and edges
        let mut node_idx: i32 = 0;
        let mut edge_idx: i32 = 0;
        for l in self.g[self.l_graph].layers.clone() {
            for l_node in self.g[l].nodes.clone() {
                self.g[l_node].id = node_idx;
                node_idx += 1;
                for e in self.g.node_outgoing_edges(l_node) {
                    self.g[e].id = edge_idx;
                    edge_idx += 1;
                }

                // if a node is flexible, an edge attaches to the port itself within
                //  the auxiliary graph, thus the anchor must be integer
                // otherwise the port position can be altered such that it accounts for the
                // anchor's position as well
                let anchor_must_be_integer = is_flexible_node(self.g, l_node);
                for p in self.g[l_node].ports.clone() {
                    if anchor_must_be_integer {
                        // anchor
                        let y = self.g[p].anchor.y;
                        if y != y.floor() {
                            let offset = y - math::round(y) as f64;
                            self.g[p].anchor.y -= offset;
                        }
                    }

                    // port + anchor
                    let y = self.g[p].pos.y + self.g[p].anchor.y;
                    if y != y.floor() {
                        let offset = y - math::round(y) as f64;
                        self.g[p].pos.y -= offset;
                    }
                }
            }
        }

        self.node_count = node_idx as usize;
        self.edge_count = edge_idx as usize;
        self.node_reps = vec![None; node_idx as usize];
        self.edge_reps = vec![None; edge_idx as usize];
        self.flexible_where_space_permits_edges.clear();
    }

    fn node_rep(&self, node: NodeId) -> NodeRep {
        self.node_reps[self.g[node].id as usize]
            .expect("java.lang.NullPointerException: a node without its representation")
    }

    fn edge_rep(&self, edge: EdgeId) -> EdgeRep {
        self.edge_reps[self.g[edge].id as usize]
            .expect("java.lang.NullPointerException: an edge without its representation")
    }

    fn port_map_get(&self, port: PortId) -> NNodeId {
        *self
            .port_map
            .get(&self.g.port_key(port))
            .expect("java.lang.NullPointerException: a port without a network simplex node")
    }

    // --------------------------------------------------------------------------------------------
    //                                      Auxiliary Graph
    // --------------------------------------------------------------------------------------------

    /// Builds the auxiliary graph on which the network simplex algorithm is run.
    fn build_initial_auxiliary_graph(&mut self) {
        for l in self.g[self.l_graph].layers.clone() {
            self.transform_layer(l);
        }
        self.transform_edges();
    }

    /// Transforms all nodes of the passed `Layer` according to their level of `PortConstraints`
    /// into their corresponding `NodeRep`. Additionally adds separating edges to assert the node
    /// order within each layer and proper spacing.
    fn transform_layer(&mut self, layer: LayerId) {
        let mut last_rep: Option<NodeRep> = None;
        for l_node in self.g[layer].nodes.clone() {
            let node_rep = if is_flexible_node(self.g, l_node) {
                self.transform_fixed_order_node(l_node)
            } else {
                self.transform_fixed_pos_node(l_node)
            };
            let id = self.g[l_node].id as usize;
            self.node_reps[id] = Some(node_rep);

            // if there is a previous node in the layer, we have to create a separation edge
            if let Some(last_rep) = last_rep {
                let mut spacing = self.g[last_rep.origin].margin.bottom
                    + self
                        .spacings
                        .vertical_spacing(self.g, last_rep.origin, l_node)
                    + self.g[l_node].margin.top;

                if !last_rep.is_flexible {
                    // for non-flexible nodes their height must be included
                    // in the minimal length of the separation edge
                    spacing += self.g[last_rep.origin].size.y;
                }

                NEdge::of()
                    .delta(spacing.ceil() as i32)
                    .weight(0.0)
                    .source(last_rep.tail)
                    .target(node_rep.head)
                    .create(&mut self.n_graph);
            }

            // remember current elements for next iteration
            last_rep = Some(node_rep);
        }
    }

    /// A `NodeRep` that basically contains two references to the `LNode`.
    fn transform_fixed_pos_node(&mut self, l_node: NodeId) -> NodeRep {
        let single_node = NNode::of()
            .origin(Elem::Node(l_node))
            .node_type("non-flexible")
            .create(&mut self.n_graph);

        // register the ports with the node
        for p in self.g[l_node].ports.clone() {
            if matches!(self.g[p].side, PortSide::East | PortSide::West) {
                self.port_map.insert(self.g.port_key(p), single_node);
            }
        }

        NodeRep {
            origin: l_node,
            is_flexible: false,
            head: single_node,
            tail: single_node,
        }
    }

    /// The corners that were created for the `LNode`.
    fn transform_fixed_order_node(&mut self, l_node: NodeId) -> NodeRep {
        // -----------------------------------
        //          corner creation
        // -----------------------------------
        let top_left = NNode::of()
            .origin(Elem::Node(l_node))
            .node_type("flexible-head")
            .create(&mut self.n_graph);
        let bottom_left = NNode::of()
            .origin(Elem::Node(l_node))
            .node_type("flexible-tail")
            .create(&mut self.n_graph);
        let corners = NodeRep {
            origin: l_node,
            is_flexible: true,
            head: top_left,
            tail: bottom_left,
        };

        // -----------------------------------
        //       weight & minimum length
        // -----------------------------------
        // the LabelAndNodeSizeProcessor ensures that any node size constraint is satisfied,
        //  i.e. the node's size is at least the specified minimum size and, if desired,
        //  the node is resized according to owned ports and labels
        // as such we can safely use the current height as minimum height
        let min_height = self.g[l_node].size.y;

        let nf = NodeFlexibility::get_node_flexibility(self.g, l_node);
        let mut size_weight = NODE_SIZE_WEIGHT_STATIC;
        if nf.is_flexible_size() {
            // we are allowed to enlarge to node
            //  nevertheless, a little weight is good, otherwise the node can become arbitrarily
            //  tall especially since the edges that connect the node's do not carry nay weight
            size_weight = NODE_SIZE_WEIGHT_FLEXIBLE;
        }

        let node_size_edge = NEdge::of()
            .weight(size_weight)
            .delta(min_height.ceil() as i32)
            .source(top_left)
            .target(bottom_left)
            .create(&mut self.n_graph);

        if nf == NodeFlexibility::NodeSizeWhereSpacePermits {
            self.flexible_where_space_permits_edges
                .insert(NEdgeKey(node_size_edge));
        }

        // -----------------------------------
        //          port transformation
        // -----------------------------------
        // convert the ports to NNodes, note that the list of westward ports
        // must be reversed since their original order is from bottom to top
        let west = self.g.node_port_side_view(l_node, PortSide::West);
        let mut west_ports = self.g[l_node].ports[west].to_vec();
        west_ports.reverse();
        self.transform_ports(&west_ports, corners);
        let east = self.g.node_port_side_view(l_node, PortSide::East);
        let east_ports = self.g[l_node].ports[east].to_vec();
        self.transform_ports(&east_ports, corners);

        // return the corners for further processing
        corners
    }

    fn transform_ports(&mut self, ports: &[PortId], corners: NodeRep) {
        if ports.is_empty() {
            // nothing to do ...
            // the top and bottom border of the node are already safely spaced apart
            return;
        }

        let port_spacing =
            Spacings::individual_or_default(self.g, corners.origin, SpacingProperty::PortPort);
        // (never null: the graph's value or the option's default)
        let port_surrounding = individual_or_default_ports_surrounding(self.g, corners.origin);

        let mut last_n_node = corners.head;
        let mut last_port: Option<PortId> = None;
        for &port in ports {
            // spacing between the current pair of ports (or to the top border of the node)
            let spacing = match last_port {
                None => port_surrounding.top,
                Some(last_port) => {
                    let mut spacing = port_spacing;
                    spacing += self.g[last_port].size.y;
                    // TODO only if PORT_LABELS is set?
                    // + lastPort.getMargin().bottom
                    // + port.getMargin().top;
                    spacing
                }
            };

            // create NNode for the port
            let n_node = NNode::of()
                .origin(Elem::Port(port))
                .node_type("port")
                .create(&mut self.n_graph);
            self.port_map.insert(self.g.port_key(port), n_node);

            // connect with previous NNode
            NEdge::of()
                .weight(0.0)
                .delta(spacing.ceil() as i32)
                .source(last_n_node)
                .target(n_node)
                .create(&mut self.n_graph);

            last_port = Some(port);
            last_n_node = n_node;
        }

        // and connect to the bottom border
        let last_port = last_port.expect("a last port");
        NEdge::of()
            .weight(0.0)
            .delta((port_surrounding.bottom + self.g[last_port].size.y).ceil() as i32)
            .source(last_n_node)
            .target(corners.tail)
            .create(&mut self.n_graph);
    }

    fn transform_edges(&mut self) {
        for node in self.layered_nodes() {
            for e in self.g.node_outgoing_edges(node) {
                if is_handled_edge(self.g, e) {
                    self.transform_edge(e);
                }
            }
        }
    }

    fn transform_edge(&mut self, l_edge: EdgeId) {
        // a dummy node
        let dummy = NNode::of().node_type("edge").create(&mut self.n_graph);

        // calculate port offsets
        let src_port = self.g[l_edge].source.expect("an edge source");
        let tgt_port = self.g[l_edge].target.expect("an edge target");
        let src_rep = self.node_rep(self.g[src_port].owner.expect("a port's node"));
        let tgt_rep = self.node_rep(self.g[tgt_port].owner.expect("a port's node"));

        let mut src_offset = self.g[src_port].anchor.y;
        let mut tgt_offset = self.g[tgt_port].anchor.y;
        // for non-flexible nodes, ports are relative to node positions
        if !src_rep.is_flexible {
            src_offset += self.g[src_port].pos.y;
        }
        if !tgt_rep.is_flexible {
            tgt_offset += self.g[tgt_port].pos.y;
        }
        // (assert "Port positions must be integral": compiled out by GWT)

        let tgt_delta = math::max(0.0, src_offset - tgt_offset) as i32;
        let src_delta = math::max(0.0, tgt_offset - src_offset) as i32;

        let weight = self.edge_weight(l_edge);

        // an edge to the source
        let source_rep = self.port_map_get(src_port);
        let left = NEdge::of()
            .weight(weight)
            .delta(src_delta)
            .source(dummy)
            .target(source_rep)
            .create(&mut self.n_graph);

        // an edge to the target
        let target_rep = self.port_map_get(tgt_port);
        let right = NEdge::of()
            .weight(weight)
            .delta(tgt_delta)
            .source(dummy)
            .target(target_rep)
            .create(&mut self.n_graph);

        // remember
        let edge_rep = EdgeRep {
            origin: l_edge,
            left,
            right,
        };
        let id = self.g[l_edge].id as usize;
        self.edge_reps[id] = Some(edge_rep);
    }

    /// Insert `NEdge`s to keep edges connected to inverted ports short.
    fn insert_in_layer_edge_auxiliary_edges(&mut self) {
        for n in self.layered_nodes() {
            if self.g[n].node_type != NodeType::Normal {
                continue;
            }
            for in_layer_edge in self.g.node_connected_edges(n) {
                if !self.g.edge_is_in_layer_edge(in_layer_edge) {
                    continue;
                }
                let source = self.g[in_layer_edge].source.expect("an edge source");
                let target = self.g[in_layer_edge].target.expect("an edge target");
                let src_is_dummy = self.g[self.g[source].owner.expect("a port's node")].node_type
                    != NodeType::Normal;

                let the_port = if src_is_dummy { target } else { source };
                let dummy_node = self.g[self.g.edge_other_port(in_layer_edge, the_port)]
                    .owner
                    .expect("a port's node");

                let port_rep = self.port_map_get(the_port);
                // head/tail doesn't matter since it's a dummy node
                let dummy_rep = self.node_rep(dummy_node).head;

                let the_port_node = self.g[the_port].owner.expect("a port's node");
                let (src, tgt) = if self.g.node_index(the_port_node) < self.g.node_index(dummy_node)
                {
                    // port --> dummy
                    (port_rep, dummy_rep)
                } else {
                    // dummy --> port
                    (dummy_rep, port_rep)
                };

                NEdge::of()
                    .delta(0)
                    .weight(EDGE_WEIGHT_BASE)
                    .source(src)
                    .target(tgt)
                    .create(&mut self.n_graph);
            }
        }
    }

    /// Insert `NEdge`s to keep north and south port edges short.
    fn insert_north_south_auxiliary_edges(&mut self) {
        for n in self.layered_nodes() {
            let south = self.g.node_port_side_view(n, PortSide::South);
            for sp in self.g[n].ports[south].to_vec() {
                let other = self.g[sp].props.get_opt(InternalProperties::PORT_DUMMY);
                // if no edge was attached to the port, no dummy was created ...
                if let Some(other) = other {
                    let source = self.node_rep(n).tail;
                    let target = self.node_rep(other).head;
                    NEdge::of()
                        .delta(0) // doesn't matter, separation is already taken care off
                        .weight(SMALL_EDGE_WEIGHT)
                        .source(source)
                        .target(target)
                        .create(&mut self.n_graph);
                }
            }

            let north = self.g.node_port_side_view(n, PortSide::North);
            for sp in self.g[n].ports[north].to_vec() {
                let other = self.g[sp].props.get_opt(InternalProperties::PORT_DUMMY);
                // if no edge was attached to the port, no dummy was created ...
                if let Some(other) = other {
                    let source = self.node_rep(other).tail;
                    let target = self.node_rep(n).head;
                    NEdge::of()
                        .delta(0) // doesn't matter
                        .weight(SMALL_EDGE_WEIGHT)
                        .source(source)
                        .target(target)
                        .create(&mut self.n_graph);
                }
            }
        }
    }

    /// Inserts auxiliary edges for the case that `NODE_SIZE_WHERE_SPACE_PERMITS` nodes exist.
    fn insert_flexible_where_space_auxiliary_edges(&mut self) {
        let layers: Vec<i32> = self
            .n_graph
            .nodes
            .iter()
            .map(|&n| self.n_graph.node(n).layer)
            .collect();
        let min_layer = *layers.iter().min().expect("a network simplex node");
        let max_layer = *layers.iter().max().expect("a network simplex node");
        let used_layers = max_layer - min_layer;

        let global_source = NNode::of().create(&mut self.n_graph);
        let global_sink = NNode::of().create(&mut self.n_graph);

        // make sure the distance between source and sink is preserved
        NEdge::of()
            .weight(NODE_SIZE_WEIGHT_STATIC * 2.0)
            .delta(used_layers)
            .source(global_source)
            .target(global_sink)
            .create(&mut self.n_graph);

        // fix the position of most non-flexible nodes and make sure the flexible nodes
        // can only increase in size
        for nr in self.node_reps.clone() {
            let nr = nr.expect("java.lang.NullPointerException: a node without its representation");
            if self.g[nr.origin].node_type != NodeType::Normal {
                continue;
            }
            // allow leaves to move
            if self.g[nr.origin].ports.len() <= 1 {
                continue;
            }
            let tail_layer = self.n_graph.node(nr.tail).layer;
            NEdge::of()
                .weight(0.0)
                .delta(tail_layer - min_layer)
                .source(global_source)
                .target(nr.tail)
                .create(&mut self.n_graph);

            let head_layer = self.n_graph.node(nr.head).layer;
            NEdge::of()
                .weight(0.0)
                .delta(used_layers - head_layer)
                .source(nr.head)
                .target(global_sink)
                .create(&mut self.n_graph);
        }
    }

    // --------------------------------------------------------------------------------------------
    //                                       Apply Layout
    // --------------------------------------------------------------------------------------------

    fn apply_positions(&mut self) {
        for l in self.g[self.l_graph].layers.clone() {
            for l_node in self.g[l].nodes.clone() {
                // find the node's corners
                let node_rep = self.node_rep(l_node);
                let min_y = f64::from(self.n_graph.node(node_rep.head).layer);
                let max_y = f64::from(self.n_graph.node(node_rep.tail).layer);

                // set new position and size
                self.g[l_node].pos.y = min_y;

                let size_delta = (max_y - min_y) - self.g[l_node].size.y;

                let flexible_node = is_flexible_node(self.g, l_node);
                let nf = NodeFlexibility::get_node_flexibility(self.g, l_node);

                // modify the size?
                if flexible_node && nf.is_flexible_size_where_space_permits() {
                    self.g[l_node].size.y += size_delta;
                }

                // reposition ports if allowed
                if flexible_node && nf.is_flexible_ports() {
                    for p in self.g[l_node].ports.clone() {
                        if matches!(self.g[p].side, PortSide::East | PortSide::West) {
                            let n_node = self.port_map_get(p);
                            self.g[p].pos.y = f64::from(self.n_graph.node(n_node).layer) - min_y;
                        }
                    }
                    // when the node got resized, the positions of labels and south ports have to
                    // be adjusted
                    for label in self.g[l_node].labels.clone() {
                        self.adjust_label_position(l_node, label, size_delta);
                    }
                    if nf.is_flexible_size_where_space_permits() {
                        let south = self.g.node_port_side_view(l_node, PortSide::South);
                        for p in self.g[l_node].ports[south].to_vec() {
                            self.g[p].pos.y += size_delta;
                        }
                    }
                }
            }
        }
    }

    fn adjust_label_position(
        &mut self,
        node: NodeId,
        label: crate::alg::layered::graph::LabelId,
        size_delta: f64,
    ) {
        let placement = self.g[node]
            .props
            .get_mut(LayeredOptions::NODE_LABELS_PLACEMENT)
            .clone();
        if placement.contains(NodeLabelPlacement::VBottom) {
            self.g[label].pos.y += size_delta;
        } else if placement.contains(NodeLabelPlacement::VCenter) {
            self.g[label].pos.y += size_delta / 2.0;
        }
        // V_TOP placement does not require adjustment
    }

    // --------------------------------------------------------------------------------------------
    //                                        Convenience
    // --------------------------------------------------------------------------------------------

    /// `getEdgeWeight(edge)`: for the passed edge, the individual edge weight as specified by
    /// Gansner et al. The idea is to use a higher weight for long edge dummies such that long
    /// edges are drawn straight with higher priority. Additionally, we consider the
    /// `PRIORITY_STRAIGHTNESS` layout option.
    fn edge_weight(&self, edge: EdgeId) -> f64 {
        let priority = math::max_int(
            1,
            self.g[edge]
                .props
                .get(LayeredOptions::PRIORITY_STRAIGHTNESS),
        );
        let source = self.g[self.g[edge].source.expect("an edge source")]
            .owner
            .expect("a port's node");
        let target = self.g[self.g[edge].target.expect("an edge target")]
            .owner
            .expect("a port's node");
        let edge_type_weight =
            edge_weight_of_types(self.g[source].node_type, self.g[target].node_type);
        f64::from(priority) * edge_type_weight
    }

    // --------------------------------------------------------------------------------------------
    //                                      Edge Straightening
    // --------------------------------------------------------------------------------------------

    /// Potentially alters the weights of paths in a similar fashion to long edges. Also collects
    /// 'two paths' for later post processing.
    fn prefer_straight_edges(&mut self) {
        // the nodes were counted and indexed during #prepare
        self.node_state = vec![0; self.node_count];
        self.two_paths = Vec::new();

        // record node states
        for n in self.layered_nodes() {
            let id = self.g[n].id as usize;
            self.node_state[id] = node_state_of(self.g, n);
        }

        self.mark_edge_crossings();
        let identified_paths = self.identify_paths();

        // essentially 'long paths' are treated like 'long edges':
        // the weights of the connecting edges are altered to straighten the path as much as
        // possible
        for mut path in identified_paths {
            if path.len() <= 1 {
                continue;
            }

            // remember 'two paths' for processing after network simplex has been executed
            if path.len() == 2 {
                order_two_path(self.g, &mut path);
                if !is_two_path_center_node_flexible(self.g, &path) {
                    self.two_paths.push(path);
                }
                continue;
            }

            // ignore paths that contain long edge dummies, and paths that contain flexible nodes
            // that allow resizing
            if contains_long_edge_dummy(self.g, &path)
                || contains_flexible_node(self.g, &path, |nf| {
                    nf.is_flexible_size_where_space_permits()
                })
            {
                continue;
            }

            let mut last: Option<EdgeId> = None;
            for (i, &cur) in path.iter().enumerate() {
                let has_next = i + 1 < path.len();
                let cur_rep = self.edge_rep(cur);

                let mut weight = if last.is_none() || !has_next {
                    // first or last segment
                    edge_weight_of_types(NodeType::Normal, NodeType::LongEdge)
                } else {
                    edge_weight_of_types(NodeType::LongEdge, NodeType::LongEdge)
                };

                // at this point one can decide whether long edges are more important than "paths"
                weight *= LONG_EDGE_VS_PATH_FACTOR;

                let old_left_weight = self.n_graph.edge(cur_rep.left).weight;
                self.n_graph.edge_mut(cur_rep.left).weight = math::max(
                    old_left_weight,
                    old_left_weight + (weight - old_left_weight),
                );
                let old_right_weight = self.n_graph.edge(cur_rep.right).weight;
                self.n_graph.edge_mut(cur_rep.right).weight = math::max(
                    old_right_weight,
                    old_right_weight + (weight - old_right_weight),
                );

                last = Some(cur);
            }
        }
    }

    /// Iteratively post processes 'two paths' until no further bends can be removed.
    fn post_process_two_paths(&mut self) {
        let mut q: std::collections::VecDeque<Path> = std::collections::VecDeque::new();
        q.extend(self.two_paths.iter().cloned());

        let mut s: Vec<Path> = Vec::new();
        while let Some(path) = q.pop_front() {
            let try_again = self.improve_two_path(&path, true);
            if try_again {
                s.push(path);
            }
        }

        while let Some(path) = s.pop() {
            self.improve_two_path(&path, false);
        }
    }

    /// A two path `(u, center, v)` has the following form:
    ///
    /// ```text
    /// u  <--leftEdge.left-- d1 --leftEdge.right--> center <--rightEdge.left-- d2 --rightEdge.right--> v
    /// ```
    ///
    /// The path is assumed to be ordered 'left to right', i.e. the center node is the target node
    /// of the first edge (`orderTwoPath`). Additionally, the center node must not be flexible in
    /// any way.
    ///
    /// Returns `true` if nothing was changed and the path should be checked again later, `false`
    /// if no further processing is required.
    fn improve_two_path(&mut self, path: &Path, probe: bool) -> bool {
        let left_edge = self.edge_rep(path[0]);
        let right_edge = self.edge_rep(path[1]);

        // is the edge already straight?
        if left_edge.is_straight(&self.n_graph) && right_edge.is_straight(&self.n_graph) {
            return false;
        }

        // get center node
        let center_origin = self
            .n_graph
            .node(self.n_graph.edge(left_edge.right).target)
            .origin;
        let Some(Elem::Node(center_node)) = center_origin else {
            return false;
        };
        // only two paths without flexible nodes are allowed here
        // can be a node or a port
        let n_node = self.node_rep(center_node);

        // identify on which side there is more space
        let node_index = self.g.node_index(center_node);
        let center_layer = self.g[center_node].layer.expect("a node in a layer");
        let mut above_dist = f64::INFINITY;
        if node_index > 0 {
            let above = self.g[center_layer].nodes[(node_index - 1) as usize];
            let above_rep = self.node_rep(above);
            let spacing = self
                .spacings
                .vertical_spacing(self.g, above, center_node)
                .ceil();
            above_dist = (f64::from(self.n_graph.node(n_node.head).layer)
                - self.g[center_node].margin.top)
                - (f64::from(self.n_graph.node(above_rep.head).layer)
                    + self.g[above].size.y
                    + self.g[above].margin.bottom)
                - spacing;
        }
        let mut below_dist = f64::INFINITY;
        if (node_index as usize) < self.g[center_layer].nodes.len() - 1 {
            let below = self.g[center_layer].nodes[(node_index + 1) as usize];
            let below_rep = self.node_rep(below);
            let spacing = self
                .spacings
                .vertical_spacing(self.g, below, center_node)
                .ceil();
            below_dist = (f64::from(self.n_graph.node(below_rep.head).layer)
                - self.g[below].margin.top)
                - (f64::from(self.n_graph.node(n_node.head).layer)
                    + self.g[center_node].size.y
                    + self.g[center_node].margin.bottom)
                - spacing;
        }

        // same space on both sides, check again later
        if probe && math::fuzzy_equals(above_dist, below_dist, EPSILON) {
            return true;
        }

        // from the way the auxiliary graph is built, one can differentiate four cases (A-D):
        // Case A:          Case B:         Case C:         Case D:
        //          o-v        u-o
        //         /              \            u-o   o-v         o-c-o
        //      o-c                c-o            \ /           /     \
        //     /                      \            c           u       v
        //    u                        v
        // Note that case C and D only occur if node c is blocked either above or below,
        // respectively. Otherwise the edge would be straight.
        //
        // In every case there are two non-straight edges. When routing edges orthogonally later
        // on, one saves a bend point if only one of the four edges is non-straight. To straighten
        // one of the two candidate edges, node c has to be moved up or down. It depends on the
        // adjacent nodes in c's layer if this is possible.

        // the following variables represent the length of each of the four edges,
        // i.e. if possible node c has to be moved by this distance (either up or down)
        // O--a--o--b--O--c--o--d--O
        let a = length(&self.n_graph, left_edge.left);
        let b = -length(&self.n_graph, left_edge.right);
        let c = -length(&self.n_graph, right_edge.left);
        let d = length(&self.n_graph, right_edge.right);

        let case_d = left_edge.not_straight_by(&self.n_graph) > 0
            && right_edge.not_straight_by(&self.n_graph) < 0;
        let case_c = left_edge.not_straight_by(&self.n_graph) < 0
            && right_edge.not_straight_by(&self.n_graph) > 0;
        let n = &self.n_graph;
        let left_left = n.edge(left_edge.left);
        let left_right = n.edge(left_edge.right);
        let right_left = n.edge(right_edge.left);
        let right_right = n.edge(right_edge.right);
        let case_b = n.node(left_left.target).layer + left_right.delta
            < n.node(right_right.target).layer + right_left.delta;
        let case_a = n.node(left_left.target).layer + left_right.delta
            > n.node(right_right.target).layer + right_left.delta;

        let mut mv = 0;
        if !case_d && !case_c {
            if case_a {
                if above_dist + f64::from(c) > 0.0 {
                    mv = c;
                } else if below_dist - f64::from(a) > 0.0 {
                    mv = a;
                }
            } else if case_b {
                if above_dist + f64::from(b) > 0.0 {
                    mv = b;
                } else if below_dist - f64::from(d) > 0.0 {
                    mv = d;
                }
            }
        }

        // move the center node
        self.n_graph.node_mut(n_node.head).layer += mv;
        if n_node.is_flexible {
            self.n_graph.node_mut(n_node.tail).layer += mv;
        }

        false
    }

    // --------------------------------------------------------------------------------------------
    //                                      Path identification
    // --------------------------------------------------------------------------------------------

    fn identify_paths(&mut self) -> Vec<Path> {
        let mut paths: Vec<Path> = Vec::new();
        for junction in self.layered_nodes() {
            if self.node_state[self.g[junction].id as usize] != JUNCTION {
                continue;
            }
            for e in self.g.node_connected_edges(junction) {
                if !is_handled_edge(self.g, e) {
                    continue;
                }
                let path = self.follow(e, junction, Path::new());
                if path.len() > 1 {
                    paths.push(path);
                }
            }
        }
        paths
    }

    fn follow(&mut self, edge: EdgeId, current: NodeId, mut path: Path) -> Path {
        let other = self.g.edge_other_node(edge, current);
        path.push(edge);

        // stop criteria
        let other_id = self.g[other].id as usize;
        if self.node_state[other_id] == VISITED
            || self.node_state[other_id] == JUNCTION
            || self.crossing[self.g[edge].id as usize]
        {
            return path;
        }

        // recurse
        self.node_state[other_id] = VISITED;
        for incident in self.g.node_connected_edges(other) {
            if !is_handled_edge(self.g, incident) || incident == edge {
                continue;
            }
            return self.follow(incident, other, path);
        }

        path
    }

    // --------------------------------------------------------------------------------------------
    //                                      Mark Crossings
    // --------------------------------------------------------------------------------------------

    /// Mark all edges that are involved in edge crossings, which is stored in `crossing`.
    fn mark_edge_crossings(&mut self) {
        self.crossing = vec![false; self.edge_count];
        // layers.stream().reduce((left, right) -> { markCrossingEdges(left, right); return right; })
        let layers = self.g[self.l_graph].layers.clone();
        let mut iter = layers.into_iter();
        if let Some(mut left) = iter.next() {
            for right in iter {
                self.mark_crossing_edges(left, right);
                left = right;
            }
        }
    }

    /// Marks the crossings of edges between the two passed layers.
    fn mark_crossing_edges(&mut self, left: LayerId, right: LayerId) {
        let mut open_edges: Vec<EdgeId> = Vec::new();

        // add all edges in the order they occur in the left layer
        for node in self.g[left].nodes.clone() {
            let east = self.g.node_port_side_view(node, PortSide::East);
            for port in self.g[node].ports[east].to_vec() {
                for edge in self.g[port].outgoing_edges.clone() {
                    let target = self.g[edge].target.expect("an edge target");
                    let target_node = self.g[target].owner.expect("a port's node");
                    if self.g.edge_is_in_layer_edge(edge)
                        || self.g.edge_is_self_loop(edge)
                        || self.g[target_node].layer != Some(right)
                    {
                        continue;
                    }
                    open_edges.push(edge);
                }
            }
        }

        // close the edges one after another, recording edge crossings
        let mut right_nodes = self.g[right].nodes.clone();
        right_nodes.reverse();
        for node in right_nodes {
            // don't reverse, bottom up is correct
            let west = self.g.node_port_side_view(node, PortSide::West);
            for port in self.g[node].ports[west].to_vec() {
                for edge in self.g[port].incoming_edges.clone() {
                    let source = self.g[edge].source.expect("an edge source");
                    let source_node = self.g[source].owner.expect("a port's node");
                    if self.g.edge_is_in_layer_edge(edge)
                        || self.g.edge_is_self_loop(edge)
                        || self.g[source_node].layer != Some(left)
                    {
                        continue;
                    }
                    if !open_edges.is_empty() {
                        // a list iterator that starts at the end
                        let mut i = open_edges.len();
                        i -= 1;
                        let mut last = open_edges[i];
                        while last != edge && i > 0 {
                            // mark both edges as being part of an edge crossing
                            let last_id = self.g[last].id as usize;
                            let edge_id = self.g[edge].id as usize;
                            self.crossing[last_id] = true;
                            self.crossing[edge_id] = true;
                            i -= 1;
                            last = open_edges[i];
                        }
                        if i > 0 {
                            // remove(): the element previous() returned last
                            open_edges.remove(i);
                        }
                    }
                }
            }
        }
    }
}

/// `getIndividualOrDefault(node, SPACING_PORTS_SURROUNDING)` of ELK Layered's `Spacings`: the
/// node's individual value if it has one, else its graph's (`getProperty` stores the `Cloneable`
/// default on the graph).
fn individual_or_default_ports_surrounding(g: &mut LGraphArena, node: NodeId) -> Spacing {
    let mut result = None;
    // check for individual value
    if let Some(individual_spacings) = g[node].props.get_opt(LayeredOptions::SPACING_INDIVIDUAL) {
        if individual_spacings.has(CoreOptions::SPACING_PORTS_SURROUNDING) {
            result = Some(individual_spacings.get(CoreOptions::SPACING_PORTS_SURROUNDING));
        }
    }
    // use the common value
    match result {
        Some(r) => r,
        None => {
            let graph = g.node_graph(node).expect("a node of a graph");
            *g[graph]
                .props
                .get_mut(CoreOptions::SPACING_PORTS_SURROUNDING)
        }
    }
}

/// `getEdgeWeight(nodeType1, nodeType2)`.
fn edge_weight_of_types(node_type1: NodeType, node_type2: NodeType) -> f64 {
    if node_type1 == NodeType::Normal && node_type2 == NodeType::Normal {
        1.0 * EDGE_WEIGHT_BASE
    } else if node_type1 == NodeType::Normal || node_type2 == NodeType::Normal {
        2.0 * EDGE_WEIGHT_BASE
    } else {
        8.0 * EDGE_WEIGHT_BASE
    }
}

/// `isHandledEdge(edge)`: true if the edge is neither a self loop, nor an in-layer edge.
fn is_handled_edge(g: &LGraphArena, edge: EdgeId) -> bool {
    !g.edge_is_self_loop(edge) && !g.edge_is_in_layer_edge(edge)
}

/// `length(edge)`: the length of the passed edge.
fn length(n: &NGraph<Elem>, edge: NEdgeId) -> i32 {
    let e = n.edge(edge);
    (n.node(e.source).layer - n.node(e.target).layer).abs() - e.delta
}

/// `getNodeState(node)`.
fn node_state_of(g: &LGraphArena, node: NodeId) -> i32 {
    let mut inco: i64 = 0;
    let mut ouco: i64 = 0;
    for &p in &g[node].ports {
        inco += g[p]
            .incoming_edges
            .iter()
            .filter(|&&e| !g.edge_is_self_loop(e))
            .count() as i64;
        ouco += g[p]
            .outgoing_edges
            .iter()
            .filter(|&&e| !g.edge_is_self_loop(e))
            .count() as i64;
        if inco > 1 || ouco > 1 {
            return JUNCTION;
        }
    }
    if inco + ouco == 1 {
        return JUNCTION;
    }
    OTHER
}

/// `isFlexibleNode(lNode)`. A node is *flexible* if its port constraints are **not**
/// `FIXED_POS`, and the node's height is large enough to give the ports on both sides (WEST and
/// EAST) enough room to potentially alter their position.
///
/// The rationale for the latter case is the following: if the height of a node is not enough to
/// accommodate all ports and we are not allowed to change the node's size, we simply use the port
/// positions that have been computed by the `LabelAndNodeSizeProcessor`. The processor is able to
/// handle this situation properly.
pub fn is_flexible_node(g: &mut LGraphArena, l_node: NodeId) -> bool {
    // dummies are not flexible!
    if g[l_node].node_type != NodeType::Normal {
        return false;
    }

    // at least two ports are required ...
    if g[l_node].ports.len() <= 1 {
        return false;
    }

    // if ports may not be moved there's no use in enlarging the node
    let pc = g[l_node].props.get(LayeredOptions::PORT_CONSTRAINTS);
    if pc == PortConstraints::FixedPos {
        return false;
    }

    let nf = NodeFlexibility::get_node_flexibility(g, l_node);
    if nf == NodeFlexibility::None {
        return false;
    }

    // if we cannot resize the node, and the given height is not enough to properly accommodate
    // all ports, reuse the existing port positions
    if !nf.is_flexible_size_where_space_permits() {
        // we are not allowed to increase the node's size
        let port_spacing = Spacings::individual_or_default(g, l_node, SpacingProperty::PortPort);
        // (never null: the node's value or the option's default, stored on the node)
        let additional_port_spacing = *g[l_node]
            .props
            .get_mut(CoreOptions::SPACING_PORTS_SURROUNDING);

        // check west side
        let west_ports = g.node_port_side_view(l_node, PortSide::West).len();
        let required_west_height = additional_port_spacing.top
            + additional_port_spacing.bottom
            + (west_ports as i32 - 1) as f64 * port_spacing;
        if required_west_height > g[l_node].size.y {
            return false;
        }

        // check east side
        let east_ports = g.node_port_side_view(l_node, PortSide::East).len();
        let required_east_height = additional_port_spacing.top
            + additional_port_spacing.bottom
            + (east_ports as i32 - 1) as f64 * port_spacing;
        if required_east_height > g[l_node].size.y {
            return false;
        }
    }
    true
}

// --------------------------------------------------------------------------------------------
//                                       Path's methods
// --------------------------------------------------------------------------------------------

fn edge_source_node(g: &LGraphArena, edge: EdgeId) -> NodeId {
    g[g[edge].source.expect("an edge source")]
        .owner
        .expect("a port's node")
}

fn edge_target_node(g: &LGraphArena, edge: EdgeId) -> NodeId {
    g[g[edge].target.expect("an edge target")]
        .owner
        .expect("a port's node")
}

/// `Path.containsLongEdgeDummy()`: true if any node in this path is of type `LONG_EDGE`.
fn contains_long_edge_dummy(g: &LGraphArena, path: &Path) -> bool {
    if path.is_empty() {
        return false;
    }
    if g[edge_source_node(g, path[0])].node_type == NodeType::LongEdge {
        return true;
    }
    path.iter()
        .map(|&e| g[edge_target_node(g, e)].node_type)
        .any(|t| t == NodeType::LongEdge)
}

/// `Path.containsFlexibleNode(p)`: true if any node of this path fulfills the passed predicate.
fn contains_flexible_node(
    g: &LGraphArena,
    path: &Path,
    p: impl Fn(NodeFlexibility) -> bool,
) -> bool {
    if path.is_empty() {
        return false;
    }
    let nf = NodeFlexibility::get_node_flexibility(g, edge_source_node(g, path[0]));
    if p(nf) {
        return true;
    }
    path.iter()
        .map(|&e| edge_target_node(g, e))
        .any(|n| p(NodeFlexibility::get_node_flexibility(g, n)))
}

/// `Path.orderTwoPath()`: orders the two edges of this path such that the shared node is the
/// target of the first edge and the source of the second edge.
fn order_two_path(g: &LGraphArena, path: &mut Path) {
    if path.len() != 2 {
        panic!("java.lang.IllegalStateException: Order only allowed for two paths.");
    }
    let first = path[0];
    let second = path[1];
    if edge_target_node(g, first) != edge_source_node(g, second) {
        path.clear();
        path.push(second);
        path.push(first);
    }
}

/// `Path.isTwoPathCenterNodeFlexible()`: true if the target node of the first edge
/// `isFlexibleNode`. Call this method only if the path is ordered (`orderTwoPath`).
fn is_two_path_center_node_flexible(g: &mut LGraphArena, path: &Path) -> bool {
    let center = edge_target_node(g, path[0]);
    is_flexible_node(g, center)
}
