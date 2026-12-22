// Copyright (c) 2010, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/math/KVectorChain.java.
// Changes: a vector of KVector values instead of a LinkedList of KVector objects (no point is
// shared between two chains in the ported code); only the methods the ported code calls.

use super::kvector::KVector;

/// A polyline: a list of points, as `LinkedList<KVector>`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KVectorChain {
    pub points: Vec<KVector>,
}

impl KVectorChain {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// `add(v)` / `addLast(v)`.
    pub fn add_last(&mut self, v: KVector) {
        self.points.push(v);
    }

    /// `addFirst(v)`.
    pub fn add_first(&mut self, v: KVector) {
        self.points.insert(0, v);
    }

    /// `getFirst()`.
    pub fn first(&self) -> Option<KVector> {
        self.points.first().copied()
    }

    /// `getLast()`.
    pub fn last(&self) -> Option<KVector> {
        self.points.last().copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = &KVector> {
        self.points.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut KVector> {
        self.points.iter_mut()
    }

    /// `offset(offset)`: adds `offset` to every point.
    pub fn offset(&mut self, offset: KVector) -> &mut Self {
        for v in &mut self.points {
            v.add(offset);
        }
        self
    }

    /// `offset(dx, dy)`.
    pub fn offset_xy(&mut self, dx: f64, dy: f64) -> &mut Self {
        for v in &mut self.points {
            v.add_xy(dx, dy);
        }
        self
    }

    /// `KVectorChain.reverse(chain)`: a new chain with the points in reverse order.
    pub fn reverse(chain: &KVectorChain) -> KVectorChain {
        let mut result = KVectorChain::new();
        for v in &chain.points {
            result.points.insert(0, *v);
        }
        result
    }
}
