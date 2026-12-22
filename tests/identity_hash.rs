// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! GWT's identity hash counter (`$H`) as the port draws it on import, against the values
//! elkjs 0.11.1 leaves on the JSON node objects (`tests/fixtures/elkjs-hash.json`, written by
//! `tests/oracle/elkjs-hash.mjs`). elkjs's counter carries over from everything hashed before in
//! its process, so the values are compared relative to the root object's: equal differences mean
//! the port hashes the same objects between them, in the same order.

mod support;

use kegla_elk::graph::elk_graph::{ElkGraph, ElkNodeId};
use kegla_elk::graph::json::json_importer::JsonImporter;
use kegla_elk::java::lang::object::IdentityHashCounter;
use kegla_elk::trace::{Json, JsonStep};
use support::fixture;

#[test]
fn import_draws_identity_hashes_in_elkjs_order() {
    let f = fixture("elkjs-hash.json");
    let cases = f.as_array().expect("cases");
    assert_eq!(cases.len(), 2);
    for case in cases {
        let input = case.get("input").expect("input");
        let Some(Json::Obj(expected)) = case.get("hashes") else {
            panic!("hashes")
        };
        let mut elk = ElkGraph::new(IdentityHashCounter::new());
        let root = JsonImporter::new()
            .transform(&mut elk, input)
            .expect("import");
        assert_eq!(root, ElkNodeId(0));

        let path_of = |n: usize| -> String {
            elk.nodes[n]
                .json
                .as_ref()
                .expect("a node from JSON")
                .iter()
                .map(|s| match s {
                    JsonStep::Key(k) => format!("/{k}"),
                    JsonStep::Index(i) => format!("/{i}"),
                })
                .collect()
        };
        let ours: Vec<(String, i32)> = (0..elk.nodes.len())
            .map(|n| (path_of(n), elk.nodes[n].json_hash.peek().expect("hashed")))
            .collect();
        assert_eq!(ours.len(), expected.len());
        let our_root = ours[0].1;
        let their_root = expected[0].1.as_f64().unwrap() as i32;
        for ((path, ours), (their_path, theirs)) in ours.iter().zip(expected) {
            assert_eq!(path, their_path);
            assert_eq!(
                ours - our_root,
                theirs.as_f64().unwrap() as i32 - their_root,
                "{path}"
            );
        }
    }
}
