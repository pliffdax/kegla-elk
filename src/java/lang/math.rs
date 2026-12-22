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
// java.lang.Math (user/super/com/google/gwt/emul/java/lang/Math.java), which calls JavaScript's
// Math.max, Math.min and Math.round. Changes: written out as the comparisons ECMAScript specifies
// for them; `round` as V8 computes JavaScript's Math.round, then GWT's conversion to `long`.
// `fuzzy_equals` is from Guava 31.1's com.google.common.math.DoubleMath.fuzzyEquals (Copyright
// (C) 2011 The Guava Authors, Apache-2.0), as guava-gwt compiles it into elkjs.

/// `Math.max(double, double)` in elkjs, which is JavaScript's `Math.max`: `NaN` if either
/// argument is `NaN`, and `+0` is larger than `-0`. Java's `Math.max` agrees; Rust's `f64::max`
/// does not (it returns the other argument for `NaN`, and either zero).
#[inline]
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() && b.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(double, double)` in elkjs, which is JavaScript's `Math.min`: `NaN` if either
/// argument is `NaN`, and `-0` is smaller than `+0`.
#[inline]
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() || b.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.max(int, int)`.
#[inline]
pub fn max_int(a: i32, b: i32) -> i32 {
    if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(int, int)`.
#[inline]
pub fn min_int(a: i32, b: i32) -> i32 {
    if a < b {
        a
    } else {
        b
    }
}

/// `Math.round(double)` in elkjs: JavaScript's `Math.round` (the nearest integer, ties toward
/// positive infinity; V8 computes it as `ceil(x)`, less one if that is more than `x + 0.5`), then
/// GWT's `long` from a double (`NaN` is 0, values past the range saturate), as Java's
/// `Math.round` also rounds.
#[inline]
pub fn round(x: f64) -> i64 {
    let mut r = x.ceil();
    if r - 0.5 > x {
        r -= 1.0;
    }
    r as i64
}

/// Guava's `DoubleMath.fuzzyEquals(a, b, tolerance)`: whether `a` and `b` differ by at most
/// `tolerance` (`Math.copySign(a - b, 1.0) <= tolerance`, which is false for a `NaN`
/// difference), or are equal (infinities), or are both `NaN`. The tolerance is not checked for
/// being non-negative (every caller passes a constant).
pub fn fuzzy_equals(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance || a == b || (a.is_nan() && b.is_nan())
}
