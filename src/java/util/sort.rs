// Copyright 2008 Google Inc.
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
// java.util.Arrays (mergeSort, insertionSort, merge in
// user/super/com/google/gwt/emul/java/util/Arrays.java), as compiled into elkjs 0.11.1's
// elk-worker.js. Changes: the sort permutes indices and then moves the elements, so it needs
// neither Clone nor a temporary copy of the elements; the comparator is a closure.

use std::cmp::Ordering;

/// What a comparator returns: Java's `int`, or an [`Ordering`]. GWT's sort only asks whether
/// the result is greater than zero.
pub trait CompareResult {
    /// `compare(a, b) > 0`.
    fn is_greater(&self) -> bool;
}

impl CompareResult for i32 {
    fn is_greater(&self) -> bool {
        *self > 0
    }
}

impl CompareResult for Ordering {
    fn is_greater(&self) -> bool {
        *self == Ordering::Greater
    }
}

/// `Collections.sort(list, c)`, `list.sort(c)`, `Arrays.sort(array, c)` and `Stream.sorted(c)` as
/// GWT runs them: a stable top-down merge sort.
///
/// The comparator is called exactly as in elkjs, the same pairs in the same order and always as
/// `compare(earlier, later)`, so a comparator that keeps state between calls (ELK's
/// `ModelOrderPortComparator` caches what it decided) ends in the same state and the same
/// order. Natural ordering (`Collections.sort(list)`) is this with `|a, b| a.compareTo(b)`.
///
/// Runs shorter than 7 are sorted by insertion; longer ones split at the middle, sort both halves
/// and skip the merge when the last element of the left half is not greater than the first of the
/// right half.
pub fn sort<T, R: CompareResult>(v: &mut [T], compare: impl FnMut(&T, &T) -> R) {
    let len = v.len();
    sort_range(v, 0, len, compare);
}

/// `Arrays.sort(array, from, to, c)`: [`sort`] on `v[from..to]`.
pub fn sort_range<T, R: CompareResult>(
    v: &mut [T],
    from: usize,
    to: usize,
    mut compare: impl FnMut(&T, &T) -> R,
) {
    assert!(
        from <= to && to <= v.len(),
        "range {from}..{to} out of bounds for length {}",
        v.len()
    );
    let mut array: Vec<usize> = (0..v.len()).collect();
    // GWT: temp = x.slice(fromIndex, toIndex); mergeSort(temp, x, from, to, -from, comp)
    let mut temp: Vec<usize> = array[from..to].to_vec();
    let mut greater = |a: usize, b: usize| compare(&v[a], &v[b]).is_greater();
    merge_sort(
        &mut temp,
        &mut array,
        from,
        to,
        -(from as isize),
        &mut greater,
    );
    apply_permutation(v, &mut array);
}

/// GWT's `mergeSort(temp, array, low, high, ofs, comp)`: sorts `array[low..high]`, where
/// `temp[low + ofs..high + ofs]` holds a copy of it on entry.
fn merge_sort(
    temp: &mut [usize],
    array: &mut [usize],
    mut low: usize,
    high: usize,
    ofs: isize,
    greater: &mut impl FnMut(usize, usize) -> bool,
) {
    let length = high - low;
    if length < 7 {
        insertion_sort(array, low, high, greater);
        return;
    }
    let mut temp_low = low.wrapping_add_signed(ofs);
    let temp_high = high.wrapping_add_signed(ofs);
    let temp_mid = temp_low + ((temp_high - temp_low) >> 1);
    // Both halves are sorted into temp, with array as their scratch copy.
    merge_sort(array, temp, temp_low, temp_mid, -ofs, greater);
    merge_sort(array, temp, temp_mid, temp_high, -ofs, greater);
    if !greater(temp[temp_mid - 1], temp[temp_mid]) {
        while low < high {
            array[low] = temp[temp_low];
            low += 1;
            temp_low += 1;
        }
        return;
    }
    merge(
        temp, temp_low, temp_mid, temp_high, array, low, high, greater,
    );
}

