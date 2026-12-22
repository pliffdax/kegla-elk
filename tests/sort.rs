// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! GWT's merge sort against elkjs's compiled `mergeSort` (`fixtures/sort-gwt.json`, written by
//! `tests/oracle/gwt-sort.mjs`): for every case the same result, the same number of comparator
//! calls and the same sequence of `(a, b)` pairs, with comparators whose answers depend on that
//! sequence.

mod support;

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use kegla_elk::java::util::{sort, sort_range};
use support::{arr_of, fixture, num_of, str_of, Fnv64};

#[derive(Clone, Copy, Debug)]
struct Element {
    id: u32,
    key: u32,
}

fn xorshift(seed: u32) -> impl FnMut() -> u32 {
    let mut x = seed;
    move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    }
}

/// As `input` in gwt-sort.mjs: 0..n shuffled by Fisher-Yates, then keys with many ties.
fn input(n: u32, seed: u32) -> Vec<Element> {
    let mut rnd = xorshift(seed * 7 + n + 1);
    let mut ids: Vec<u32> = (0..n).collect();
    for i in (1..n as usize).rev() {
        let j = rnd() as usize % (i + 1);
        ids.swap(i, j);
    }
    let key_range = (n / 3).max(1);
    ids.into_iter()
        .map(|id| Element {
            id,
            key: rnd() % key_range,
        })
        .collect()
}

type Comparator = Box<dyn FnMut(&Element, &Element) -> i32>;

/// The three comparators of gwt-sort.mjs.
fn comparator(kind: &str, n: u32, seed: u32) -> Comparator {
    match kind {
        "keys" => Box::new(|a: &Element, b: &Element| a.key.cmp(&b.key) as i32),
        "noise" => {
            let mut rnd = xorshift(seed * 31 + n + 1);
            Box::new(move |_: &Element, _: &Element| (rnd() % 3) as i32 - 1)
        }
        "memo" => {
            let mut memo: BTreeMap<u64, i32> = BTreeMap::new();
            let mut above: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
            let key = |a: u32, b: u32| u64::from(a) * 100_000 + u64::from(b);
            let base = move |a: u32, b: u32| {
                let (lo, hi) = (a.min(b), a.max(b));
                let m = ((lo * 7919 + hi * 104_729) ^ seed) % 5;
                if m == 4 {
                    return 0;
                }
                let lo_smaller = m < 2;
                if (a == lo) == lo_smaller {
                    -1
                } else {
                    1
                }
            };
            Box::new(move |a: &Element, b: &Element| {
                if let Some(&r) = memo.get(&key(a.id, b.id)) {
                    return r;
                }
                let r = base(a.id, b.id);
                memo.insert(key(a.id, b.id), r);
                memo.insert(key(b.id, a.id), -r);
                if r != 0 {
                    let (small, big) = if r < 0 { (a.id, b.id) } else { (b.id, a.id) };
                    let known = above.get(&big).cloned().unwrap_or_default();
                    for &c in &known {
                        if !memo.contains_key(&key(small, c)) {
                            memo.insert(key(small, c), -1);
                            memo.insert(key(c, small), 1);
                        }
                    }
                    let list = above.entry(small).or_default();
                    for c in std::iter::once(big).chain(known) {
                        if !list.contains(&c) {
                            list.push(c);
                        }
                    }
                }
                r
            })
        }
        _ => panic!("unknown comparator {kind}"),
    }
}

fn perm_digest(v: &[Element]) -> String {
    let mut fnv = Fnv64::default();
    for e in v {
        fnv.word(u64::from(e.id));
    }
    fnv.hex()
}

#[test]
fn merge_sort_calls_the_comparator_as_elkjs_does() {
    let fixture = fixture("sort-gwt.json");
    let cases = arr_of(&fixture, "cases");
    assert!(cases.len() >= 300, "{} cases", cases.len());
    let mut calls_total = 0u64;
    let mut std_differs = 0;
    let mut std_compared = 0;
    for case in cases {
        let n = num_of(case, "n") as u32;
        let kind = str_of(case, "kind");
        let seed = num_of(case, "seed") as u32;
        let (from, to) = (num_of(case, "from") as usize, num_of(case, "to") as usize);
        let label = format!("n {n} {kind} seed {seed} range {from}..{to}");

        let mut v = input(n, seed);
        let mut cmp = comparator(kind, n, seed);
        let mut calls = 0u64;
        let mut log = Fnv64::default();
        let counted = |a: &Element, b: &Element| {
            calls += 1;
            log.word((u64::from(a.id) << 32) | u64::from(b.id));
            cmp(a, b)
        };
        if from == 0 && to == n as usize {
            sort(&mut v, counted);
        } else {
            sort_range(&mut v, from, to, counted);
        }
        calls_total += calls;

        assert_eq!(
            calls,
            num_of(case, "calls") as u64,
            "{label}: comparator calls"
        );
        assert_eq!(
            log.hex(),
            str_of(case, "calls_digest"),
            "{label}: sequence of comparator calls"
        );
        if let Some(perm) = case.get("perm") {
            let expected: Vec<u32> = perm
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap() as u32)
                .collect();
            let actual: Vec<u32> = v.iter().map(|e| e.id).collect();
            assert_eq!(actual, expected, "{label}: result");
        }
        assert_eq!(
            perm_digest(&v),
            str_of(case, "perm_digest"),
            "{label}: result digest"
        );

        // The same comparator through Rust's own stable sort, which may also panic on an
        // inconsistent comparator: shows that the port cannot use it for these sites.
        if kind != "keys" && n >= 16 && from == 0 {
            std_compared += 1;
            let mut w = input(n, seed);
            let mut cmp = comparator(kind, n, seed);
            let hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(|_| {}));
            let sorted = catch_unwind(AssertUnwindSafe(|| w.sort_by(|a, b| cmp(a, b).cmp(&0))));
            std::panic::set_hook(hook);
            if sorted.is_err() || perm_digest(&w) != str_of(case, "perm_digest") {
                std_differs += 1;
            }
        }
    }
    eprintln!(
        "{} cases equal to elkjs ({calls_total} comparator calls); Rust's slice::sort_by differs or panics on {std_differs} of {std_compared} stateful cases",
        cases.len()
    );
    assert!(std_differs > 0);
}
