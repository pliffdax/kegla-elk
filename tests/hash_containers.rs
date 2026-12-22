// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The GWT hash containers against elkjs's compiled `HashMap`, `HashSet`, `LinkedHashMap` and
//! `LinkedHashSet` (`fixtures/hash-gwt.json`, written by `tests/oracle/gwt-hash.mjs`): 16 random
//! sequences of 250 operations on keys of every kind (strings, Integers, Doubles, ELK Pairs and
//! identity-hashed objects, with colliding hash codes), replayed here; every result and every
//! iteration order must be equal.

mod support;

use kegla_elk::java::util::{HashKey, HashMap, HashSet, JavaHash, LinkedHashMap, LinkedHashSet};
use kegla_elk::trace::Json;
use support::{arr_of, fixture, num_of, str_of};

#[derive(Clone, Debug)]
enum Kind {
    Str(String),
    Int(i32),
    Double(f64),
    Pair(i32, i32),
    /// The k-th object of the sequence, with the `$H` elkjs gave it.
    Object(usize, i32),
}

/// A key and the text it was written as in the fixture (the stored key keeps its text, so the
/// iteration order prints the key object that was put first, as `Object.is` finds it in Node).
#[derive(Clone, Debug)]
struct Key {
    text: String,
    kind: Kind,
}

/// `org.eclipse.elk.core.util.Pair.hashCode()` of two Integers.
fn pair_hash(first: i32, second: i32) -> i32 {
    const MASK1: i32 = (1 << 16) - 1;
    const MASK2: i32 = !MASK1;
    ((first & MASK1) ^ (((second & MASK2) >> 16) & MASK1))
        | ((first & MASK2) ^ ((second & MASK1) << 16))
}

impl JavaHash for Key {
    fn hash_key(&self) -> HashKey<'_> {
        match &self.kind {
            Kind::Str(s) => HashKey::Str(s),
            Kind::Int(i) => HashKey::Code(*i),
            Kind::Double(d) => HashKey::Code(*d as i32),
            Kind::Pair(a, b) => HashKey::Code(pair_hash(*a, *b)),
            Kind::Object(_, h) => HashKey::Code(*h),
        }
    }

    #[allow(clippy::float_cmp)]
    fn java_equals(&self, other: &Self) -> bool {
        match (&self.kind, &other.kind) {
            (Kind::Str(a), Kind::Str(b)) => a == b,
            (Kind::Int(a), Kind::Int(b)) => a == b,
            (Kind::Double(a), Kind::Double(b)) => a == b,
            (Kind::Pair(a1, a2), Kind::Pair(b1, b2)) => a1 == b1 && a2 == b2,
            (Kind::Object(a, _), Kind::Object(b, _)) => a == b,
            _ => false,
        }
    }
}

fn key(text: &str, identity: &[i32]) -> Key {
    let (tag, rest) = text.split_once(':').expect("tagged key");
    let kind = match tag {
        "s" => Kind::Str(rest.to_owned()),
        "i" => Kind::Int(rest.parse().expect("int")),
        "d" => Kind::Double(match rest {
            "NaN" => f64::NAN,
            "-0" => -0.0,
            _ => rest.parse().expect("number"),
        }),
        "p" => {
            let (a, b) = rest.split_once(',').expect("pair");
            Kind::Pair(a.parse().expect("int"), b.parse().expect("int"))
        }
        "o" => {
            let k: usize = rest.parse().expect("object index");
            Kind::Object(k, identity[k])
        }
        _ => panic!("unknown key {text}"),
    };
    Key {
        text: text.to_owned(),
        kind,
    }
}

enum Container {
    HashMap(HashMap<Key, i64>),
    HashSet(HashSet<Key>),
    LinkedHashMap(LinkedHashMap<Key, i64>),
    LinkedHashSet(LinkedHashSet<Key>),
}

fn removes(text: &str, position: usize) -> bool {
    (text.bytes().map(usize::from).sum::<usize>() + position) % 2 == 1
}

impl Container {
    fn new(kind: &str) -> Container {
        match kind {
            "HashMap" => Container::HashMap(HashMap::new()),
            "HashSet" => Container::HashSet(HashSet::new()),
            "LinkedHashMap" => Container::LinkedHashMap(LinkedHashMap::new()),
            "LinkedHashSet" => Container::LinkedHashSet(LinkedHashSet::new()),
            _ => panic!("unknown container {kind}"),
        }
    }

    fn num_or_null(v: Option<i64>) -> Json {
        v.map_or(Json::Null, |v| Json::Num(v as f64))
    }

