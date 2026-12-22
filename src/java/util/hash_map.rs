// Copyright 2008 Google Inc. (AbstractHashMap, HashMap), 2007 Google Inc. (HashSet),
// 2014 Google Inc. (InternalHashCodeMap, InternalStringMap).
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
// java.util.HashMap and HashSet (AbstractHashMap.java, InternalHashCodeMap.java,
// InternalStringMap.java, HashSet.java in user/super/com/google/gwt/emul/java/util). Changes: the
// JavaScript Map that keeps the order of chains is a vector of slots with an ordered index;
// hash codes of the key types come from the JavaHash trait instead of Object.hashCode; the
// concurrent-modification checks are left out.

use std::collections::BTreeMap;

/// Where GWT files a key: in the string map, or in the chain of its hash code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashKey<'a> {
    /// A `java.lang.String` key: kept in GWT's string map, keyed by its text, which iterates
    /// before every other key.
    Str(&'a str),
    /// Any other key with a `hashCode()` of its own (Integer, Long, Double, Boolean, Character,
    /// ELK's `Pair`, `KVector` and the like): kept in the chain of that hash code.
    Code(i32),
    /// A key that inherits `Object.hashCode()`: GWT gives each object a counter value on its first
    /// `hashCode()` call (the `$H` of the recorded output), so no two such keys share a chain.
    /// The value must be unique among all keys that can meet in one map; it never shares a chain
    /// with a [`HashKey::Code`] key, which is right as long as one map never holds both kinds
    /// (true of every reached ELK map, whose keys are of one class).
    Identity(u64),
}

/// `hashCode()` and `equals()` of a key type, as GWT computes them.
pub trait JavaHash {
    /// The key's place in a GWT hash container.
    fn hash_key(&self) -> HashKey<'_>;
    /// `equals()`, consulted only between keys of one chain ([`HashKey::Code`] or
    /// [`HashKey::Identity`]); string keys are equal when their texts are.
    fn java_equals(&self, other: &Self) -> bool;
}

impl JavaHash for String {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Str(self)
    }
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

impl JavaHash for &str {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Str(self)
    }
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

impl JavaHash for std::rc::Rc<str> {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Str(self)
    }
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

/// `Integer`: the value.
impl JavaHash for i32 {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Code(*self)
    }
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

/// `Long`: `(int) (value ^ (value >>> 32))`.
impl JavaHash for i64 {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Code((*self ^ ((*self as u64) >> 32) as i64) as i32)
    }
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

/// `Double` in GWT is a JavaScript number: `hashCode()` is `(int) value` (truncated, saturated,
/// `NaN` is 0), not Java's bit pattern, and `equals()` is `===`, so `0.0` equals `-0.0` and
/// `NaN` equals nothing, not even itself.
impl JavaHash for f64 {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Code(*self as i32)
    }
    #[allow(clippy::float_cmp)]
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

/// `Boolean`: 1231 for true, 1237 for false.
impl JavaHash for bool {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Code(if *self { 1231 } else { 1237 })
    }
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

/// `Character`: the UTF-16 code unit.
impl JavaHash for u16 {
    fn hash_key(&self) -> HashKey<'_> {
        HashKey::Code(i32::from(*self))
    }
    fn java_equals(&self, other: &Self) -> bool {
        self == other
    }
}

/// The index key of a chain in the hash-code map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ChainKey {
    Code(i32),
    Identity(u64),
}

/// An insertion-ordered sequence of chains, as GWT keeps them in a JavaScript `Map`: a new chain
/// goes to the end, a chain that becomes empty is deleted, and a chain created again for the same
/// key goes to the end once more.
#[derive(Clone, Debug)]
struct Chains<I: Ord, K, V> {
    slots: Vec<Option<Vec<(K, V)>>>,
    index: BTreeMap<I, usize>,
    holes: usize,
}

