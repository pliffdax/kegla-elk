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
// Translated to Rust and modified by the Kegla authors, 2026, from GWT 2.11.0's
// javaemul.internal.HashCodes (getIdentityHashCode, getObjectIdentityHashCode), as compiled into
// elkjs 0.11.1's elk-worker.js. Changes: the global counter is one per layout instead of one per
// JavaScript realm.

use std::cell::Cell;
use std::rc::Rc;

/// GWT's `nextHash`: the counter `Object.hashCode()` draws from, one value per object at its first
/// `hashCode()` call (`o.$H || (o.$H = ++nextHash)`).
///
/// elkjs keeps one counter for the life of its JavaScript realm, so the values an object gets
/// depend on everything hashed before, in earlier layouts too, and on the process-wide enum
/// constants (layout processor factories, option enums) hashed the first time a realm uses them.
/// The port keeps one counter per layout and counts the objects of that layout (the input's
/// JSON objects, the ELK graph's and the layered graph's elements) in the order of their first
/// `hashCode()` calls in the ported code. A GWT hash container files every identity-hashed key
/// in a chain of its own and iterates chains in the order they first got an entry, so iteration
/// orders depend on that order and not on the values.
#[derive(Clone, Debug, Default)]
pub struct IdentityHashCounter {
    next: Rc<Cell<i32>>,
}

impl IdentityHashCounter {
    pub fn new() -> Self {
        Self::default()
    }

    /// The number of objects hashed so far.
    pub fn count(&self) -> i32 {
        self.next.get()
    }
}

/// A key of a GWT hash container whose class inherits `Object.hashCode()` and `equals()`: the
/// object (here its index) with the `$H` its `hashCode()` call returned. Build it where Java
/// hashes the object, so that the counter advances in Java's order.
#[derive(Clone, Copy, Debug)]
pub struct IdentityKey<T> {
    pub hash: i32,
    pub object: T,
}

impl<T> IdentityKey<T> {
    pub fn new(hash: i32, object: T) -> Self {
        IdentityKey { hash, object }
    }
}

impl<T: PartialEq> crate::java::util::JavaHash for IdentityKey<T> {
    fn hash_key(&self) -> crate::java::util::HashKey<'_> {
        crate::java::util::HashKey::Identity(self.hash as u64)
    }
    /// `Object.equals()`: the same object.
    fn java_equals(&self, other: &Self) -> bool {
        self.object == other.object
    }
}

/// An object's `$H`: 0 until its first `hashCode()` call.
#[derive(Clone, Debug, Default)]
pub struct IdentityHash(Cell<i32>);

impl IdentityHash {
    /// `Object.hashCode()`: the object's value, drawn from `counter` on the first call.
    pub fn get(&self, counter: &IdentityHashCounter) -> i32 {
        if self.0.get() == 0 {
            let next = counter.next.get() + 1;
            counter.next.set(next);
            self.0.set(next);
        }
        self.0.get()
    }

    /// The value, if `hashCode()` was called (`$H` in elkjs's output).
    pub fn peek(&self) -> Option<i32> {
        match self.0.get() {
            0 => None,
            h => Some(h),
        }
    }
}