fn insertion_sort(
    array: &mut [usize],
    low: usize,
    high: usize,
    greater: &mut impl FnMut(usize, usize) -> bool,
) {
    for i in low + 1..high {
        let mut j = i;
        while j > low && greater(array[j - 1], array[j]) {
            array.swap(j, j - 1);
            j -= 1;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn merge(
    src: &[usize],
    mut src_low: usize,
    src_mid: usize,
    src_high: usize,
    dest: &mut [usize],
    mut dest_low: usize,
    dest_high: usize,
    greater: &mut impl FnMut(usize, usize) -> bool,
) {
    let mut top = src_mid;
    while dest_low < dest_high {
        if top >= src_high || (src_low < src_mid && !greater(src[src_low], src[top])) {
            dest[dest_low] = src[src_low];
            src_low += 1;
        } else {
            dest[dest_low] = src[top];
            top += 1;
        }
        dest_low += 1;
    }
}

/// Moves `v[order[k]]` to position `k` for every `k`, following the cycles of the permutation.
fn apply_permutation<T>(v: &mut [T], order: &mut [usize]) {
    for start in 0..order.len() {
        let mut current = start;
        // Each cycle is walked once; positions already placed point at themselves.
        while order[current] != start {
            let next = order[current];
            v.swap(current, next);
            order[current] = current;
            current = next;
        }
        order[current] = current;
    }
}

/// `Arrays.sort(double[])`: GWT sorts with JavaScript's `Array.prototype.sort` and
/// `Double.compare`, a total order (`-0.0 < 0.0`, `NaN` after everything), so the result is the
/// ascending order under `Double.compare`, whatever the algorithm.
pub fn sort_doubles(v: &mut [f64]) {
    sort(v, |a, b| double_compare(*a, *b));
}

/// `Arrays.sort(int[])`: ascending.
pub fn sort_ints(v: &mut [i32]) {
    sort(v, |a, b| a.cmp(b));
}

/// `Double.compare` as GWT compiles it.
fn double_compare(a: f64, b: f64) -> Ordering {
    if a < b {
        return Ordering::Less;
    }
    if a > b {
        return Ordering::Greater;
    }
    if a == b {
        return if a == 0.0 {
            double_compare(1.0 / a, 1.0 / b)
        } else {
            Ordering::Equal
        };
    }
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        _ => Ordering::Less,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_for_every_length_and_permutation_applied() {
        for n in 0..40 {
            let mut v: Vec<(i32, usize)> = (0..n).map(|i| (((i * 7919) % 5) as i32, i)).collect();
            sort(&mut v, |a, b| a.0.cmp(&b.0));
            for w in v.windows(2) {
                assert!(w[0].0 < w[1].0 || (w[0].0 == w[1].0 && w[0].1 < w[1].1));
            }
        }
    }

    #[test]
    fn sorts_a_range_only() {
        let mut v = vec![9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
        sort_range(&mut v, 2, 9, |a: &i32, b: &i32| a.cmp(b));
        assert_eq!(v, [9, 8, 1, 2, 3, 4, 5, 6, 7, 0]);
    }

    #[test]
    fn calls_the_comparator_as_earlier_later() {
        let mut calls = Vec::new();
        let mut v = vec![3, 1, 2];
        sort(&mut v, |a: &i32, b: &i32| {
            calls.push((*a, *b));
            a.cmp(b)
        });
        assert_eq!(v, [1, 2, 3]);
        assert_eq!(calls, [(3, 1), (3, 2), (1, 2)]);
    }

    #[test]
    fn doubles_follow_double_compare() {
        let mut v = vec![f64::NAN, 1.0, 0.0, -0.0, -1.0, f64::INFINITY];
        sort_doubles(&mut v);
        assert_eq!(v[0], -1.0);
        assert!(v[1] == 0.0 && v[1].is_sign_negative());
        assert!(v[2] == 0.0 && v[2].is_sign_positive());
        assert_eq!(&v[3..5], &[1.0, f64::INFINITY]);
        assert!(v[5].is_nan());
    }
}
