// Copyright (c) 2010, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/math/KVector.java. Changes:
// a Copy value type, so `new KVector(v)` and `clone()` are plain copies; only the methods the
// ported code calls; parse, toString, the angle and random methods are left out; hashCode and
// equals are JavaHash, for GWT's hash containers.

/// A two-dimensional vector or point. Methods that return `this` in Java return `&mut Self`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KVector {
    pub x: f64,
    pub y: f64,
}

impl KVector {
    /// `new KVector(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        KVector { x, y }
    }

    /// `reset()`: both coordinates 0.
    pub fn reset(&mut self) -> &mut Self {
        self.x = 0.0;
        self.y = 0.0;
        self
    }

    /// `set(other)`.
    pub fn set(&mut self, other: KVector) -> &mut Self {
        self.x = other.x;
        self.y = other.y;
        self
    }

    /// `add(v)`.
    pub fn add(&mut self, v: KVector) -> &mut Self {
        self.x += v.x;
        self.y += v.y;
        self
    }

    /// `add(dx, dy)`.
    pub fn add_xy(&mut self, dx: f64, dy: f64) -> &mut Self {
        self.x += dx;
        self.y += dy;
        self
    }

    /// `KVector.sum(vs...)`: starts at (0, 0) and adds each vector in turn.
    pub fn sum(vs: &[KVector]) -> KVector {
        let mut sum = KVector::new(0.0, 0.0);
        for v in vs {
            sum.x += v.x;
            sum.y += v.y;
        }
        sum
    }

    /// `sub(v)`.
    pub fn sub(&mut self, v: KVector) -> &mut Self {
        self.x -= v.x;
        self.y -= v.y;
        self
    }

    /// `sub(dx, dy)`.
    pub fn sub_xy(&mut self, dx: f64, dy: f64) -> &mut Self {
        self.x -= dx;
        self.y -= dy;
        self
    }

    /// `KVector.diff(v1, v2)`: a new vector `v1 - v2`.
    pub fn diff(v1: KVector, v2: KVector) -> KVector {
        KVector::new(v1.x - v2.x, v1.y - v2.y)
    }

    /// `scale(scale)`.
    pub fn scale(&mut self, scale: f64) -> &mut Self {
        self.x *= scale;
        self.y *= scale;
        self
    }

    /// `scale(scalex, scaley)`.
    pub fn scale_xy(&mut self, scalex: f64, scaley: f64) -> &mut Self {
        self.x *= scalex;
        self.y *= scaley;
        self
    }

    /// `bound(lowx, lowy, highx, highy)`. Java throws `IllegalArgumentException` when a high bound
    /// is below its low bound; that is returned as `Err`.
    pub fn bound(
        &mut self,
        lowx: f64,
        lowy: f64,
        highx: f64,
        highy: f64,
    ) -> Result<&mut Self, String> {
        if highx < lowx || highy < lowy {
            return Err(
                "The highx must be bigger then lowx and the highy must be bigger then lowy".into(),
            );
        }
        if self.x < lowx {
            self.x = lowx;
        } else if self.x > highx {
            self.x = highx;
        }
        if self.y < lowy {
            self.y = lowy;
        } else if self.y > highy {
            self.y = highy;
        }
        Ok(self)
    }
}

/// `hashCode()` and `equals()`: `Double.hashCode(x) + Integer.reverse(Double.hashCode(y))`, where
/// GWT's `Double.hashCode` is the value cast to `int` (saturating, `NaN` to 0), and both
/// coordinates equal by `==`. GWT does not wrap the sum to 32 bits; it is wrapped here, which
/// can only put two unequal vectors into one chain (membership is unchanged, and the one ported
/// set of vectors, `BaseRoutingDirectionStrategy.createdJunctionPoints`, is never iterated).
impl crate::java::util::JavaHash for KVector {
    fn hash_key(&self) -> crate::java::util::HashKey<'_> {
        let x = self.x as i32;
        let y = self.y as i32;
        crate::java::util::HashKey::Code(x.wrapping_add(y.reverse_bits()))
    }
    #[allow(clippy::float_cmp)]
    fn java_equals(&self, other: &Self) -> bool {
        self.x == other.x && self.y == other.y
    }
}
