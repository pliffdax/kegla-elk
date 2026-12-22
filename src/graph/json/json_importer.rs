// Copyright (c) 2017, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.graph.json/src/org/eclipse/elk/graph/json/JsonImporter.xtend,
// as elkjs 0.11.1 compiles it together with its own JsonAdapter (elk-worker.js:
// $transformNode_0, $optDouble, $stringVal, ...). Changes: the maps from elements to JSON
// objects are paths stored in the elements; the maps from elements to ids and coordinates are
// vectors indexed by element; ports, edge sections, hierarchy (nodes inside a child) and edge
// layout keys in the input are rejected as unsupported (FlowCraft's input has none); Object
// identity hashes are drawn where the Java maps hash an element or a JSON object.

use crate::core::data::layout_meta_data_service;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::edge_coords::EdgeCoords;
use crate::core::options::shape_coords::ShapeCoords;
use crate::error::ElkError;
use crate::graph::elk_graph::{
    ElkEdgeId, ElkElement, ElkGraph, ElkLabelParent, ElkNodeId, ElkPortId, ElkShape,
};
use crate::graph::properties::Properties;
use crate::java::util::{HashKey, HashMap, JavaHash};
use crate::trace::{js_number_to_string, Json, JsonPath, JsonStep};

/// An element id as the importer keeps it: a string, or an integer (`asId`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonId {
    Str(String),
    Int(i32),
}

impl JavaHash for JsonId {
    fn hash_key(&self) -> HashKey<'_> {
        match self {
            JsonId::Str(s) => HashKey::Str(s),
            JsonId::Int(i) => HashKey::Code(*i),
        }
    }
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

impl JsonId {
    /// The id as `addJsonObj` writes it back: a JSON string or number.
    pub fn to_json(&self) -> Json {
        match self {
            JsonId::Str(s) => Json::Str(s.clone()),
            JsonId::Int(i) => Json::Num(f64::from(*i)),
        }
    }

    /// `'' + id`, as string concatenation prints it.
    pub fn to_js_string(&self) -> String {
        match self {
            JsonId::Str(s) => s.clone(),
            JsonId::Int(i) => i.to_string(),
        }
    }
}

/// JSON to ELK graph, and the layout back into the JSON (`JsonImporter`).
#[derive(Default)]
pub struct JsonImporter {
    node_id_map: HashMap<JsonId, ElkNodeId>,
    port_id_map: HashMap<JsonId, ElkPortId>,
    edge_id_map: HashMap<JsonId, ElkEdgeId>,
    /// `nodeIdMap.inverse()`, by node index.
    node_ids: Vec<Option<JsonId>>,
    /// `edgeOriginalParentMap`, by edge index.
    edge_original_parent: Vec<Option<ElkNodeId>>,
    /// `globalXMap`, `globalYMap`, by shape.
    global_node: Vec<Option<(f64, f64)>>,
    global_port: Vec<Option<(f64, f64)>>,
    global_label: Vec<Option<(f64, f64)>>,
    /// `shapeCoordsMap`, `edgeCoordsMap`, by element.
    coords_node: Vec<Option<(ShapeCoords, EdgeCoords)>>,
    coords_port: Vec<Option<(ShapeCoords, EdgeCoords)>>,
    coords_edge: Vec<Option<(ShapeCoords, EdgeCoords)>>,
    coords_label: Vec<Option<(ShapeCoords, EdgeCoords)>>,
}

fn path_with(path: &[JsonStep], step: JsonStep) -> JsonPath {
    let mut p = path.to_vec();
    p.push(step);
    p
}

/// `'' + value` for a JSON value in a message (JSONValue.toString()).
fn json_text(v: &Json) -> String {
    match v {
        Json::Num(n) => js_number_to_string(*n),
        other => other.to_js_string(),
    }
}

