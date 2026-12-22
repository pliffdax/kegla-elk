// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `java.util.EnumSet` and the parts of `java.lang.Enum` ELK relies on: a set of constants of
//! one enumeration, iterated in declaration (ordinal) order, as both the JDK and GWT do.

use std::fmt;
use std::marker::PhantomData;

/// A Java enumeration: its constants in declaration order, with their names.
pub trait JavaEnum: Copy + Eq + 'static {
    /// Every constant, in declaration order (`values()`).
    const VALUES: &'static [Self];

    /// `ordinal()`.
    fn ordinal(self) -> usize;

    /// `name()`, the constant as written in the Java source.
    fn name(self) -> &'static str;

    /// `Enum.valueOf(Class, name)`.
    fn value_of(name: &str) -> Option<Self> {
        Self::VALUES.iter().copied().find(|v| v.name() == name)
    }
}

/// Declares a Rust enum mirroring a Java enum, with [`JavaEnum`] implemented from the variant
/// list (which must be in the Java declaration order).
#[macro_export]
macro_rules! java_enum {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$vmeta:meta])* $variant:ident = $java:literal),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        $vis enum $name { $($(#[$vmeta])* $variant),* }

        impl $crate::java::util::JavaEnum for $name {
            const VALUES: &'static [Self] = &[$($name::$variant),*];
            fn ordinal(self) -> usize {
                self as usize
            }
            fn name(self) -> &'static str {
                match self { $($name::$variant => $java),* }
            }
        }
    };
}

/// `EnumSet<E>`: at most 64 constants, iterated by ordinal.
pub struct EnumSet<E: JavaEnum> {
    bits: u64,
    marker: PhantomData<E>,
}

impl<E: JavaEnum> Clone for EnumSet<E> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<E: JavaEnum> Copy for EnumSet<E> {}

impl<E: JavaEnum> PartialEq for EnumSet<E> {
    fn eq(&self, other: &Self) -> bool {
        self.bits == other.bits
    }
}

impl<E: JavaEnum> Eq for EnumSet<E> {}

impl<E: JavaEnum> Default for EnumSet<E> {
    fn default() -> Self {
        Self::none_of()
    }
}

impl<E: JavaEnum + fmt::Debug> fmt::Debug for EnumSet<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

impl<E: JavaEnum> EnumSet<E> {
    /// `EnumSet.noneOf(E.class)`.
    pub fn none_of() -> Self {
        EnumSet {
            bits: 0,
            marker: PhantomData,
        }
    }

    /// `EnumSet.of(...)`.
    pub fn of(values: &[E]) -> Self {
        let mut set = Self::none_of();
        for &v in values {
            set.add(v);
        }
        set
    }

    /// `add`: whether the set changed.
    pub fn add(&mut self, value: E) -> bool {
        let bit = 1u64 << value.ordinal();
        let changed = self.bits & bit == 0;
        self.bits |= bit;
        changed
    }

    /// `remove`: whether the set changed.
    pub fn remove(&mut self, value: E) -> bool {
        let bit = 1u64 << value.ordinal();
        let changed = self.bits & bit != 0;
        self.bits &= !bit;
        changed
    }

    pub fn contains(&self, value: E) -> bool {
        self.bits & (1u64 << value.ordinal()) != 0
    }

    pub fn is_empty(&self) -> bool {
        self.bits == 0
    }

    pub fn len(&self) -> usize {
        self.bits.count_ones() as usize
    }

    /// `addAll`.
    pub fn add_all(&mut self, other: &EnumSet<E>) {
        self.bits |= other.bits;
    }

    /// The constants in ordinal order.
    pub fn iter(&self) -> impl Iterator<Item = E> + '_ {
        E::VALUES.iter().copied().filter(move |v| self.contains(*v))
    }

    /// The number of constants this set and `other` share (`Sets.intersection(a, b).size()`).
    pub fn intersection_len(&self, other: &EnumSet<E>) -> usize {
        (self.bits & other.bits).count_ones() as usize
    }

    /// `toString()` (`AbstractCollection`'s): the names in ordinal order, `[A, B]`.
    pub fn to_java_string(&self) -> String {
        let names: Vec<&str> = self.iter().map(JavaEnum::name).collect();
        format!("[{}]", names.join(", "))
    }
}
