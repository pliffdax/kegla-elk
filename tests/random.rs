// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `Random` against two oracles, 10^6 draws per (seed, method), 8 seeds, 26 methods:
//!
//! - `fixtures/random-gwt.json`: elkjs 0.11.1's compiled `java.util.Random` (the reference);
//!   every case must match.
//! - `fixtures/random-java.json`: OpenJDK's `java.util.Random`; every case must match except those
//!   in which the JDK rejected a `nextInt(bound)` draw (the fixture counts them), and those must
//!   differ.
//!
//! The fixtures are written by `tests/oracle/gwt-random.mjs` and `tests/oracle/RandomOracle.java`.

mod support;

use std::thread;

use kegla_elk::java::util::Random;
use kegla_elk::trace::Json;
use support::{arr_of, fixture, num_of, str_of, Fnv64};

fn int_word(v: i32) -> u64 {
    u64::from(v as u32)
}

fn mixed_method(i: u64) -> String {
    match i % 10 {
        0 => "nextInt".into(),
        1 => format!("nextInt:{}", i % 1000 + 1),
        2 => "nextLong".into(),
        3 => "nextBoolean".into(),
        4 => "nextFloat".into(),
        5 => "nextDouble".into(),
        6 => "nextInt:3".into(),
        7 => format!("nextInt:{}", 1u64 << (i % 31)),
        8 => format!("next:{}", i % 32 + 1),
        _ => format!("nextInt:{}", (i * 7919) % 2_147_483_646 + 1),
    }
}

/// One draw as a 64-bit word, encoded as the oracles encode it.
fn draw(r: &mut Random, method: &str, i: u64) -> u64 {
    let (name, arg) = match method.split_once(':') {
        Some((n, a)) => (n, Some(a.parse::<i64>().expect("numeric argument"))),
        None => (method, None),
    };
    match (name, arg) {
        ("next", Some(bits)) => int_word(r.next(bits as u32)),
        ("nextInt", None) => int_word(r.next_int()),
        ("nextInt", Some(bound)) => int_word(r.next_int_bounded(bound as i32)),
        ("nextLong", None) => r.next_long() as u64,
        ("nextBoolean", None) => u64::from(r.next_boolean()),
        ("nextFloat", None) => r.next_float().to_bits(),
        ("nextDouble", None) => r.next_double().to_bits(),
        ("mixed", None) => draw(r, &mixed_method(i), i),
        _ => panic!("unknown method {method}"),
    }
}

struct Outcome {
    digest: String,
    first: Vec<String>,
}

fn run(seed: i64, method: &str, draws: u64, first: usize) -> Outcome {
    let mut r = Random::new(seed);
    let mut fnv = Fnv64::default();
    let mut words = Vec::new();
    for i in 0..draws {
        let w = draw(&mut r, method, i);
        fnv.word(w);
        if words.len() < first {
            words.push(format!("{w:016x}"));
        }
    }
    Outcome {
        digest: fnv.hex(),
        first: words,
    }
}

fn strings(values: &[Json]) -> Vec<String> {
    values
        .iter()
        .map(|v| v.as_str().expect("string").to_owned())
        .collect()
}

#[test]
fn random_matches_elkjs_and_the_jdk_for_a_million_draws_of_each_method() {
    let gwt = fixture("random-gwt.json");
    let java = fixture("random-java.json");
    let draws = num_of(&gwt, "draws") as u64;
    assert_eq!(draws, 1_000_000);
    assert_eq!(num_of(&java, "draws") as u64, draws);
    let gwt_cases = arr_of(&gwt, "cases");
    let java_cases = arr_of(&java, "cases");
    assert_eq!(gwt_cases.len(), 8 * 26);
    assert_eq!(java_cases.len(), gwt_cases.len());

    // One thread per seed: the cases are independent.
    let jobs: Vec<(i64, String)> = gwt_cases
        .iter()
        .map(|c| {
            (
                str_of(c, "seed").parse::<i64>().expect("seed"),
                str_of(c, "method").to_owned(),
            )
        })
        .collect();
    let mut by_seed: Vec<Vec<(usize, i64, String)>> = Vec::new();
    for (i, (seed, method)) in jobs.into_iter().enumerate() {
        match by_seed.iter_mut().find(|g| g[0].1 == seed) {
            Some(group) => group.push((i, seed, method)),
            None => by_seed.push(vec![(i, seed, method)]),
        }
    }
    let mut results: Vec<Option<Outcome>> = (0..gwt_cases.len()).map(|_| None).collect();
    thread::scope(|s| {
        let handles: Vec<_> = by_seed
            .into_iter()
            .map(|group| {
                s.spawn(move || {
                    group
                        .into_iter()
                        .map(|(i, seed, method)| (i, run(seed, &method, draws, 4)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in handles {
            for (i, outcome) in h.join().expect("worker") {
                results[i] = Some(outcome);
            }
        }
    });

    let mut java_equal = 0;
    let mut java_rejecting = Vec::new();
    for ((g, j), outcome) in gwt_cases.iter().zip(java_cases).zip(&results) {
        let outcome = outcome.as_ref().expect("computed");
        let label = format!("seed {} {}", str_of(g, "seed"), str_of(g, "method"));
        assert_eq!(
            (str_of(j, "seed"), str_of(j, "method")),
            (str_of(g, "seed"), str_of(g, "method"))
        );
        assert_eq!(
            outcome.first,
            strings(arr_of(g, "first")),
            "{label}: first draws differ from elkjs"
        );
        assert_eq!(
            outcome.digest,
            str_of(g, "digest"),
            "{label}: digest differs from elkjs"
        );
        let rejections = num_of(j, "rejections") as u64;
        if rejections == 0 {
            assert_eq!(
                outcome.digest,
                str_of(j, "digest"),
                "{label}: digest differs from the JDK"
            );
            java_equal += 1;
        } else {
            assert_ne!(
                outcome.digest,
                str_of(j, "digest"),
                "{label}: the JDK rejected {rejections} draws"
            );
            java_rejecting.push(format!("{label} ({rejections})"));
        }
    }
    eprintln!(
        "{} cases x {draws} draws equal to elkjs; {java_equal} equal to the JDK; the JDK rejected nextInt(bound) draws in: {}",
        gwt_cases.len(),
        java_rejecting.join(", ")
    );
}
