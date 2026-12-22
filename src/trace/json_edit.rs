// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! JSON as a JavaScript object graph: navigation by path, in-place edits with JavaScript's
//! property order, `Number.prototype.toString` and `JSON.stringify`. elkjs writes its result into
//! the object it was given, so the port edits the input [`Json`] the same way.

use super::json::Json;

/// One step from a JSON value to a member: an object key or an array index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonStep {
    Key(String),
    Index(usize),
}

/// The location of a value inside a JSON document, from its root.
pub type JsonPath = Vec<JsonStep>;

/// Whether `key` is an array index as JavaScript orders object keys (a canonical decimal
/// integer below 2^32 - 1): such keys come first, ascending, in every enumeration.
pub fn is_array_index(key: &str) -> bool {
    if key.is_empty() || key.len() > 10 || !key.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if key.len() > 1 && key.starts_with('0') {
        return false;
    }
    key.parse::<u64>().is_ok_and(|n| n < 4_294_967_295)
}

impl Json {
    /// The value at `path`.
    pub fn at(&self, path: &[JsonStep]) -> Option<&Json> {
        let mut v = self;
        for step in path {
            v = match (step, v) {
                (JsonStep::Key(k), Json::Obj(_)) => v.get(k)?,
                (JsonStep::Index(i), Json::Arr(items)) => items.get(*i)?,
                _ => return None,
            };
        }
        Some(v)
    }

    /// The value at `path`, mutably.
    pub fn at_mut(&mut self, path: &[JsonStep]) -> Option<&mut Json> {
        let mut v = self;
        for step in path {
            v = match (step, v) {
                (JsonStep::Key(k), Json::Obj(members)) => {
                    &mut members.iter_mut().find(|(key, _)| key == k)?.1
                }
                (JsonStep::Index(i), Json::Arr(items)) => items.get_mut(*i)?,
                _ => return None,
            };
        }
        Some(v)
    }

    /// Whether an object has the key (`key in obj`).
    pub fn has_key(&self, key: &str) -> bool {
        matches!(self, Json::Obj(members) if members.iter().any(|(k, _)| k == key))
    }

    /// `obj[key] = value`: an existing key keeps its place, a new one goes after the other
    /// non-index keys (an array-index key goes among the index keys, ascending).
    pub fn put(&mut self, key: &str, value: Json) {
        let Json::Obj(members) = self else {
            return;
        };
        if let Some(slot) = members.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value;
            return;
        }
        if is_array_index(key) {
            let n: u64 = key.parse().unwrap_or(0);
            let at = members
                .iter()
                .position(|(k, _)| !is_array_index(k) || k.parse::<u64>().unwrap_or(0) > n)
                .unwrap_or(members.len());
            members.insert(at, (key.to_owned(), value));
        } else {
            members.push((key.to_owned(), value));
        }
    }

    /// `delete obj[key]`.
    pub fn remove_key(&mut self, key: &str) -> Option<Json> {
        let Json::Obj(members) = self else {
            return None;
        };
        let at = members.iter().position(|(k, _)| k == key)?;
        Some(members.remove(at).1)
    }

    /// The keys of an object in `for (key in obj)` order.
    pub fn keys(&self) -> Vec<&str> {
        match self {
            Json::Obj(members) => members.iter().map(|(k, _)| k.as_str()).collect(),
            _ => Vec::new(),
        }
    }

    /// Reorders the keys of every object as `JSON.parse` would have created them: array-index
    /// keys first, ascending, then the others in document order. A document parsed by
    /// [`Json::parse`] keeps document order; this gives the order elkjs sees.
    pub fn normalize_js_key_order(&mut self) {
        match self {
            Json::Obj(members) => {
                if members.iter().any(|(k, _)| is_array_index(k)) {
                    let (mut index, other): (Vec<_>, Vec<_>) =
                        members.drain(..).partition(|(k, _)| is_array_index(k));
                    // Ascending numeric order; keys are distinct.
                    let mut keyed: Vec<(u64, (String, Json))> = index
                        .drain(..)
                        .map(|m| (m.0.parse::<u64>().unwrap_or(0), m))
                        .collect();
                    crate::java::util::sort(&mut keyed, |a, b| a.0.cmp(&b.0));
                    members.extend(keyed.into_iter().map(|(_, m)| m));
                    members.extend(other);
                }
                for (_, v) in members.iter_mut() {
                    v.normalize_js_key_order();
                }
            }
            Json::Arr(items) => {
                for v in items {
                    v.normalize_js_key_order();
                }
            }
            _ => {}
        }
    }

    /// `JSON.stringify(value)`: compact, numbers as JavaScript prints them, `NaN` and the
    /// infinities as `null`.
    pub fn to_js_string(&self) -> String {
        let mut out = String::new();
        stringify(self, &mut out);
        out
    }
}

fn stringify(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Num(n) => {
            if n.is_finite() {
                out.push_str(&js_number_to_string(*n));
            } else {
                out.push_str("null");
            }
        }
        Json::Str(s) => quote(s, out),
        Json::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                stringify(item, out);
            }
            out.push(']');
        }
        Json::Obj(members) => {
            out.push('{');
            for (i, (k, v)) in members.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote(k, out);
                out.push(':');
                stringify(v, out);
            }
            out.push('}');
        }
    }
}

fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `Number.prototype.toString()` (and `'' + n`): the shortest digits that round-trip, in
/// positional notation for exponents from -7 to 20 and in `1.5e+21` form otherwise.
pub fn js_number_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n == 0.0 {
        return "0".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let sign = if n < 0.0 { "-" } else { "" };
    // Rust's `{:e}` writes the shortest round-trip digits as d.ddde±x.
    let sci = format!("{:e}", n.abs());
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    // value = 0.d1d2...dk * 10^n
    let point = exp.parse::<i32>().unwrap_or(0) + 1;
    let body = if k <= point && point <= 21 {
        format!("{digits}{}", "0".repeat((point - k) as usize))
    } else if 0 < point && point <= 21 {
        format!(
            "{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        )
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", "0".repeat((-point) as usize))
    } else {
        let e = point - 1;
        let e = if e >= 0 {
            format!("+{e}")
        } else {
            e.to_string()
        };
        if k == 1 {
            format!("{digits}e{e}")
        } else {
            format!("{}.{}e{e}", &digits[..1], &digits[1..])
        }
    };
    format!("{sign}{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_javascript() {
        for (n, s) in [
            (48.0, "48"),
            (84.80000000000001, "84.80000000000001"),
            (0.1, "0.1"),
            (1e21, "1e+21"),
            (1.5e21, "1.5e+21"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (0.000001, "0.000001"),
            (-2.5, "-2.5"),
            (1.600_000_023_841_858, "1.600000023841858"),
            (5e-324, "5e-324"),
        ] {
            assert_eq!(js_number_to_string(n), s, "{n:e}");
        }
    }

    #[test]
    fn put_keeps_places_and_appends() {
        let mut v = Json::parse(r#"{"a":1,"width":2}"#).unwrap();
        v.put("width", Json::Num(3.0));
        v.put("x", Json::Num(4.0));
        assert_eq!(v.to_js_string(), r#"{"a":1,"width":3,"x":4}"#);
        v.put("2", Json::Null);
        assert_eq!(v.keys(), vec!["2", "a", "width", "x"]);
        let mut w = Json::parse(r#"{"b":1,"10":2,"1":3}"#).unwrap();
        w.normalize_js_key_order();
        assert_eq!(w.keys(), vec!["1", "10", "b"]);
    }
}
