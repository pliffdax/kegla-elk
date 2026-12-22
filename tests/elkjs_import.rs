// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The import and engine paths outside the corpus, against elkjs 0.11.1's `elk.bundled.js`
//! (`tests/fixtures/elkjs-import.json`, written by `tests/oracle/elkjs-import.mjs`): inputs the
//! JSON importer and the layout engine reject must fail with elkjs's message, and graphs without
//! nodes (which run no layout) must come back as elkjs returns them.

mod support;

use kegla_elk::js::elk_js;
use kegla_elk::trace::{first_difference, Json};
use support::{fixture, str_of};

#[test]
fn errors_and_empty_graphs_equal_elkjs() {
    let f = fixture("elkjs-import.json");
    assert_eq!(
        str_of(&f, "elk_bundled_js_sha256"),
        "20dd2114d683ce758b3ce19bcc56e28a504a617b0d280f760407c37314631d0e",
        "elkjs 0.11.1's lib/elk.bundled.js"
    );
    let Some(Json::Obj(inputs)) = f.get("input") else {
        panic!("inputs")
    };
    let outputs = f.get("output").expect("outputs");
    assert_eq!(inputs.len(), 12);
    for (name, input) in inputs {
        let expected = outputs.get(name).expect("an output per input");
        let actual = elk_js::layout(input);
        match (expected.get("error").and_then(Json::as_str), &actual) {
            (Some(message), Err(e)) => {
                assert!(e.is_elkjs_error(), "{name}: {e}");
                assert_eq!(e.message(), message, "{name}");
            }
            (None, Ok(graph)) => {
                let ok = expected.get("ok").expect("a graph");
                assert_eq!(first_difference(ok, graph), None, "{name}");
            }
            (e, a) => panic!("{name}: elkjs {e:?}, port {a:?}"),
        }
    }
}
