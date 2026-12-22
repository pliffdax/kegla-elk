// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The `java.lang` helpers against elkjs 0.11.1's compiled code (`tests/fixtures/lang-gwt.json`,
//! written by `tests/oracle/gwt-lang.mjs`): `Math.max`, `Math.min` and `Double.compare` on every
//! pair of 21 special values (zeros of both signs, subnormals, infinities, NaN), and
//! `Double.parseDouble` and `Integer.parseInt` on 32 strings.

mod support;

use kegla_elk::java::lang::{double, math};
use kegla_elk::trace::Json;
use support::{arr_of, fixture, str_of};

fn from_bits(hex: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(hex, 16).expect("hex bits"))
}

fn bits(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

#[test]
fn max_min_and_compare_equal_elkjs() {
    let f = fixture("lang-gwt.json");
    let pairs = arr_of(&f, "pairs");
    assert_eq!(pairs.len(), 21 * 21);
    for p in pairs {
        let a = from_bits(str_of(p, "a"));
        let b = from_bits(str_of(p, "b"));
        assert_eq!(bits(math::max(a, b)), str_of(p, "max"), "max({a:e}, {b:e})");
        assert_eq!(bits(math::min(a, b)), str_of(p, "min"), "min({a:e}, {b:e})");
        let compare = p.get("compare").and_then(Json::as_f64).unwrap() as i32;
        assert_eq!(double::compare(a, b), compare, "compare({a:e}, {b:e})");
    }
}

#[test]
fn parsing_equals_elkjs() {
    let f = fixture("lang-gwt.json");
    let parsed = arr_of(&f, "parsed");
    assert_eq!(parsed.len(), 32);
    for p in parsed {
        let s = str_of(p, "s");
        let expect = |key: &str| -> Result<f64, String> {
            let v = p.get(key).unwrap();
            match v.get("value").and_then(Json::as_str) {
                Some(hex) => Ok(from_bits(hex)),
                None => Err(str_of(v, "error")
                    .strip_prefix("java.lang.NumberFormatException: ")
                    .expect("a NumberFormatException")
                    .to_owned()),
            }
        };
        match (expect("double"), double::parse_double(s)) {
            (Ok(e), Ok(a)) => assert_eq!(bits(a), bits(e), "parseDouble({s:?})"),
            (Err(e), Err(a)) => assert_eq!(a, e, "parseDouble({s:?})"),
            (e, a) => panic!("parseDouble({s:?}): elkjs {e:?}, port {a:?}"),
        }
        match (expect("int"), double::parse_int(s)) {
            // A Java int is a JavaScript number in elkjs, so "-0" parses to -0; as an int it is
            // 0, which is all a Rust i32 can hold.
            (Ok(e), Ok(a)) => assert!(f64::from(a) == e, "parseInt({s:?}): {a} against {e:e}"),
            (Err(e), Err(a)) => assert_eq!(a, e, "parseInt({s:?})"),
            (e, a) => panic!("parseInt({s:?}): elkjs {e:?}, port {a:?}"),
        }
    }
}