/// `asId(value)`: a string, or a number that is an integer.
fn as_id(v: &Json) -> Result<JsonId, ElkError> {
    match v {
        Json::Str(s) => Ok(JsonId::Str(s.clone())),
        Json::Num(n) if n % 1.0 == 0.0 => Ok(JsonId::Int(*n as i32)),
        other => Err(ElkError::json_import(format!(
            "Id must be a string or an integer: '{}'.",
            json_text(other)
        ))),
    }
}

/// `getId(obj)`.
fn get_id(obj: &Json) -> Result<JsonId, ElkError> {
    match obj.get("id") {
        None => Err(ElkError::json_import("Every element must have an id.")),
        Some(v) => as_id(v),
    }
}

/// `stringVal(value)`.
fn string_val(v: &Json) -> Result<String, ElkError> {
    match v {
        Json::Str(s) => Ok(s.clone()),
        Json::Num(n) => Ok(js_number_to_string(*n)),
        Json::Bool(b) => Ok(b.to_string()),
        _ => Err(ElkError::java(
            "java.lang.Error",
            "Severe implementation error in the Json to ElkGraph importer.",
        )),
    }
}

/// `optString(obj, key)`.
fn opt_string(obj: &Json, key: &str) -> Result<Option<String>, ElkError> {
    match obj.get(key) {
        None => Ok(None),
        Some(v) => string_val(v).map(Some),
    }
}

/// `optDouble(obj, key)`: the number, if the key holds one.
fn opt_double(obj: &Json, key: &str) -> Option<f64> {
    obj.get(key).and_then(Json::as_f64)
}

/// `optJSONArray(obj, key)`.
fn opt_array<'a>(obj: &'a Json, key: &str) -> Option<&'a [Json]> {
    obj.get(key).and_then(Json::as_array)
}

/// `optJSONObject(obj, key)`.
fn opt_object<'a>(obj: &'a Json, key: &str) -> Option<&'a Json> {
    obj.get(key).filter(|v| matches!(v, Json::Obj(_)))
}

/// `doubleValueValid(d)`: 0 for a missing, infinite or NaN value.
fn double_value_valid(d: Option<f64>) -> f64 {
    match d {
        Some(v) if v.is_finite() => v,
        _ => 0.0,
    }
}

impl JsonImporter {
    pub fn new() -> Self {
        Self::default()
    }

    /// `transform(graph)`: the ELK graph of a JSON graph; the root is node 0.
    pub fn transform(&mut self, elk: &mut ElkGraph, graph: &Json) -> Result<ElkNodeId, ElkError> {
        let root = self.transform_node(elk, graph, &[], None)?;
        self.transform_edges(elk, graph, &[])?;
        Ok(root)
    }

    fn register_node(
        &mut self,
        elk: &mut ElkGraph,
        node: ElkNodeId,
        obj: &Json,
        path: &[JsonStep],
    ) -> Result<(), ElkError> {
        let id = get_id(obj)?;
        // nodeIdMap.put(id, node) hashes the node (HashBiMap keeps the inverse);
        // nodeJsonMap.put(node, obj) hashes the JSON object.
        elk[node].hash.get(&elk.hashes);
        if let Some(old) = self.node_id_map.insert(id.clone(), node) {
            if old != node {
                self.node_ids[old.index()] = None;
            }
        }
        if self.node_ids.len() <= node.index() {
            self.node_ids.resize(node.index() + 1, None);
        }
        self.node_ids[node.index()] = Some(id);
        elk[node].json_hash.get(&elk.hashes);
        elk[node].json = Some(path.to_vec());
        Ok(())
    }

