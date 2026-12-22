// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The mechanical part of the porting rules in this crate's README, checked on every `.rs` file
//! under `src/`: licence headers, no `f32`, no std hash containers, no std sorts outside
//! `java/util/sort.rs`, no fused multiply-add.
//!
//! A file needs ELK's header (rule 2): the Java file's copyright line, the EPL-2.0 sentence,
//! `SPDX-License-Identifier: EPL-2.0` and the "Translated to Rust and modified" notice, unless
//! it is Kegla's own (`KEGLA_OWN`), derived from GWT (`FROM_GWT`, which need GWT's Apache-2.0
//! header and the same notice instead, and which `NOTICE` names) or holds nothing but module
//! declarations and re-exports (a `mod.rs` that only lists a package's files). Every file needs an
//! SPDX line. Releases depend on this check (EPL-2.0 §3.3, docs/releasing.md), so its own tests
//! below prove that it fails on a file without the header.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("src directory") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The file's text without comments and string literals, so that documentation may name what
/// code must not use.
fn code_only(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i..].starts_with(b"/*") {
            i += 2;
            while i < bytes.len() && !bytes[i..].starts_with(b"*/") {
                i += 1;
            }
            i += 2;
        } else if bytes[i..].starts_with(b"'\"'") {
            i += 3; // the character literal '"'
        } else if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                i += if bytes[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

/// Kegla's own files: not translated from anything.
const KEGLA_OWN: [&str; 10] = [
    "lib.rs",
    "error.rs",
    "java/mod.rs",
    "java/util/mod.rs",
    "java/util/enum_set.rs",
    "trace/mod.rs",
    "trace/json.rs",
    "trace/json_edit.rs",
    "trace/compare.rs",
    "trace/dump.rs",
];

/// The files derived from GWT's Java emulation (Apache-2.0), which `NOTICE` lists.
const FROM_GWT: [&str; 7] = [
    "java/lang/double.rs",
    "java/lang/math.rs",
    "java/lang/object.rs",
    "java/util/hash_map.rs",
    "java/util/linked_hash_map.rs",
    "java/util/random.rs",
    "java/util/sort.rs",
];

/// Whether a file's code is only module declarations and re-exports.
fn only_declares_modules(code: &str) -> bool {
    code.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .all(|s| {
            let s = s
                .trim_start_matches("pub ")
                .trim_start_matches("pub(crate) ");
            s.starts_with("mod ") || s.starts_with("use ")
        })
}

/// What is wrong with the licence header of the file `rel` (its path under `src/`), by rule 2.
fn header_problems(rel: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let head: String = text.lines().take(40).collect::<Vec<_>>().join("\n");
    if !head.contains("SPDX-License-Identifier: ") {
        problems.push(format!(
            "{rel}: no SPDX-License-Identifier line in the header"
        ));
    }
    let translated = "Translated to Rust and modified";
    if FROM_GWT.contains(&rel) {
        if !head
            .lines()
            .any(|l| l.starts_with("// Copyright 20") && l.contains("Google Inc."))
        {
            problems.push(format!(
                "{rel}: a file derived from GWT needs GWT's copyright line"
            ));
        }
        for needle in [
            "Apache License, Version 2.0",
            "SPDX-License-Identifier: Apache-2.0",
            translated,
        ] {
            if !head.contains(needle) {
                problems.push(format!(
                    "{rel}: a file derived from GWT needs {needle:?} in its header"
                ));
            }
        }
        return problems;
    }
    if head.contains("Apache-2.0") || head.contains("Apache License") {
        problems.push(format!(
            "{rel}: an Apache-2.0 header outside FROM_GWT; list the file there and in NOTICE"
        ));
    }
    if KEGLA_OWN.contains(&rel) || only_declares_modules(&code_only(text)) {
        return problems;
    }
    // The Java file's own copyright line: "Kiel University and others" in almost every
    // file, the author's name in a few (`LongEdgeOrderingStrategy`: "sdo and others").
    if !head
        .lines()
        .any(|l| l.starts_with("// Copyright (c) 20") && l.contains(" and others."))
        && !head.contains("Kiel University")
    {
        problems.push(format!(
            "{rel}: a file translated from ELK needs the Java file's copyright line"
        ));
    }
    for needle in [
        "Eclipse Public License 2.0",
        "SPDX-License-Identifier: EPL-2.0",
        translated,
    ] {
        if !head.contains(needle) {
            problems.push(format!(
                "{rel}: a file translated from ELK needs {needle:?} in its header"
            ));
        }
    }
    problems
}

#[test]
fn source_files_follow_the_porting_rules() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    files.sort();
    let mut problems = Vec::new();
    for path in &files {
        let rel = path
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(path).expect("source file");
        problems.extend(header_problems(&rel, &text));
        let code = code_only(&text);
        let words: Vec<&str> = code
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .collect();
        if words.contains(&"f32") {
            problems.push(format!("{rel}: f32 (Java float is f64 in elkjs)"));
        }
        if words.contains(&"mul_add") {
            problems.push(format!("{rel}: mul_add (no fused multiply-add)"));
        }
        if code.contains("std::collections::HashMap")
            || code.contains("std::collections::HashSet")
            || (code.contains("std::collections::{")
                && (words.contains(&"HashMap") || words.contains(&"HashSet"))
                && !rel.starts_with("java/util/"))
        {
            problems.push(format!("{rel}: std hash container (use crate::java::util)"));
        }
        if rel != "java/util/sort.rs" {
            for sort in [
                ".sort()",
                ".sort_by(",
                ".sort_by_key(",
                ".sort_by_cached_key(",
                ".sort_unstable",
            ] {
                if code.contains(sort) {
                    problems.push(format!("{rel}: {sort} (use crate::java::util::sort)"));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "porting rules:\n{}",
        problems.join("\n")
    );
    for listed in KEGLA_OWN.iter().chain(FROM_GWT.iter()) {
        assert!(src.join(listed).is_file(), "{listed} is listed but not in src/");
    }
}

/// The header of a translated file, as `src/alg/layered/p1cycles/greedy_cycle_breaker.rs` has it.
const ELK_HEADER: &str = "// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p1cycles/
// GreedyCycleBreaker.java. Changes: functions on the arena.
";

const CODE: &str = "\npub fn process() -> usize {\n    1\n}\n";

#[test]
fn the_header_check_passes_a_translated_file_with_its_header() {
    let file = format!("{ELK_HEADER}{CODE}");
    assert_eq!(header_problems("alg/layered/p1cycles/x.rs", &file), Vec::<String>::new());
}

#[test]
fn the_header_check_fails_on_a_translated_file_without_the_header() {
    let problems = header_problems("alg/layered/p1cycles/x.rs", CODE);
    for expected in [
        "no SPDX-License-Identifier line",
        "the Java file's copyright line",
        "\"Eclipse Public License 2.0\"",
        "\"SPDX-License-Identifier: EPL-2.0\"",
        "\"Translated to Rust and modified\"",
    ] {
        assert!(
            problems.iter().any(|p| p.contains(expected)),
            "{expected} not reported: {problems:?}"
        );
    }
}

#[test]
fn the_header_check_fails_on_each_missing_part_of_the_header() {
    for (line, expected) in [
        ("Kiel University and others", "copyright line"),
        ("Eclipse Public License 2.0", "Eclipse Public License 2.0"),
        ("SPDX-License-Identifier: EPL-2.0", "SPDX"),
        ("Translated to Rust and modified", "Translated to Rust and modified"),
    ] {
        let header: String = ELK_HEADER
            .lines()
            .filter(|l| !l.contains(line))
            .map(|l| format!("{l}\n"))
            .collect();
        let problems = header_problems("core/x.rs", &format!("{header}{CODE}"));
        assert!(
            problems.iter().any(|p| p.contains(expected)),
            "without {line:?}: {problems:?}"
        );
    }
}

#[test]
fn the_header_check_holds_gwt_files_to_the_apache_header() {
    // An ELK header on a GWT file is the wrong licence.
    let problems = header_problems("java/util/random.rs", &format!("{ELK_HEADER}{CODE}"));
    assert!(problems.iter().any(|p| p.contains("Apache License")), "{problems:?}");
    // An Apache header on a file NOTICE does not list.
    let real = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/java/util/random.rs"),
    )
    .unwrap();
    assert_eq!(header_problems("java/util/random.rs", &real), Vec::<String>::new());
    let problems = header_problems("core/x.rs", &real);
    assert!(problems.iter().any(|p| p.contains("outside FROM_GWT")), "{problems:?}");
}

#[test]
fn notice_and_licences_name_both_sources() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let notice = std::fs::read_to_string(root.join("NOTICE")).expect("NOTICE");
    for needle in [
        "Eclipse Layout Kernel",
        "https://github.com/eclipse-elk/elk",
        "v0.11.0",
        "elkjs 0.11.1",
        "Kiel University and others",
        "Eclipse Public License 2.0",
        "SPDX-License-Identifier: EPL-2.0",
        "https://github.com/pliffdax/kegla-elk",
        "GWT",
        "Google Inc.",
        "Apache License, Version 2.0",
        "Apache Harmony",
        "Guava",
        "The Guava Authors",
    ] {
        assert!(notice.contains(needle), "NOTICE does not say {needle:?}");
    }
    let flat = notice.split_whitespace().collect::<Vec<_>>().join(" ");
    for file in FROM_GWT {
        let name = file.rsplit('/').next().unwrap();
        assert!(flat.contains(name), "NOTICE does not name the GWT-derived {file}");
    }
    let epl = std::fs::read_to_string(root.join("LICENSE")).expect("LICENSE");
    assert!(epl.starts_with("Eclipse Public License - v 2.0"));
    let apache = std::fs::read_to_string(root.join("LICENSE-APACHE")).expect("LICENSE-APACHE");
    assert!(apache.contains("Apache License") && apache.contains("Version 2.0, January 2004"));
}