    fn apply(&mut self, op: &str, key: Option<Key>, value: Option<i64>) -> Json {
        match (self, op) {
            (Container::HashMap(m), "put") => {
                Self::num_or_null(m.insert(key.unwrap(), value.unwrap()))
            }
            (Container::LinkedHashMap(m), "put") => {
                Self::num_or_null(m.insert(key.unwrap(), value.unwrap()))
            }
            (Container::HashMap(m), "remove") => Self::num_or_null(m.remove(&key.unwrap())),
            (Container::LinkedHashMap(m), "remove") => Self::num_or_null(m.remove(&key.unwrap())),
            (Container::HashMap(m), "get") => Self::num_or_null(m.get(&key.unwrap()).copied()),
            (Container::LinkedHashMap(m), "get") => {
                Self::num_or_null(m.get(&key.unwrap()).copied())
            }
            (Container::HashSet(s), "add") => Json::Bool(s.insert(key.unwrap())),
            (Container::LinkedHashSet(s), "add") => Json::Bool(s.insert(key.unwrap())),
            (Container::HashSet(s), "remove") => Json::Bool(s.remove(&key.unwrap())),
            (Container::LinkedHashSet(s), "remove") => Json::Bool(s.remove(&key.unwrap())),
            (Container::HashSet(s), "contains") => Json::Bool(s.contains(&key.unwrap())),
            (Container::LinkedHashSet(s), "contains") => Json::Bool(s.contains(&key.unwrap())),
            (c, "retain") => {
                let (mut position, mut removed) = (0, 0);
                let mut keep = |k: &Key| {
                    let gone = removes(&k.text, position);
                    position += 1;
                    removed += usize::from(gone);
                    !gone
                };
                match c {
                    Container::HashMap(m) => m.retain(|k, _| keep(k)),
                    Container::LinkedHashMap(m) => m.retain(|k, _| keep(k)),
                    Container::HashSet(s) => s.retain(|k| keep(k)),
                    Container::LinkedHashSet(s) => s.retain(|k| keep(k)),
                }
                let size = match c {
                    Container::HashMap(m) => m.len(),
                    Container::LinkedHashMap(m) => m.len(),
                    Container::HashSet(s) => s.len(),
                    Container::LinkedHashSet(s) => s.len(),
                };
                Json::Arr(vec![Json::Num(removed as f64), Json::Num(size as f64)])
            }
            (c, "iter") => Json::Arr(match c {
                Container::HashMap(m) => m.iter().map(|(k, v)| entry(k, *v)).collect(),
                Container::LinkedHashMap(m) => m.iter().map(|(k, v)| entry(k, *v)).collect(),
                Container::HashSet(s) => s.iter().map(|k| Json::Str(k.text.clone())).collect(),
                Container::LinkedHashSet(s) => {
                    s.iter().map(|k| Json::Str(k.text.clone())).collect()
                }
            }),
            (_, op) => panic!("operation {op} does not apply"),
        }
    }
}

fn entry(k: &Key, v: i64) -> Json {
    Json::Arr(vec![Json::Str(k.text.clone()), Json::Num(v as f64)])
}

#[test]
fn hash_containers_iterate_and_answer_as_elkjs() {
    let fixture = fixture("hash-gwt.json");
    let sequences = arr_of(&fixture, "sequences");
    assert_eq!(sequences.len(), 16);
    let mut operations = 0;
    let mut iterations = 0;
    for sequence in sequences {
        let kind = str_of(sequence, "kind");
        let seed = num_of(sequence, "seed");
        let identity: Vec<i32> = arr_of(sequence, "identity")
            .iter()
            .map(|h| h.as_f64().unwrap() as i32)
            .collect();
        let mut container = Container::new(kind);
        for (i, op) in arr_of(sequence, "ops").iter().enumerate() {
            let op = op.as_array().expect("operation");
            let name = op[0].as_str().expect("operation name");
            let expected = op.last().expect("result");
            let (k, v) = match name {
                "put" => (
                    Some(key(op[1].as_str().unwrap(), &identity)),
                    Some(op[2].as_f64().unwrap() as i64),
                ),
                "add" | "remove" | "get" | "contains" => {
                    (Some(key(op[1].as_str().unwrap(), &identity)), None)
                }
                _ => (None, None),
            };
            let actual = container.apply(name, k, v);
            assert_eq!(
                &actual,
                expected,
                "{kind} seed {seed}, operation {i} {:?}",
                &op[..op.len() - 1]
            );
            operations += 1;
            iterations += usize::from(name == "iter");
        }
    }
    eprintln!("16 sequences, {operations} operations ({iterations} iterations) equal to elkjs");
}