    fn transform_node(
        &mut self,
        elk: &mut ElkGraph,
        json: &Json,
        path: &[JsonStep],
        parent: Option<ElkNodeId>,
    ) -> Result<ElkNodeId, ElkError> {
        let node = elk.create_node(parent);
        self.register_node(elk, node, json, path)?;
        elk[node].identifier = opt_string(json, "id")?;

        transform_properties(json, &mut elk[node].props)?;
        transform_individual_spacings(json)?;
        transform_shape_layout(json, &mut elk[node].shape);
        if opt_array(json, "ports")
            .is_some_and(|ports| ports.iter().any(|p| matches!(p, Json::Obj(_))))
        {
            return Err(ElkError::unsupported("ports in the input graph"));
        }
        self.transform_labels(elk, json, path, ElkLabelParent::Node(node))?;
        if let Some(children) = opt_array(json, "children") {
            for (i, child) in children.iter().enumerate() {
                if matches!(child, Json::Obj(_)) {
                    if parent.is_some() {
                        return Err(ElkError::unsupported(
                            "nodes inside a child node (hierarchy)",
                        ));
                    }
                    let child_path = path_with(
                        &path_with(path, JsonStep::Key("children".into())),
                        JsonStep::Index(i),
                    );
                    self.transform_node(elk, child, &child_path, Some(node))?;
                }
            }
        }
        Ok(node)
    }

    fn transform_edges(
        &mut self,
        elk: &mut ElkGraph,
        json: &Json,
        path: &[JsonStep],
    ) -> Result<(), ElkError> {
        // nodeJsonMap.inverse().get(jsonObj)
        let node = (0..elk.nodes.len())
            .map(|i| ElkNodeId(i as u32))
            .find(|&n| elk[n].json.as_deref() == Some(path));
        let Some(node) = node else {
            let id = opt_string(json, "id")?.unwrap_or_else(|| "null".into());
            return Err(ElkError::json_import(format!(
                "Unable to find elk node for json object '{id}' Panic!"
            )));
        };

        if let Some(edges) = opt_array(json, "edges") {
            if node != ElkNodeId(0) && !edges.is_empty() {
                return Err(ElkError::unsupported(
                    "edges inside a child node (hierarchy)",
                ));
            }
            for (i, edge) in edges.iter().enumerate() {
                let edge_path = path_with(
                    &path_with(path, JsonStep::Key("edges".into())),
                    JsonStep::Index(i),
                );
                if edge.has_key("sources") || edge.has_key("targets") {
                    self.transform_edge(elk, edge, &edge_path, node)?;
                } else {
                    self.transform_primitive_edge(elk, edge, &edge_path, node)?;
                }
                let id = get_id(edge)?;
                if let Some(&e) = self.edge_id_map.get(&id) {
                    elk.update_containment(e)
                        .map_err(ElkError::illegal_argument)?;
                }
            }
        }

        if let Some(children) = opt_array(json, "children") {
            for (i, child) in children.iter().enumerate() {
                if matches!(child, Json::Obj(_)) {
                    let child_path = path_with(
                        &path_with(path, JsonStep::Key("children".into())),
                        JsonStep::Index(i),
                    );
                    self.transform_edges(elk, child, &child_path)?;
                }
            }
        }
        Ok(())
    }

    fn register_edge(
        &mut self,
        elk: &mut ElkGraph,
        edge: ElkEdgeId,
        obj: &Json,
        path: &[JsonStep],
    ) -> Result<(), ElkError> {
        let id = get_id(obj)?;
        self.edge_id_map.insert(id, edge);
        // edgeJsonMap.put(edge, obj) and edgeOriginalParentMap.put(edge, ...) hash the edge.
        elk[edge].hash.get(&elk.hashes);
        elk[edge].json = Some(path.to_vec());
        if self.edge_original_parent.len() <= edge.index() {
            self.edge_original_parent.resize(edge.index() + 1, None);
        }
        self.edge_original_parent[edge.index()] = elk[edge].containing_node;
        Ok(())
    }

    fn shape_by_id(&self, id: &JsonId) -> Result<ElkShape, ElkError> {
        if let Some(&n) = self.node_id_map.get(id) {
            return Ok(ElkShape::Node(n));
        }
        if let Some(&p) = self.port_id_map.get(id) {
            return Ok(ElkShape::Port(p));
        }
        Err(ElkError::json_import(format!(
            "Referenced shape does not exist: {}",
            id.to_js_string()
        )))
    }

