// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `java.lang` as GWT 2.11.0 compiles it for elkjs 0.11.1: the numeric helpers ELK calls, with
//! the semantics of the JavaScript elkjs runs, and the exceptions whose text elkjs reports.
//!
//! | Java | Here | Used from |
//! | --- | --- | --- |
//! | `Math.max(double, double)`, `Math.min(double, double)` | [`math::max`], [`math::min`] | S1 |
//! | `Double.compare` | [`double::compare`] | S1 |
//! | `Object.hashCode` (identity) | [`object::IdentityHash`] | S1 |
//! | `Double.parseDouble`, `Integer.parseInt` | [`double::parse_double`], [`double::parse_int`] | S1 |
//!
//! Left for the slices that need them: Guava's `DoubleMath.fuzzyEquals`, ELK's fuzzy
//! comparisons, `Math.round`/`signum`, and `TreeSet`/`TreeMap` with a comparator.

pub mod double;
pub mod math;
pub mod object;
