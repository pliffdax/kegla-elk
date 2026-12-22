// Copyright 2008 Google Inc. (LinkedHashMap), 2007 Google Inc. (LinkedHashSet).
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
// java.util.LinkedHashMap and LinkedHashSet. Changes: the doubly linked list of entries is a
// vector of slots; access order (the three-argument constructor) is left out, since no reached
// ELK code asks for it.

use super::hash_map::{HashMap, JavaHash};

/// `java.util.LinkedHashMap` in insertion order (GWT's and Java's agree): a new key goes to the
/// end, putting a present key keeps its place, and a removed key put again goes to the end.
#[derive(Clone, Debug)]
pub struct LinkedHashMap<K, V> {
    index: HashMap<K, usize>,
    slots: Vec<Option<(K, V)>>,
    holes: usize,
}

impl<K, V> Default for LinkedHashMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> LinkedHashMap<K, V> {
    /// `new LinkedHashMap<>()`, `Maps.newLinkedHashMap()`.
    pub fn new() -> Self {
        LinkedHashMap {
            index: HashMap::new(),
            slots: Vec::new(),
            holes: 0,
        }
    }

    /// `size()`.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.index.clear();
        self.slots.clear();
        self.holes = 0;
    }

    /// `entrySet()` in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.slots.iter().flatten().map(|(k, v)| (k, v))
    }

    /// `entrySet()` in insertion order, with values to change.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
        self.slots.iter_mut().flatten().map(|(k, v)| (&*k, v))
    }

    /// `keySet()` in insertion order.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(k, _)| k)
    }

    /// `values()` in insertion order.
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    /// `values()` in insertion order, to change.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.iter_mut().map(|(_, v)| v)
    }

    fn compact_if_sparse(&mut self) {
        if self.holes <= 32 || self.holes * 2 <= self.slots.len() {
            return;
        }
        let mut new_slot = vec![usize::MAX; self.slots.len()];
        let mut kept = Vec::with_capacity(self.slots.len() - self.holes);
        for (old, entry) in self.slots.drain(..).enumerate() {
            if let Some(entry) = entry {
                new_slot[old] = kept.len();
                kept.push(Some(entry));
            }
        }
        for slot in self.index.values_mut() {
            // A ghost (see `retain`) keeps pointing nowhere.
            *slot = new_slot.get(*slot).copied().unwrap_or(GHOST);
        }
        self.slots = kept;
        self.holes = 0;
    }
}

/// The slot of an index entry whose list entry is gone: GWT's iterator unlinks an entry before it
/// removes the key from the map, and a key that is not equal to itself (a `Double` NaN) stays in
/// the map, still counted by `size()`, never found and never iterated.
const GHOST: usize = usize::MAX;

impl<K: JavaHash + Clone, V> LinkedHashMap<K, V> {
    /// `get(key)`.
    pub fn get(&self, key: &K) -> Option<&V> {
        let slot = *self.index.get(key)?;
        self.slots[slot].as_ref().map(|(_, v)| v)
    }