impl<I: Ord, K, V> Chains<I, K, V> {
    fn new() -> Self {
        Chains {
            slots: Vec::new(),
            index: BTreeMap::new(),
            holes: 0,
        }
    }

    fn chain<Q>(&self, key: &Q) -> Option<&Vec<(K, V)>>
    where
        I: std::borrow::Borrow<Q>,
        Q: Ord + ?Sized,
    {
        let slot = *self.index.get(key)?;
        self.slots[slot].as_ref()
    }

    fn chain_mut<Q>(&mut self, key: &Q) -> Option<&mut Vec<(K, V)>>
    where
        I: std::borrow::Borrow<Q>,
        Q: Ord + ?Sized,
    {
        let slot = *self.index.get(key)?;
        self.slots[slot].as_mut()
    }

    /// Appends a new chain holding one entry; the key must not have a chain.
    fn push(&mut self, index_key: I, entry: (K, V)) -> &mut V {
        let slot = self.slots.len();
        self.slots.push(Some(vec![entry]));
        self.index.insert(index_key, slot);
        &mut self.slots[slot].as_mut().expect("just pushed")[0].1
    }

    /// Deletes the chain of `key`, which must be empty.
    fn delete<Q>(&mut self, key: &Q)
    where
        I: std::borrow::Borrow<Q>,
        Q: Ord + ?Sized,
    {
        if let Some(slot) = self.index.remove(key) {
            self.slots[slot] = None;
            self.holes += 1;
            self.compact_if_sparse();
        }
    }

    fn compact_if_sparse(&mut self) {
        if self.holes <= 32 || self.holes * 2 <= self.slots.len() {
            return;
        }
        let mut new_slot = vec![usize::MAX; self.slots.len()];
        let mut kept = Vec::with_capacity(self.slots.len() - self.holes);
        for (old, chain) in self.slots.drain(..).enumerate() {
            if let Some(chain) = chain {
                new_slot[old] = kept.len();
                kept.push(Some(chain));
            }
        }
        for slot in self.index.values_mut() {
            *slot = new_slot[*slot];
        }
        self.slots = kept;
        self.holes = 0;
    }

    /// GWT's entry-set iterator with `Iterator.remove()`: visits the chains in order and, within
    /// a chain, the entries by index. `next()` looks ahead at once: after the last entry of a
    /// chain the iterator has already moved to the next chain. Removing calls
    /// `remove(entry.getKey())`, which takes out the first entry of the chain equal to that key,
    /// and steps the index back by one unless the iterator has moved on. For a key that is not
    /// equal to itself (a `Double` NaN) nothing is removed, so an entry that is not the last of
    /// its chain is visited again; that is how elkjs behaves. Deletes the chains left empty;
    /// returns the number of entries removed.
    fn retain(&mut self, keep: &mut impl FnMut(&K, &mut V) -> bool) -> usize
    where
        K: JavaHash,
    {
        let mut removed = 0;
        let mut emptied = vec![false; self.slots.len()];
        for (slot, chain) in self.slots.iter_mut().enumerate() {
            let Some(entries) = chain else { continue };
            let mut item = 0;
            while item < entries.len() {
                item += 1;
                let moved_on = item >= entries.len();
                let (k, v) = &mut entries[item - 1];
                if !keep(k, v) {
                    let current = &entries[item - 1].0;
                    if let Some(position) = entries
                        .iter()
                        .position(|(other, _)| current.java_equals(other))
                    {
                        entries.remove(position);
                        removed += 1;
                    }
                    if moved_on {
                        break;
                    }
                    item -= 1;
                }
            }
            if entries.is_empty() {
                emptied[slot] = true;
                *chain = None;
                self.holes += 1;
            }
        }
        self.index.retain(|_, slot| !emptied[*slot]);
        self.compact_if_sparse();
        removed
    }

    fn entries(&self) -> impl Iterator<Item = &(K, V)> {
        self.slots.iter().flatten().flatten()
    }

