// Copyright 2009 Google Inc.
//
// Licensed to the Apache Software Foundation (ASF) under one or more contributor license
// agreements. See the NOTICE file distributed with this work for additional information regarding
// copyright ownership. The ASF licenses this file to You under the Apache License, Version 2.0
// (the "License"); you may not use this file except in compliance with the License. You may obtain
// a copy of the License at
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
// java.util.Random (user/super/com/google/gwt/emul/java/util/Random.java) as compiled into
// elkjs 0.11.1's elk-worker.js. Changes: the 48-bit state is kept in a u64 instead of two
// 24-bit doubles (the same integer arithmetic); the clock-seeded constructor, nextBytes and
// nextGaussian are left out; float results are returned as f64.

/// `java.util.Random` as GWT emulates it: Java's 48-bit linear congruential generator, with
/// GWT's `nextInt(bound)`.
///
/// Every method draws exactly as many values from the generator as GWT's does, so the port must
/// call them in ELK's order, including calls whose result ELK ignores.
///
/// Where GWT differs from the JDK:
///
/// - [`next_int_bounded`](Self::next_int_bounded) with a bound that is not a power of two:
///   GWT computes Java's overflow test (`bits - val + (bound - 1) < 0`) in doubles, where it
///   never holds, so it returns `next(31) % bound` and never draws again. The JDK draws again
///   when `next(31)` falls in the incomplete last block of `2^31` (probability
///   `(2^31 mod bound) / 2^31` per call).
/// - [`next_float`](Self::next_float) is `next(24) * 2^-24` without rounding to `float`; the
///   value is the same, because it is exact in single precision.
///
/// `nextGaussian` is left out: no reached ELK code calls it, GWT pruned it from elkjs, and GWT's
/// source computes it with JavaScript's `Math.log`, which in V8 is neither Java's
/// `StrictMath.log` nor any Rust `log` (see the crate README).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Random {
    seed: u64,
}

const MULTIPLIER: u64 = 0x5_DEEC_E66D;
const ADDEND: u64 = 0xB;
const MASK: u64 = (1 << 48) - 1;

impl Random {
    /// `new Random(seed)`.
    pub fn new(seed: i64) -> Self {
        let mut random = Random { seed: 0 };
        random.set_seed(seed);
        random
    }

    /// `setSeed(seed)`.
    pub fn set_seed(&mut self, seed: i64) {
        self.seed = (seed as u64 ^ MULTIPLIER) & MASK;
    }

    /// `next(bits)`, `1 <= bits <= 32`: the top `bits` bits of the advanced state, as a signed
    /// 32-bit value (negative only for `bits == 32`).
    pub fn next(&mut self, bits: u32) -> i32 {
        debug_assert!((1..=32).contains(&bits));
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND) & MASK;
        (self.seed >> (48 - bits)) as u32 as i32
    }

    /// `nextInt()`.
    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    /// `nextInt(bound)` as GWT computes it; see the type's documentation.
    ///
    /// Panics when `bound <= 0`, where Java throws `IllegalArgumentException`.
    pub fn next_int_bounded(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        if bound & bound.wrapping_neg() == bound {
            // GWT: (int) (bound * next(31) * 2^-31), exact in doubles because bound is a power
            // of two; the same as Java's (int) ((bound * (long) next(31)) >> 31).
            return ((i64::from(bound) * i64::from(self.next(31))) >> 31) as i32;
        }
        self.next(31) % bound
    }

    /// `nextLong()`: `((long) next(32) << 32) + next(32)`, wrapping.
    pub fn next_long(&mut self) -> i64 {
        let high = i64::from(self.next(32));
        let low = i64::from(self.next(32));
        (high << 32).wrapping_add(low)
    }

    /// `nextBoolean()`.
    pub fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    /// `nextFloat()`, returned as the `f64` GWT computes: `next(24) * 2^-24`.
    pub fn next_float(&mut self) -> f64 {
        f64::from(self.next(24)) * TWO_TO_THE_MINUS_24
    }

    /// `nextDouble()`: `next(26) * 2^-26 + next(27) * 2^-53`, in that order.
    pub fn next_double(&mut self) -> f64 {
        let high = f64::from(self.next(26)) * TWO_TO_THE_MINUS_26;
        high + f64::from(self.next(27)) * TWO_TO_THE_MINUS_53
    }
}

const TWO_TO_THE_MINUS_24: f64 = 1.0 / 16_777_216.0;
const TWO_TO_THE_MINUS_26: f64 = 1.0 / 67_108_864.0;
const TWO_TO_THE_MINUS_53: f64 = 1.0 / 9_007_199_254_740_992.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_draws_of_seed_one_match_java() {
        // From `new java.util.Random(1)` on OpenJDK 25; the oracle test covers 10^6 draws.
        let mut r = Random::new(1);
        assert_eq!(r.next_int(), -1_155_869_325);
        assert_eq!(r.next_int(), 431_529_176);
        let mut r = Random::new(1);
        assert_eq!(r.next_int_bounded(10), 5);
        assert_eq!(r.next_long(), 1_853_403_699_951_111_791);
    }

    #[test]
    fn constants_are_powers_of_two() {
        // The values elk-worker.js uses: $intern_81, $intern_78, $intern_79.
        assert_eq!(
            TWO_TO_THE_MINUS_24,
            "5.9604644775390625E-8".parse::<f64>().unwrap()
        );
        assert_eq!(
            TWO_TO_THE_MINUS_26,
            "1.4901161193847656E-8".parse::<f64>().unwrap()
        );
        assert_eq!(
            TWO_TO_THE_MINUS_53,
            "1.1102230246251565E-16".parse::<f64>().unwrap()
        );
        assert_eq!(TWO_TO_THE_MINUS_24, 2f64.powi(-24));
    }

    #[test]
    #[should_panic(expected = "bound must be positive")]
    fn zero_bound_panics() {
        Random::new(1).next_int_bounded(0);
    }
}