    fn transform_edge(
        &mut self,
        elk: &mut ElkGraph,
        json: &Json,
        path: &[JsonStep],
        parent: ElkNodeId,
    ) -> Result<(), ElkError> {
        let edge = elk.create_edge(Some(parent));
        self.register_edge(elk, edge, json, path)?;
        elk[edge].identifier = opt_string(json, "id")?;

        if let Some(sources) = opt_array(json, "sources") {
            for s in sources {
                let shape = self.shape_by_id(&as_id(s)?)?;
                elk.add_source(edge, shape);
            }
        }
        if let Some(targets) = opt_array(json, "targets") {
            for t in targets {
                let shape = self.shape_by_id(&as_id(t)?)?;
                elk.add_target(edge, shape);
            }
        }
        if elk[edge].sources.is_empty() || elk[edge].targets.is_empty() {
            let id = opt_string(json, "id")?.unwrap_or_else(|| "null".into());
            return Err(ElkError::json_import(format!(
                "An edge must have at least one source and one target (edge id: '{id}')."
            )));
        }

        transform_properties(json, &mut elk[edge].props)?;
        if opt_array(json, "sections").is_some() {
            return Err(ElkError::unsupported("edge sections in the input graph"));
        }
        self.transform_labels(elk, json, path, ElkLabelParent::Edge(edge))
    }

    fn transform_primitive_edge(
        &mut self,
        elk: &mut ElkGraph,
        json: &Json,
        path: &[JsonStep],
        parent: ElkNodeId,
    ) -> Result<(), ElkError> {
        let edge = elk.create_edge(Some(parent));
        self.register_edge(elk, edge, json, path)?;
        elk[edge].identifier = opt_string(json, "id")?;

        let source = json.get("source").map(as_id).transpose()?;
        let src_node = source.and_then(|id| self.node_id_map.get(&id).copied());
        if json.get("sourcePort").is_some() {
            return Err(ElkError::unsupported("ports in the input graph"));
        }
        let Some(src_node) = src_node else {
            return Err(ElkError::json_import(format!(
                "An edge must have a source node (edge id: '{}').",
                get_id(json)?.to_js_string()
            )));
        };
        elk.add_source(edge, ElkShape::Node(src_node));

        let target = json.get("target").map(as_id).transpose()?;
        let tgt_node = target.and_then(|id| self.node_id_map.get(&id).copied());
        if json.get("targetPort").is_some() {
            return Err(ElkError::unsupported("ports in the input graph"));
        }
        let Some(tgt_node) = tgt_node else {
            return Err(ElkError::json_import(format!(
                "An edge must have a target node (edge id: '{}').",
                get_id(json)?.to_js_string()
            )));
        };
        elk.add_target(edge, ElkShape::Node(tgt_node));

        transform_properties(json, &mut elk[edge].props)?;
        if json.has_key("sourcePoint") || json.has_key("targetPoint") || json.has_key("bendPoints")
        {
            return Err(ElkError::unsupported("edge layout in the input graph"));
        }
        self.transform_labels(elk, json, path, ElkLabelParent::Edge(edge))
    }