    fn entries_mut(&mut self) -> impl Iterator<Item = &mut (K, V)> {
        self.slots.iter_mut().flatten().flatten()
    }

    fn clear(&mut self) {
        self.slots.clear();
        self.index.clear();
        self.holes = 0;
    }
}

/// `java.util.HashMap` as GWT emulates it.
///
/// Iteration order (of `entrySet()`, `keySet()`, `values()`, and so of every ported loop over
/// them): first every string key in the order it was first put since it was last removed, then
/// the other keys chain by chain, each chain in the order its hash code first got an entry since
/// the chain last became empty, and within a chain in insertion order. Putting a key that is
/// already present changes its value and keeps its place.
#[derive(Clone, Debug)]
pub struct HashMap<K, V> {
    strings: Chains<Box<str>, K, V>,
    codes: Chains<ChainKey, K, V>,
    len: usize,
}

impl<K, V> Default for HashMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> HashMap<K, V> {
    /// `new HashMap<>()`, `Maps.newHashMap()`.
    pub fn new() -> Self {
        HashMap {
            strings: Chains::new(),
            codes: Chains::new(),
            len: 0,
        }
    }

    /// `size()`.
    pub fn len(&self) -> usize {
        self.len
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.strings.clear();
        self.codes.clear();
        self.len = 0;
    }

    /// `entrySet()` in GWT's order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.strings
            .entries()
            .chain(self.codes.entries())
            .map(|(k, v)| (k, v))
    }

    /// `entrySet()` in GWT's order, with values to change (`entry.setValue`).
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
        self.strings
            .entries_mut()
            .chain(self.codes.entries_mut())
            .map(|(k, v)| (&*k, v))
    }

    /// `keySet()` in GWT's order.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(k, _)| k)
    }

    /// `values()` in GWT's order.
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    /// `values()` in GWT's order, to change.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.iter_mut().map(|(_, v)| v)
    }
}

impl<K: JavaHash, V> HashMap<K, V> {
    /// `get(key)`.
    pub fn get(&self, key: &K) -> Option<&V> {
        match key.hash_key() {
            HashKey::Str(s) => self.strings.chain(s).map(|chain| &chain[0].1),
            HashKey::Code(c) => find(self.codes.chain(&ChainKey::Code(c))?, key),
            HashKey::Identity(i) => find(self.codes.chain(&ChainKey::Identity(i))?, key),
        }
    }

    /// `get(key)`, to change the value in place.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let chain = match key.hash_key() {
            HashKey::Str(s) => return self.strings.chain_mut(s).map(|chain| &mut chain[0].1),
            HashKey::Code(c) => self.codes.chain_mut(&ChainKey::Code(c))?,
            HashKey::Identity(i) => self.codes.chain_mut(&ChainKey::Identity(i))?,
        };
        chain
            .iter_mut()
            .find(|(k, _)| k.java_equals(key))
            .map(|(_, v)| v)
    }

    /// `containsKey(key)`.
    pub fn contains_key(&self, key: &K) -> bool {
        self.get(key).is_some()
    }

    /// `put(key, value)`: returns the previous value. A present key keeps its place and its
    /// original key object; a new key goes to the end of its chain, or opens a chain at the end.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some(slot) = self.get_mut(&key) {
            return Some(std::mem::replace(slot, value));
        }
        self.insert_new(key, value);
        None
    }

    /// `computeIfAbsent(key, k -> make())`, and the `get`/`put` pair ELK writes for it: the value
    /// of `key`, put first if absent.
    pub fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
        if self.contains_key(&key) {
            return self.get_mut(&key).expect("present");
        }
        self.insert_new(key, make())
    }

    fn insert_new(&mut self, key: K, value: V) -> &mut V {
        self.len += 1;
        match key.hash_key() {
            HashKey::Str(s) => {
                let index_key: Box<str> = s.into();
                self.strings.push(index_key, (key, value))
            }
            HashKey::Code(c) => push_to_chain(&mut self.codes, ChainKey::Code(c), key, value),
            HashKey::Identity(i) => {
                push_to_chain(&mut self.codes, ChainKey::Identity(i), key, value)
            }
        }
    }

    /// `remove(key)`: returns the value. An entry leaves its chain; a chain left empty is deleted,
    /// so a later put of the same hash code opens a new chain at the end.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.remove_entry(key).map(|(_, v)| v)
    }

    /// `remove(key)`, returning the stored key as well.
    pub fn remove_entry(&mut self, key: &K) -> Option<(K, V)> {
        let removed = match key.hash_key() {
            HashKey::Str(s) => {
                let chain = self.strings.chain_mut(s)?;
                let entry = chain.pop();
                self.strings.delete(s);
                entry
            }
            HashKey::Code(c) => remove_from_chain(&mut self.codes, &ChainKey::Code(c), key),
            HashKey::Identity(i) => remove_from_chain(&mut self.codes, &ChainKey::Identity(i), key),
        };
        if removed.is_some() {
            self.len -= 1;
        }
        removed
    }

    /// Removing entries through the iterator of `entrySet()` (`Iterator.remove`, `removeIf`):
    /// keeps the entries for which `keep` returns true, visiting them in GWT's order.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &mut V) -> bool) {
        self.len -= self.strings.retain(&mut keep);
        self.len -= self.codes.retain(&mut keep);
    }
}

