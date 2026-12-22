// Copyright 2007 Google Inc.
//
// Licensed under the Apache License, Version 2.0 (the "License"); you may not use this file except
// in compliance with the License. You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software distributed under the
// License is distributed on an "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either
// express or implied. See the License for the specific language governing permissions and
// limitations under the License.
//
// SPDX-License-Identifier: Apache-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from GWT 2.11.0's emulation of
// java.lang.Double and java.lang.Number (user/super/com/google/gwt/emul/java/lang/Double.java,
// Number.java: compare, __parseAndValidateDouble, __parseAndValidateInt), as compiled into
// elkjs 0.11.1's elk-worker.js (compare_3, __parseAndValidateDouble, __parseAndValidateInt).
// Changes: the validating regular expression is written out as a matcher; JavaScript's
// parseFloat and parseInt are Rust's correctly rounded parsers on the validated text. Also
// Double.doubleValue as unboxing compiles it ($doubleValue, with checkCriticalNotNull from
// GWT's InternalPreconditions), a boxed Double being an Option.

use crate::error::{class, ElkError};

/// Unboxing a `Double` (`d.doubleValue()`, or a `Double` where a `double` is expected) as elkjs
/// compiles it: `$doubleValue` checks the reference with `checkCriticalNotNull` and throws
/// `NullPointerException` (no message) for null.
pub fn double_value(boxed: Option<f64>) -> Result<f64, ElkError> {
    boxed.ok_or(ElkError::Java {
        class: class::NULL_POINTER_EXCEPTION,
        message: None,
    })
}

/// `Double.compare(x, y)` as elkjs computes it: `-1`, `0` or `1`; `-0` is smaller than `+0`, and
/// `NaN` is larger than everything else and equal to itself.
pub fn compare(x: f64, y: f64) -> i32 {
    if x < y {
        return -1;
    }
    if x > y {
        return 1;
    }
    #[allow(clippy::float_cmp)]
    if x == y {
        return if x == 0.0 {
            compare(1.0 / x, 1.0 / y)
        } else {
            0
        };
    }
    if x.is_nan() {
        if y.is_nan() {
            0
        } else {
            1
        }
    } else {
        -1
    }
}

/// `Integer.compare(x, y)`.
pub fn compare_int(x: i32, y: i32) -> i32 {
    if x < y {
        -1
    } else if x == y {
        0
    } else {
        1
    }
}

/// The text of the `NumberFormatException` GWT throws for `s`.
pub fn number_format_message(s: &str) -> String {
    format!("For input string: \"{s}\"")
}

/// A character JavaScript's `\s` (and `parseFloat`'s leading-space rule) accepts.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `Double.parseDouble(s)` (and `Double.valueOf(s)`) in elkjs: `s` must match
/// `^\s*[+-]?(NaN|Infinity|((\d+\.?\d*)|(\.\d+))([eE][+-]?\d+)?[dDfF]?)\s*$`, then JavaScript's
/// `parseFloat` converts it. `Err` carries the `NumberFormatException` message.
pub fn parse_double(s: &str) -> Result<f64, String> {
    let trimmed = s.trim_matches(is_js_space);
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    let body = &trimmed[i..];
    let value = if body == "NaN" {
        f64::NAN
    } else if body == "Infinity" {
        f64::INFINITY
    } else {
        // ((\d+\.?\d*)|(\.\d+))([eE][+-]?\d+)?[dDfF]?
        let b = body.as_bytes();
        let mut j = 0;
        let int_digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
        j += int_digits;
        if int_digits > 0 {
            if j < b.len() && b[j] == b'.' {
                j += 1;
                j += b[j..].iter().take_while(|c| c.is_ascii_digit()).count();
            }
        } else {
            if j >= b.len() || b[j] != b'.' {
                return Err(number_format_message(s));
            }
            j += 1;
            let frac = b[j..].iter().take_while(|c| c.is_ascii_digit()).count();
            if frac == 0 {
                return Err(number_format_message(s));
            }
            j += frac;
        }
        let mantissa_end = j;
        let mut number_end = j;
        if j < b.len() && (b[j] == b'e' || b[j] == b'E') {
            let mut k = j + 1;
            if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
                k += 1;
            }
            let exp = b[k..].iter().take_while(|c| c.is_ascii_digit()).count();
            if exp == 0 {
                return Err(number_format_message(s));
            }
            j = k + exp;
            number_end = j;
        }
        if j < b.len() && matches!(b[j], b'd' | b'D' | b'f' | b'F') {
            j += 1;
        }
        if j != b.len() {
            return Err(number_format_message(s));
        }
        let _ = mantissa_end;
        body[..number_end]
            .parse::<f64>()
            .map_err(|_| number_format_message(s))?
    };
    Ok(if negative { -value } else { value })
}

/// `Integer.parseInt(s)` (and `Integer.valueOf(s)`) in elkjs: an optional `-` or `+`, then only
/// ASCII digits, within `int` range. `Err` carries the `NumberFormatException` message.
pub fn parse_int(s: &str) -> Result<i32, String> {
    let bytes = s.as_bytes();
    let start = usize::from(!bytes.is_empty() && (bytes[0] == b'-' || bytes[0] == b'+'));
    if bytes[start..].iter().any(|c| !c.is_ascii_digit()) {
        return Err(number_format_message(s));
    }
    if bytes.len() == start {
        // JavaScript's parseInt gives NaN.
        return Err(number_format_message(s));
    }
    // parseInt(s, 10) is exact up to 2^53; anything that long is out of range anyway.
    let digits = &s[start..];
    let magnitude: i64 = match digits.trim_start_matches('0') {
        "" => 0,
        d if d.len() > 12 => return Err(number_format_message(s)),
        d => d.parse::<i64>().map_err(|_| number_format_message(s))?,
    };
    let value = if bytes[0] == b'-' {
        -magnitude
    } else {
        magnitude
    };
    i32::try_from(value).map_err(|_| number_format_message(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_double_follows_gwt() {
        assert_eq!(parse_double("84.80000000000001"), Ok(84.800_000_000_000_01));
        assert_eq!(parse_double(" 1.5f "), Ok(1.5));
        assert_eq!(parse_double("-.5e1"), Ok(-5.0));
        assert_eq!(parse_double("1."), Ok(1.0));
        assert!(parse_double("NaN").unwrap().is_nan());
        assert_eq!(parse_double("-Infinity"), Ok(f64::NEG_INFINITY));
        for bad in ["", ".", "1e", "0x10", "1,5", "inf", "1.5ff", "e5"] {
            assert!(parse_double(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn parse_int_follows_gwt() {
        assert_eq!(parse_int("48"), Ok(48));
        assert_eq!(parse_int("+7"), Ok(7));
        assert_eq!(parse_int("-2147483648"), Ok(i32::MIN));
        for bad in ["", "-", "1.0", " 1", "2147483648", "1e3"] {
            assert!(parse_int(bad).is_err(), "{bad:?}");
        }
    }
}
