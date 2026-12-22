// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `java.util` as GWT 2.11.0 emulates it in elkjs 0.11.1.
//!
//! | Java | Here | What GWT changes |
//! | --- | --- | --- |
//! | `Random` | [`Random`] | `nextInt(bound)` never rejects a draw; `nextGaussian` uses `Math.log` |
//! | `HashMap`, `HashSet` (and Guava's `Maps.newHashMap`, `Sets.newHashSet`, `HashMultimap`) | [`HashMap`], [`HashSet`] | iteration: string keys first in insertion order, then one bucket per hash code in first-insertion order |
//! | `LinkedHashMap`, `LinkedHashSet` | [`LinkedHashMap`], [`LinkedHashSet`] | none: insertion order, as in Java |
//! | `Collections.sort`, `List.sort`, `Arrays.sort(Object[])`, `Stream.sorted` | [`sort`], [`sort_range`] | a top-down merge sort, not TimSort |
//! | `EnumSet`, `Enum.ordinal`/`name`/`valueOf` | [`EnumSet`], [`JavaEnum`] | none: ordinal order |
//! | `Arrays.sort(double[])`, `Arrays.sort(int[])` | [`sort_doubles`], [`sort_ints`] | none visible: a total order has one result |

mod enum_set;
mod hash_map;
mod linked_hash_map;
mod random;
mod sort;

pub use enum_set::{EnumSet, JavaEnum};
pub use hash_map::{HashKey, HashMap, HashSet, JavaHash};
pub use linked_hash_map::{LinkedHashMap, LinkedHashSet};
pub use random::Random;
pub use sort::{sort, sort_doubles, sort_ints, sort_range, CompareResult};