fn find<'a, K: JavaHash, V>(chain: &'a [(K, V)], key: &K) -> Option<&'a V> {
    chain
        .iter()
        .find(|(k, _)| k.java_equals(key))
        .map(|(_, v)| v)
}

fn push_to_chain<K, V>(
    chains: &mut Chains<ChainKey, K, V>,
    chain_key: ChainKey,
    key: K,
    value: V,
) -> &mut V {
    if chains.index.contains_key(&chain_key) {
        let chain = chains.chain_mut(&chain_key).expect("indexed chain");
        chain.push((key, value));
        &mut chain.last_mut().expect("just pushed").1
    } else {
        chains.push(chain_key, (key, value))
    }
}

fn remove_from_chain<K: JavaHash, V>(
    chains: &mut Chains<ChainKey, K, V>,
    chain_key: &ChainKey,
    key: &K,
) -> Option<(K, V)> {
    let chain = chains.chain_mut(chain_key)?;
    let position = chain.iter().position(|(k, _)| k.java_equals(key))?;
    // GWT splices the entry out of its chain (ArrayHelper.removeFrom) and deletes a chain of one.
    let entry = chain.remove(position);
    if chain.is_empty() {
        chains.delete(chain_key);
    }
    Some(entry)
}

impl<K: JavaHash, V> FromIterator<(K, V)> for HashMap<K, V> {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        let mut map = HashMap::new();
        map.extend(iter);
        map
    }
}

impl<K: JavaHash, V> Extend<(K, V)> for HashMap<K, V> {
    /// `putAll`, in the iteration order of the source.
    fn extend<T: IntoIterator<Item = (K, V)>>(&mut self, iter: T) {
        for (k, v) in iter {
            self.insert(k, v);
        }
    }
}

/// `java.util.HashSet` as GWT emulates it: a [`HashMap`] from the element to nothing, with the
/// same iteration order.
#[derive(Clone, Debug)]
pub struct HashSet<T> {
    map: HashMap<T, ()>,
}

impl<T> Default for HashSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> HashSet<T> {
    /// `new HashSet<>()`, `Sets.newHashSet()`.
    pub fn new() -> Self {
        HashSet {
            map: HashMap::new(),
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

    /// `iterator()` in GWT's order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.map.keys()
    }
}

impl<T: JavaHash> HashSet<T> {
    /// `add(value)`: true when the value was not present. A present value keeps its place and
    /// its original object.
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

impl<T: JavaHash> FromIterator<T> for HashSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut set = HashSet::new();
        set.extend(iter);
        set
    }
}

