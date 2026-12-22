// Copyright (c) 2016 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p3order/counting/
// BinaryIndexedTree.java. Changes: the tree behaves as elkjs's compiled code does where Java
// would throw ArrayIndexOutOfBoundsException (docs/evidence/flow/elk-oob, section 5, S1): GWT
// emits no bounds checks, so an index past `numsPerIndex` reads `undefined` and a write there
// adds an element to the JavaScript array. `size` and `rank` are therefore JavaScript numbers
// (`f64`), and the elements written past `numsPerIndex` are kept in `outside` (absent means
// `undefined`; it is never iterated, so its order is not observable). A negative index, which
// elkjs never returns from, panics.

use std::collections::BTreeMap;

/// `BinaryIndexedTree`: a Fenwick tree counting how many elements were added per index.
#[derive(Debug, Clone)]
pub struct BinaryIndexedTree {
    binary_sums: Vec<i32>,
    nums_per_index: Vec<i32>,
    /// `numsPerIndex[i]` for `i >= maxNum`, once written (a JavaScript array grows on a write
    /// past its end): `NaN` after `++` of `undefined`, 0 after `removeAll`.
    outside: BTreeMap<i32, f64>,
    size: f64,
    max_num: i32,
}

impl BinaryIndexedTree {
    /// `new BinaryIndexedTree(maxNum)`.
    pub fn new(max_num: usize) -> Self {
        BinaryIndexedTree {
            binary_sums: vec![0; max_num + 1],
            nums_per_index: vec![0; max_num],
            outside: BTreeMap::new(),
            size: 0.0,
            max_num: max_num as i32,
        }
    }

    /// `add(index)`: increments the count at `index`.
    pub fn add(&mut self, index: i32) {
        assert!(
            index >= 0,
            "BinaryIndexedTree.add({index}): elkjs does not terminate here"
        );
        self.size += 1.0;
        if index < self.max_num {
            self.nums_per_index[index as usize] += 1;
        } else {
            // `++undefined` is NaN; `++` of a number written here before adds one.
            let value = match self.outside.get(&index) {
                Some(&old) => old + 1.0,
                None => f64::NAN,
            };
            self.outside.insert(index, value);
        }
        let mut i = index + 1;
        while i < self.max_num + 1 {
            self.binary_sums[i as usize] += 1;
            i += i & -i;
        }
    }

    /// `rank(index)`: the sum of the counts below `index`. An index past the tree reads
    /// `undefined` from `binarySums`, which makes the sum `NaN`.
    pub fn rank(&self, index: i32) -> f64 {
        let mut i = index;
        let mut sum = 0.0;
        while i > 0 {
            sum += if i <= self.max_num {
                self.binary_sums[i as usize] as f64
            } else {
                f64::NAN
            };
            i -= i & -i;
        }
        sum
    }

    /// `size()`.
    pub fn size(&self) -> f64 {
        self.size
    }

    /// `removeAll(index)`: removes every element at `index`.
    pub fn remove_all(&mut self, index: i32) {
        assert!(
            index >= 0,
            "BinaryIndexedTree.removeAll({index}): elkjs does not terminate here"
        );
        if index < self.max_num {
            let num_entries = self.nums_per_index[index as usize];
            if num_entries == 0 {
                return;
            }
            self.nums_per_index[index as usize] = 0;
            self.size -= num_entries as f64;
            let mut i = index + 1;
            while i < self.max_num + 1 {
                self.binary_sums[i as usize] -= num_entries;
                i += i & -i;
            }
        } else {
            // `undefined == 0` and `NaN == 0` are false.
            let num_entries = self.outside.get(&index).copied().unwrap_or(f64::NAN);
            if num_entries == 0.0 {
                return;
            }
            self.outside.insert(index, 0.0);
            self.size -= num_entries;
            // index + 1 is not below binarySums.length: the loop does not run
        }
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.binary_sums = vec![0; self.max_num as usize + 1];
        self.nums_per_index = vec![0; self.max_num as usize];
        self.outside = BTreeMap::new();
        self.size = 0.0;
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.size == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::BinaryIndexedTree;

    #[test]
    fn counts_inside_the_tree() {
        let mut t = BinaryIndexedTree::new(5);
        t.add(1);
        t.add(3);
        t.add(3);
        assert_eq!(t.size(), 3.0);
        assert_eq!(t.rank(0), 0.0);
        assert_eq!(t.rank(2), 1.0);
        assert_eq!(t.rank(4), 3.0);
        t.remove_all(3);
        assert_eq!(t.size(), 1.0);
        assert_eq!(t.rank(5), 1.0);
        t.clear();
        assert!(t.is_empty());
    }

    /// elk-oob section 5, S1: what elkjs's compiled tree does past `numsPerIndex`.
    #[test]
    fn behaves_as_elkjs_past_the_tree() {
        let mut t = BinaryIndexedTree::new(3);
        // A rank past `binarySums` reads undefined: NaN.
        assert!(t.rank(4).is_nan());
        // At the tree's end the rank is in range; the add counts in size only.
        t.add(3);
        assert_eq!(t.size(), 1.0);
        assert_eq!(t.rank(3), 0.0);
        // `++undefined` stores NaN; removeAll of NaN makes size NaN (NaN == 0 is false).
        t.remove_all(3);
        assert!(t.size().is_nan());
        assert!(!t.is_empty());
        t.clear();
        // removeAll where nothing was written: undefined, size NaN, 0 stored.
        t.remove_all(7);
        assert!(t.size().is_nan());
        t.clear();
        t.remove_all(7);
        t.clear();
        // After removeAll stored 0, `++` gives 1, and removeAll subtracts it.
        let mut t = BinaryIndexedTree::new(3);
        t.add(1);
        t.remove_all(9); // size NaN, outside[9] = 0
        assert!(t.size().is_nan());
        let mut t = BinaryIndexedTree::new(3);
        t.outside.insert(9, 0.0);
        t.remove_all(9); // 0: returns without a change
        assert_eq!(t.size(), 0.0);
        t.add(9); // 0 + 1
        assert_eq!(t.size(), 1.0);
        t.remove_all(9);
        assert_eq!(t.size(), 0.0);
        // clear drops what was written outside
        t.add(9);
        t.clear();
        t.add(9);
        assert_eq!(t.outside.get(&9).copied().map(f64::is_nan), Some(true));
    }

    #[test]
    #[should_panic(expected = "elkjs does not terminate here")]
    fn a_negative_index_panics() {
        BinaryIndexedTree::new(2).add(-1);
    }
}