    /// `get(key)`, to change the value in place.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let slot = *self.index.get(key)?;
        self.slots[slot].as_mut().map(|(_, v)| v)
    }

    /// `containsKey(key)`.
    pub fn contains_key(&self, key: &K) -> bool {
        self.index.contains_key(key)
    }

    /// `put(key, value)`: returns the previous value; a present key keeps its place.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some(slot) = self.get_mut(&key) {
            return Some(std::mem::replace(slot, value));
        }
        self.insert_new(key, value);
        None
    }

    /// `computeIfAbsent(key, k -> make())`: the value of `key`, put at the end first if absent.
    pub fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
        let slot = match self.index.get(&key) {
            Some(&slot) => slot,
            None => self.insert_new(key, make()),
        };
        &mut self.slots[slot].as_mut().expect("indexed slot").1
    }

    fn insert_new(&mut self, key: K, value: V) -> usize {
        let slot = self.slots.len();
        self.index.insert(key.clone(), slot);
        self.slots.push(Some((key, value)));
        slot
    }

    /// `remove(key)`: returns the value.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let slot = self.index.remove(key)?;
        let (_, value) = self.slots[slot].take().expect("indexed slot");
        self.holes += 1;
        self.compact_if_sparse();
        Some(value)
    }

    /// Removing through the iterator (`Iterator.remove`, `removeIf`): keeps the entries for which
    /// `keep` returns true, visiting them in insertion order. As in GWT, a removed entry leaves
    /// the order first and the map second; a NaN key, which the map cannot find, stays counted
    /// by [`len`](Self::len) without being iterated.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &mut V) -> bool) {
        for slot in 0..self.slots.len() {
            let Some((k, v)) = &mut self.slots[slot] else {
                continue;
            };
            if !keep(k, v) {
                let (k, _) = self.slots[slot].take().expect("checked");
                self.holes += 1;
                // GWT: map.remove(last.getKey()), which finds nothing for a NaN key.
                self.index.remove(&k);
            }
        }
        self.compact_if_sparse();
    }
}

impl<K: JavaHash + Clone, V> FromIterator<(K, V)> for LinkedHashMap<K, V> {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        let mut map = LinkedHashMap::new();
        map.extend(iter);
        map
    }
}

impl<K: JavaHash + Clone, V> Extend<(K, V)> for LinkedHashMap<K, V> {
    /// `putAll`, in the iteration order of the source.
    fn extend<T: IntoIterator<Item = (K, V)>>(&mut self, iter: T) {
        for (k, v) in iter {
            self.insert(k, v);
        }
    }
}

/// `java.util.LinkedHashSet` in insertion order.
#[derive(Clone, Debug)]
pub struct LinkedHashSet<T> {
    map: LinkedHashMap<T, ()>,
}

impl<T> Default for LinkedHashSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> LinkedHashSet<T> {
    /// `new LinkedHashSet<>()`, `Sets.newLinkedHashSet()`.
    pub fn new() -> Self {
        LinkedHashSet {
            map: LinkedHashMap::new(),
        }
    }

    /// `size()`.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// `iterator()` in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.map.keys()
    }
}

impl<T: JavaHash + Clone> LinkedHashSet<T> {
    /// `add(value)`: true when the value was not present; a present value keeps its place.
    pub fn insert(&mut self, value: T) -> bool {
        if self.map.contains_key(&value) {
            return false;
        }
        self.map.insert_new(value, ());
        true
    }

    /// `contains(value)`.
    pub fn contains(&self, value: &T) -> bool {
        self.map.contains_key(value)
    }

    /// `remove(value)`: true when the value was present.
    pub fn remove(&mut self, value: &T) -> bool {
        self.map.remove(value).is_some()
    }

    /// `removeIf(e -> !keep(e))`, `Iterator.remove`.
    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        self.map.retain(|k, _| keep(k));
    }
}

impl<T: JavaHash + Clone> FromIterator<T> for LinkedHashSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut set = LinkedHashSet::new();
        set.extend(iter);
        set
    }
}

impl<T: JavaHash + Clone> Extend<T> for LinkedHashSet<T> {
    /// `addAll`, in the iteration order of the source.
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for v in iter {
            self.insert(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insertion_order_with_removal_and_reinsertion() {
        let mut map = LinkedHashMap::new();
        for k in [5, 1, 9, 1, 3] {
            map.insert(k, k * 10);
        }
        assert_eq!(map.keys().copied().collect::<Vec<_>>(), [5, 1, 9, 3]);
        map.remove(&5);
        map.insert(5, 0);
        assert_eq!(map.keys().copied().collect::<Vec<_>>(), [1, 9, 3, 5]);
        for k in 100..200 {
            map.insert(k, 0);
        }
        map.retain(|k, _| *k < 150);
        assert_eq!(map.len(), 54);
        assert_eq!(map.get(&149), Some(&0));
        assert_eq!(map.keys().last(), Some(&149));
    }
}