impl<T: JavaHash> Extend<T> for HashSet<T> {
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

    #[derive(Clone, Debug)]
    struct Collide(i32, &'static str);

    impl JavaHash for Collide {
        fn hash_key(&self) -> HashKey<'_> {
            HashKey::Code(self.0)
        }
        fn java_equals(&self, other: &Self) -> bool {
            self.1 == other.1
        }
    }

    fn names(map: &HashMap<Collide, i32>) -> Vec<&'static str> {
        map.keys().map(|k| k.1).collect()
    }

    #[test]
    fn chains_keep_the_place_of_their_first_key() {
        let mut map = HashMap::new();
        map.insert(Collide(1, "a"), 0);
        map.insert(Collide(2, "b"), 0);
        map.insert(Collide(1, "c"), 0);
        assert_eq!(names(&map), ["a", "c", "b"]);
        // Removing the head of a chain of two keeps the chain where it is.
        map.remove(&Collide(1, "a"));
        map.insert(Collide(1, "a"), 0);
        assert_eq!(names(&map), ["c", "a", "b"]);
        // Emptying a chain deletes it; the next key with that code opens a chain at the end.
        map.remove(&Collide(1, "c"));
        map.remove(&Collide(1, "a"));
        map.insert(Collide(1, "d"), 0);
        assert_eq!(names(&map), ["b", "d"]);
    }

    #[test]
    fn strings_come_first_and_replacing_keeps_the_place() {
        let mut map: HashMap<String, i32> = HashMap::new();
        map.insert("b".into(), 1);
        map.insert("a".into(), 2);
        assert_eq!(map.insert("b".into(), 3), Some(1));
        let order: Vec<_> = map.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        assert_eq!(order, [("b", 3), ("a", 2)]);
        map.remove(&"b".to_string());
        map.insert("b".into(), 4);
        let order: Vec<_> = map.keys().map(String::as_str).collect();
        assert_eq!(order, ["a", "b"]);
    }

    #[test]
    fn doubles_hash_by_truncation_and_compare_with_triple_equals() {
        let mut set = HashSet::new();
        assert!(set.insert(1.75));
        assert!(set.insert(2.0));
        assert!(set.insert(1.25)); // same chain as 1.75
        assert!(set.insert(0.0));
        assert!(!set.insert(-0.0)); // 0.0 === -0.0
        assert!(set.insert(f64::NAN));
        assert!(set.insert(f64::NAN)); // NaN !== NaN
        let order: Vec<f64> = set.iter().copied().collect();
        assert_eq!(&order[..4], &[1.75, 1.25, 2.0, 0.0]);
        assert_eq!(set.len(), 6);
    }

    #[test]
    fn compaction_keeps_the_order() {
        let mut map = HashMap::new();
        for i in 0..1000 {
            map.insert(i, i);
        }
        for i in (0..1000).filter(|i| i % 3 != 0) {
            map.remove(&i);
        }
        for i in 1000..1010 {
            map.insert(i, i);
        }
        let keys: Vec<i32> = map.keys().copied().collect();
        let expected: Vec<i32> = (0..1000).filter(|i| i % 3 == 0).chain(1000..1010).collect();
        assert_eq!(keys, expected);
        assert_eq!(map.len(), expected.len());
        for k in &expected {
            assert_eq!(map.get(k), Some(k));
        }
    }

    #[test]
    fn retain_removes_in_place() {
        let mut map: HashMap<i32, i32> = (0..100).map(|i| (i % 10, i)).collect();
        map.retain(|k, _| k % 2 == 0);
        assert_eq!(map.keys().copied().collect::<Vec<_>>(), [0, 2, 4, 6, 8]);
        map.insert(1, 0);
        assert_eq!(map.keys().copied().collect::<Vec<_>>(), [0, 2, 4, 6, 8, 1]);
    }
}
