// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! Reader for the ELK reference corpus in `crates/kegla-flow/tests/golden/elk` (format in its
//! `README.md`): `manifest.json`, and per option set `<set>.tar.zst` (`index.json`, per case
//! `elk.in.json` and `elk.out.json` or `elk.err`) and `<set>.trace.tar.zst` (per case
//! `elk.trace.jsonl`), and the same pair for the FlowCraft-built graphs of all five sets
//! (`flowcraft.tar.zst` and `flowcraft-oob.tar.zst`, whose cases also hold `flowcraft.json`).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use kegla_elk::trace::{CaseRun, Json, Outcome};
use sha2::{Digest, Sha256};

/// The option sets, in the manifest's order.
pub const SETS: [&str; 5] = ["protocol", "stategraph", "class", "er", "fallback"];

/// Every archive pair: the five sets, then the FlowCraft-built graphs of all five.
pub const ARCHIVES: [&str; 7] = [
    "protocol",
    "stategraph",
    "class",
    "er",
    "fallback",
    "flowcraft",
    "flowcraft-oob",
];

/// An archive pair of FlowCraft-built graphs: counted at the manifest's top level, and every case
/// holds `flowcraft.json`.
fn flowcraft_built(set: &str) -> bool {
    !SETS.contains(&set)
}

pub struct Corpus {
    pub dir: PathBuf,
    pub manifest: Json,
}

/// One case of a set: its line of `index.json` and its files.
pub struct Case {
    pub id: String,
    pub index: Json,
    pub input_text: String,
    pub input: Json,
    pub outcome: Outcome,
    /// `elk.out.json` as recorded (`JSON.stringify` of elkjs's result), for a layout elkjs
    /// completed.
    pub output_text: Option<String>,
}

impl Case {
    /// `status` in `index.json`: `ok` or `error`.
    pub fn status(&self) -> &str {
        self.index
            .get("status")
            .and_then(Json::as_str)
            .unwrap_or("")
    }

    /// `events` in `index.json`: lines in the trace.
    pub fn events(&self) -> usize {
        self.index
            .get("events")
            .and_then(Json::as_f64)
            .map_or(0, |n| n as usize)
    }

    /// The recorded run, given its trace.
    pub fn expected(&self, trace: Vec<Json>) -> CaseRun {
        CaseRun {
            outcome: self.outcome.clone(),
            trace,
        }
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Corpus {
    pub fn open() -> Corpus {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../kegla-flow/tests/golden/elk");
        let text =
            std::fs::read_to_string(dir.join("manifest.json")).expect("corpus manifest.json");
        let manifest = Json::parse(&text).expect("manifest.json is JSON");
        Corpus { dir, manifest }
    }

    /// The manifest's numbers for an archive pair: `sets.<set>.<field>`, or `<archive>.<field>` for
    /// the FlowCraft-built graphs.
    pub fn set_count(&self, set: &str, field: &str) -> usize {
        let counts = if flowcraft_built(set) {
            self.manifest.get(set)
        } else {
            self.manifest.get("sets").and_then(|s| s.get(set))
        };
        counts
            .and_then(|s| s.get(field))
            .and_then(Json::as_f64)
            .unwrap_or_else(|| panic!("manifest: {set}.{field}")) as usize
    }

    /// The manifest's record of an archive (`archives.<name>.<field>`).
    pub fn archive_field<'a>(&'a self, name: &str, field: &str) -> &'a Json {
        self.manifest
            .get("archives")
            .and_then(|a| a.get(name))
            .and_then(|a| a.get(field))
            .unwrap_or_else(|| panic!("manifest: archives.{name}.{field}"))
    }

    /// Checks an archive's size and sha256 against the manifest.
    pub fn verify_archive(&self, name: &str) {
        let bytes = std::fs::read(self.dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            bytes.len() as f64,
            self.archive_field(name, "bytes").as_f64().unwrap(),
            "{name}: size"
        );
        assert_eq!(
            sha256_hex(&bytes),
            self.archive_field(name, "sha256").as_str().unwrap(),
            "{name}: sha256"
        );
    }