    fn transform_labels(
        &mut self,
        elk: &mut ElkGraph,
        json: &Json,
        path: &[JsonStep],
        parent: ElkLabelParent,
    ) -> Result<(), ElkError> {
        let Some(labels) = opt_array(json, "labels") else {
            return Ok(());
        };
        for (i, json_label) in labels.iter().enumerate() {
            if !matches!(json_label, Json::Obj(_)) {
                continue;
            }
            let text = opt_string(json_label, "text")?;
            let label = elk.create_label(text, parent);
            // labelJsonMap.put(label, jsonLabel) hashes the label.
            elk[label].hash.get(&elk.hashes);
            elk[label].json = Some(path_with(
                &path_with(path, JsonStep::Key("labels".into())),
                JsonStep::Index(i),
            ));
            if json_label.has_key("id") {
                elk[label].identifier = opt_string(json_label, "id")?;
            }
            transform_properties(json_label, &mut elk[label].props)?;
            transform_shape_layout(json_label, &mut elk[label].shape);
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------------
    // ElkGraph positions -> JSON

    /// `transferLayout(graph)`: writes positions, sizes and edge sections into `json`, the object
    /// the graph was imported from.
    pub fn transfer_layout(
        &mut self,
        elk: &ElkGraph,
        root: ElkNodeId,
        json: &mut Json,
    ) -> Result<(), ElkError> {
        let tree = elk.tree(root);
        // First pass: nodes and ports.
        for &element in &tree {
            match element {
                ElkElement::Node(n) => {
                    let path = elk[n]
                        .json
                        .clone()
                        .ok_or_else(|| ElkError::json_import("Node did not exist in input."))?;
                    self.record_global_coords(elk, element);
                    self.record_coordinate_modes(elk, element);
                    self.transfer_shape_layout(elk, element, json, &path);
                }
                ElkElement::Port(p) => {
                    let path = elk[p]
                        .json
                        .clone()
                        .ok_or_else(|| ElkError::json_import("Port did not exist in input."))?;
                    self.record_global_coords(elk, element);
                    self.record_coordinate_modes(elk, element);
                    self.transfer_shape_layout(elk, element, json, &path);
                }
                _ => {}
            }
        }
        // Second pass: edges and labels.
        for &element in &tree {
            match element {
                ElkElement::Edge(e) => self.transfer_edge_layout(elk, e, json)?,
                ElkElement::Label(l) => {
                    self.record_global_coords(elk, element);
                    self.record_coordinate_modes(elk, element);
                    if let Some(path) = elk[l].json.clone() {
                        self.transfer_shape_layout(elk, element, json, &path);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn transfer_edge_layout(
        &mut self,
        elk: &ElkGraph,
        edge: ElkEdgeId,
        json: &mut Json,
    ) -> Result<(), ElkError> {
        let path = elk[edge]
            .json
            .clone()
            .ok_or_else(|| ElkError::json_import("Edge did not exist in input."))?;
        self.record_coordinate_modes(elk, ElkElement::Edge(edge));
        let edge_id = {
            let obj = json.at(&path).expect("the edge's JSON object");
            get_id(obj)?
        };

        let mut sections = Vec::new();
        for (i, &section) in elk[edge].sections.iter().enumerate() {
            let s = &elk[section];
            // No section came from the input (they are rejected), so each is a new object.
            let mut json_section = Json::Obj(Vec::new());
            json_section.put("id", Json::Str(format!("{}_s{i}", edge_id.to_js_string())));
            let mut start = Json::Obj(Vec::new());
            start.put(
                "x",
                Json::from_js_number(self.adjust_edge_x(elk, edge, s.start_x)),
            );
            start.put(
                "y",
                Json::from_js_number(self.adjust_edge_y(elk, edge, s.start_y)),
            );
            json_section.put("startPoint", start);
            let mut end = Json::Obj(Vec::new());
            end.put(
                "x",
                Json::from_js_number(self.adjust_edge_x(elk, edge, s.end_x)),
            );
            end.put(
                "y",
                Json::from_js_number(self.adjust_edge_y(elk, edge, s.end_y)),
            );
            json_section.put("endPoint", end);
            if !s.bend_points.is_empty() {
                let points = s
                    .bend_points
                    .iter()
                    .map(|&(x, y)| {
                        let mut p = Json::Obj(Vec::new());
                        p.put("x", Json::from_js_number(self.adjust_edge_x(elk, edge, x)));
                        p.put("y", Json::from_js_number(self.adjust_edge_y(elk, edge, y)));
                        p
                    })
                    .collect();
                json_section.put("bendPoints", Json::Arr(points));
            }
            if let Some(shape) = s.incoming_shape {
                json_section.put("incomingShape", self.id_by_shape(shape));
            }
            if let Some(shape) = s.outgoing_shape {
                json_section.put("outgoingShape", self.id_by_shape(shape));
            }
            if !s.incoming_sections.is_empty() || !s.outgoing_sections.is_empty() {
                return Err(ElkError::unsupported(
                    "edge sections connected to other sections",
                ));
            }
            sections.push(json_section);
        }
        let has_sections = !elk[edge].sections.is_empty();
        let obj = json.at_mut(&path).expect("the edge's JSON object");
        if has_sections {
            obj.remove_key("sections");
            obj.put("sections", Json::Arr(sections));
        }

        if let Some(jps) = elk[edge].props.get_opt(CoreOptions::JUNCTION_POINTS) {
            if !jps.is_empty() {
                let points = jps
                    .iter()
                    .map(|jp| {
                        let mut p = Json::Obj(Vec::new());
                        p.put(
                            "x",
                            Json::from_js_number(self.adjust_edge_x(elk, edge, jp.x)),
                        );
                        p.put(
                            "y",
                            Json::from_js_number(self.adjust_edge_y(elk, edge, jp.y)),
                        );
                        p
                    })
                    .collect();
                let obj = json.at_mut(&path).expect("the edge's JSON object");
                obj.put("junctionPoints", Json::Arr(points));
            }
        }

        let original_parent = self.edge_original_parent[edge.index()];
        if original_parent.and_then(|p| self.edge_coords_mode(ElkElement::Node(p)))
            == Some(EdgeCoords::Container)
        {
            let container = elk[edge]
                .containing_node
                .and_then(|c| elk[c].identifier.clone());
            let obj = json.at_mut(&path).expect("the edge's JSON object");
            obj.put("container", container.map_or(Json::Null, Json::Str));
        }
        Ok(())
    }

    fn id_by_shape(&self, shape: ElkShape) -> Json {
        match shape {
            ElkShape::Node(n) => self
                .node_ids
                .get(n.index())
                .cloned()
                .flatten()
                .map_or(Json::Null, |id| id.to_json()),
            ElkShape::Port(_) => Json::Null,
        }
    }

    /// `jsonParent(element)`.
    fn json_parent(&self, elk: &ElkGraph, element: ElkElement) -> Option<ElkElement> {
        match element {
            ElkElement::Node(n) => elk[n].parent.map(ElkElement::Node),
            ElkElement::Port(p) => elk[p].parent.map(ElkElement::Node),
            ElkElement::Edge(e) => self.edge_original_parent[e.index()].map(ElkElement::Node),
            ElkElement::Label(l) => Some(match elk[l].parent {
                ElkLabelParent::Node(n) => ElkElement::Node(n),
                ElkLabelParent::Port(p) => ElkElement::Port(p),
                ElkLabelParent::Edge(e) => ElkElement::Edge(e),
            }),
            ElkElement::Section(_) => None,
        }
    }

    fn global(&self, element: ElkElement) -> Option<(f64, f64)> {
        let get = |v: &Vec<Option<(f64, f64)>>, i: usize| v.get(i).copied().flatten();
        match element {
            ElkElement::Node(n) => get(&self.global_node, n.index()),
            ElkElement::Port(p) => get(&self.global_port, p.index()),
            ElkElement::Label(l) => get(&self.global_label, l.index()),
            _ => None,
        }
    }

    /// `recordGlobalCoords(shape)`.
    fn record_global_coords(&mut self, elk: &ElkGraph, shape: ElkElement) {
        let parent = self.json_parent(elk, shape);
        // shapeAncestor: an edge's original parent, or the shape itself.
        let ancestor = parent.and_then(|p| match p {
            ElkElement::Edge(e) => self.edge_original_parent[e.index()].map(ElkElement::Node),
            other => Some(other),
        });
        let (dx, dy) = ancestor.and_then(|a| self.global(a)).unwrap_or((0.0, 0.0));
        let layout = match shape {
            ElkElement::Node(n) => elk[n].shape,
            ElkElement::Port(p) => elk[p].shape,
            ElkElement::Label(l) => elk[l].shape,
            _ => return,
        };
        let value = Some((layout.x + dx, layout.y + dy));
        let slot = |v: &mut Vec<Option<(f64, f64)>>, i: usize| {
            if v.len() <= i {
                v.resize(i + 1, None);
            }
            v[i] = value;
        };
        match shape {
            ElkElement::Node(n) => slot(&mut self.global_node, n.index()),
            ElkElement::Port(p) => slot(&mut self.global_port, p.index()),
            ElkElement::Label(l) => slot(&mut self.global_label, l.index()),
            _ => {}
        }
    }

    fn coords(&self, element: ElkElement) -> Option<(ShapeCoords, EdgeCoords)> {
        let get =
            |v: &Vec<Option<(ShapeCoords, EdgeCoords)>>, i: usize| v.get(i).copied().flatten();
        match element {
            ElkElement::Node(n) => get(&self.coords_node, n.index()),
            ElkElement::Port(p) => get(&self.coords_port, p.index()),
            ElkElement::Edge(e) => get(&self.coords_edge, e.index()),
            ElkElement::Label(l) => get(&self.coords_label, l.index()),
            ElkElement::Section(_) => None,
        }
    }

    fn shape_coords_mode(&self, element: ElkElement) -> Option<ShapeCoords> {
        self.coords(element).map(|c| c.0)
    }

    fn edge_coords_mode(&self, element: ElkElement) -> Option<EdgeCoords> {
        self.coords(element).map(|c| c.1)
    }

    /// `recordCoordinateModes(element)`.
    fn record_coordinate_modes(&mut self, elk: &ElkGraph, element: ElkElement) {
        let parent = self.json_parent(elk, element);
        let props = match element {
            ElkElement::Node(n) => &elk[n].props,
            ElkElement::Port(p) => &elk[p].props,
            ElkElement::Edge(e) => &elk[e].props,
            ElkElement::Label(l) => &elk[l].props,
            ElkElement::Section(_) => return,
        };
        let mut scm = props.get(CoreOptions::JSON_SHAPE_COORDS);
        if scm == ShapeCoords::Inherit {
            scm = parent
                .and_then(|p| self.shape_coords_mode(p))
                .unwrap_or(ShapeCoords::Parent);
        }
        let mut ecm = props.get(CoreOptions::JSON_EDGE_COORDS);
        if ecm == EdgeCoords::Inherit {
            ecm = parent
                .and_then(|p| self.edge_coords_mode(p))
                .unwrap_or(EdgeCoords::Container);
        }
        let value = Some((scm, ecm));
        let slot = |v: &mut Vec<Option<(ShapeCoords, EdgeCoords)>>, i: usize| {
            if v.len() <= i {
                v.resize(i + 1, None);
            }
            v[i] = value;
        };
        match element {
            ElkElement::Node(n) => slot(&mut self.coords_node, n.index()),
            ElkElement::Port(p) => slot(&mut self.coords_port, p.index()),
            ElkElement::Edge(e) => slot(&mut self.coords_edge, e.index()),
            ElkElement::Label(l) => slot(&mut self.coords_label, l.index()),
            ElkElement::Section(_) => {}
        }
    }

    /// `transferShapeLayout(shape, jsonObj)`.
    fn transfer_shape_layout(
        &self,
        elk: &ElkGraph,
        shape: ElkElement,
        json: &mut Json,
        path: &[JsonStep],
    ) {
        let layout = match shape {
            ElkElement::Node(n) => elk[n].shape,
            ElkElement::Port(p) => elk[p].shape,
            ElkElement::Label(l) => elk[l].shape,
            _ => return,
        };
        let parent = self.json_parent(elk, shape);
        let x = match parent {
            Some(p) => self.adjust_x(elk, p, layout.x),
            None => layout.x,
        };
        let y = match parent {
            Some(p) => self.adjust_y(elk, p, layout.y),
            None => layout.y,
        };
        let obj = json.at_mut(path).expect("the shape's JSON object");
        obj.put("x", Json::from_js_number(x));
        obj.put("y", Json::from_js_number(y));
        obj.put("width", Json::from_js_number(layout.width));
        obj.put("height", Json::from_js_number(layout.height));
    }

    /// `adjustX(element, x)`: an edge parent uses the edge coordinate mode, a shape parent the
    /// shape mode.
    fn adjust_x(&self, elk: &ElkGraph, parent: ElkElement, x: f64) -> f64 {
        match parent {
            ElkElement::Edge(e) => self.adjust_edge_x(elk, e, x),
            shape => match self.shape_coords_mode(shape) {
                Some(ShapeCoords::Root) => x + self.global(shape).map_or(0.0, |g| g.0),
                _ => x,
            },
        }
    }

    fn adjust_y(&self, elk: &ElkGraph, parent: ElkElement, y: f64) -> f64 {
        match parent {
            ElkElement::Edge(e) => self.adjust_edge_y(elk, e, y),
            shape => match self.shape_coords_mode(shape) {
                Some(ShapeCoords::Root) => y + self.global(shape).map_or(0.0, |g| g.1),
                _ => y,
            },
        }
    }

    fn adjust_edge_x(&self, elk: &ElkGraph, edge: ElkEdgeId, x: f64) -> f64 {
        let original = self.edge_original_parent[edge.index()].map(ElkElement::Node);
        let containing = elk[edge].containing_node.map(ElkElement::Node);
        let gx = |e: Option<ElkElement>| e.and_then(|e| self.global(e)).map_or(0.0, |g| g.0);
        match original.and_then(|o| self.edge_coords_mode(o)) {
            Some(EdgeCoords::Root) => x + gx(containing),
            Some(EdgeCoords::Parent) => x + gx(containing) - gx(original),
            _ => x,
        }
    }

    fn adjust_edge_y(&self, elk: &ElkGraph, edge: ElkEdgeId, y: f64) -> f64 {
        let original = self.edge_original_parent[edge.index()].map(ElkElement::Node);
        let containing = elk[edge].containing_node.map(ElkElement::Node);
        let gy = |e: Option<ElkElement>| e.and_then(|e| self.global(e)).map_or(0.0, |g| g.1);
        match original.and_then(|o| self.edge_coords_mode(o)) {
            Some(EdgeCoords::Root) => y + gy(containing),
            Some(EdgeCoords::Parent) => y + gy(containing) - gy(original),
            _ => y,
        }
    }
}

/// `transformProperties(jsonObj, holder)`: each layout option, in key order, through the meta
/// data service (`layoutOptions`, or the legacy `properties`).
fn transform_properties(json: &Json, props: &mut Properties) -> Result<(), ElkError> {
    let options = opt_object(json, "layoutOptions").or_else(|| opt_object(json, "properties"));
    if let Some(options) = options {
        for key in options.keys() {
            let value = string_val(options.get(key).expect("a key of the object"))?;
            layout_meta_data_service::set_option(props, key, &value)?;
        }
    }
    Ok(())
}

/// `transformIndividualSpacings(jsonObj, holder)`: not supported.
fn transform_individual_spacings(json: &Json) -> Result<(), ElkError> {
    if opt_object(json, "individualSpacings").is_some() {
        return Err(ElkError::unsupported("individualSpacings"));
    }
    Ok(())
}

/// `transformShapeLayout(jsonObj, shape)`.
fn transform_shape_layout(json: &Json, shape: &mut crate::graph::elk_graph::ShapeLayout) {
    shape.x = double_value_valid(opt_double(json, "x"));
    shape.y = double_value_valid(opt_double(json, "y"));
    shape.width = double_value_valid(opt_double(json, "width"));
    shape.height = double_value_valid(opt_double(json, "height"));
}