    /// Every case of a set, in `index.json` order, with its input and recorded outcome; checks
    /// that the archive holds exactly the files the index names and that `sha_in` matches.
    pub fn read_set(&self, set: &str) -> Vec<Case> {
        let name = format!("{set}.tar.zst");
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for_each_entry(&self.dir.join(&name), |path, bytes| {
            files.insert(path.to_owned(), bytes);
        });
        let expected_files = self.archive_field(&name, "files").as_f64().unwrap() as usize;
        assert_eq!(files.len(), expected_files, "{name}: entries");
        let index_text =
            String::from_utf8(files.remove("index.json").expect("index.json")).expect("UTF-8");
        let index =
            Json::parse_lines(&index_text).unwrap_or_else(|e| panic!("{name} index.json: {e}"));
        let mut cases = Vec::with_capacity(index.len());
        for line in index {
            let id = line
                .get("id")
                .and_then(Json::as_str)
                .expect("index id")
                .to_owned();
            let take = |files: &mut BTreeMap<String, Vec<u8>>, file: &str| {
                files
                    .remove(&format!("{id}/{file}"))
                    .map(|b| String::from_utf8(b).expect("UTF-8"))
            };
            let input_text =
                take(&mut files, "elk.in.json").unwrap_or_else(|| panic!("{id}: no elk.in.json"));
            assert_eq!(
                sha256_hex(input_text.as_bytes()),
                line.get("sha_in").and_then(Json::as_str).unwrap_or(""),
                "{id}: sha_in"
            );
            let input =
                Json::parse(&input_text).unwrap_or_else(|e| panic!("{id} elk.in.json: {e}"));
            let status = line
                .get("status")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_owned();
            let out = take(&mut files, "elk.out.json");
            let err = take(&mut files, "elk.err");
            if flowcraft_built(set) {
                take(&mut files, "flowcraft.json")
                    .unwrap_or_else(|| panic!("{id}: no flowcraft.json"));
            }
            let output_text = out.clone();
            let outcome = match (status.as_str(), out, err) {
                ("ok", Some(out), None) => Outcome::Layout(
                    Json::parse(&out).unwrap_or_else(|e| panic!("{id} elk.out.json: {e}")),
                ),
                ("error", None, Some(err)) => Outcome::Error(err),
                (s, o, e) => panic!(
                    "{id}: status {s:?} with elk.out.json {} and elk.err {}",
                    o.is_some(),
                    e.is_some()
                ),
            };
            cases.push(Case {
                id,
                index: line,
                input_text,
                input,
                outcome,
                output_text,
            });
        }
        assert!(
            files.is_empty(),
            "{name}: files not in index.json: {:?}",
            files.keys().take(5).collect::<Vec<_>>()
        );
        cases
    }

    /// Calls `f(case id, trace text)` for every trace of a set, in archive order (sorted by path).
    pub fn for_each_trace(&self, set: &str, mut f: impl FnMut(&str, String)) -> usize {
        let name = format!("{set}.trace.tar.zst");
        let mut count = 0;
        for_each_entry(&self.dir.join(&name), |path, bytes| {
            let id = path
                .strip_suffix("/elk.trace.jsonl")
                .unwrap_or_else(|| panic!("{name}: unexpected entry {path}"));
            f(id, String::from_utf8(bytes).expect("UTF-8"));
            count += 1;
        });
        count
    }
}

/// Streams the regular files of a `.tar.zst` archive as (path, contents).
fn for_each_entry(path: &Path, mut f: impl FnMut(&str, Vec<u8>)) {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let decoder = zstd::stream::read::Decoder::new(BufReader::new(file)).expect("zstd stream");
    let mut archive = tar::Archive::new(decoder);
    for entry in archive.entries().expect("tar entries") {
        let mut entry = entry.expect("tar entry");
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let name = entry
            .path()
            .expect("entry path")
            .to_string_lossy()
            .into_owned();
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).expect("entry contents");
        f(&name, bytes);
    }
}
