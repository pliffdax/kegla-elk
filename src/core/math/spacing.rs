// Copyright (c) 2014, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/math/Spacing.java. Changes:
// a Copy value type shared by ElkPadding, ElkMargin, LPadding and LMargin (Java's subclasses
// add only constructors); parse returns Err where Java throws IllegalArgumentException;
// String.split and String.trim are written out with Java's semantics.

use crate::java::lang::double;

/// Spacing around a rectangle: `top`, `bottom`, `left`, `right`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spacing {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

impl Spacing {
    /// `new Spacing(top, right, bottom, left)`.
    pub const fn new(top: f64, right: f64, bottom: f64, left: f64) -> Self {
        Spacing {
            top,
            bottom,
            left,
            right,
        }
    }

    /// `new ElkPadding(any)` / `new ElkMargin(any)`.
    pub const fn uniform(any: f64) -> Self {
        Spacing::new(any, any, any, any)
    }

    /// `set(top, right, bottom, left)`.
    pub fn set(&mut self, top: f64, right: f64, bottom: f64, left: f64) {
        self.top = top;
        self.right = right;
        self.bottom = bottom;
        self.left = left;
    }

    /// `copy(other)`.
    pub fn copy(&mut self, other: &Spacing) -> &mut Self {
        self.left = other.left;
        self.right = other.right;
        self.top = other.top;
        self.bottom = other.bottom;
        self
    }

    /// `add(other)`.
    pub fn add(&mut self, other: &Spacing) -> &mut Self {
        self.left += other.left;
        self.right += other.right;
        self.top += other.top;
        self.bottom += other.bottom;
        self
    }

    /// `getHorizontal()`.
    pub fn horizontal(&self) -> f64 {
        self.left + self.right
    }

    /// `getVertical()`.
    pub fn vertical(&self) -> f64 {
        self.top + self.bottom
    }

    /// `parse(string)` on this spacing: a list of `key=value` pairs separated by `,` or `;`,
    /// optionally in brackets or quotes; keys other than `top`, `left`, `bottom`, `right` are
    /// ignored. `Err` where Java throws `IllegalArgumentException`.
    pub fn parse(&mut self, string: &str) -> Result<(), String> {
        let chars: Vec<char> = string.chars().collect();
        // Java indexes UTF-16 units; the delimiters are all ASCII, so chars give the same cut.
        let mut start = 0;
        while start < chars.len() && "([{\"' \t\r\n".contains(chars[start]) {
            start += 1;
        }
        let mut end = chars.len();
        while end > 0 && ")]}\"' \t\r\n".contains(chars[end - 1]) {
            end -= 1;
        }
        if start < end {
            let inner: String = chars[start..end].iter().collect();
            for token in java_split(&inner, &[',', ';']) {
                let key_and_value = java_split(token, &['=']);
                if key_and_value.len() != 2 {
                    return Err("Expecting a list of key-value pairs.".into());
                }
                let key = java_trim(key_and_value[0]);
                let value = double::parse_double(java_trim(key_and_value[1])).map_err(|e| {
                    format!(
                        "The given string contains parts that cannot be parsed as numbers.\
                         java.lang.NumberFormatException: {e}"
                    )
                })?;
                match key {
                    "top" => self.top = value,
                    "left" => self.left = value,
                    "bottom" => self.bottom = value,
                    "right" => self.right = value,
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

/// `String.trim()`: removes characters up to U+0020 from both ends.
pub fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `String.split(regex)` for a regex that is an alternation of single characters: the pieces
/// between delimiters, with trailing empty pieces removed (an input without delimiters is one
/// piece).
pub fn java_split<'a>(s: &'a str, delimiters: &[char]) -> Vec<&'a str> {
    let mut pieces: Vec<&str> = s.split(|c: char| delimiters.contains(&c)).collect();
    while pieces.len() > 1 && pieces.last().is_some_and(|p| p.is_empty()) {
        pieces.pop();
    }
    if pieces.len() == 1 && pieces[0].is_empty() && !s.is_empty() {
        pieces.clear();
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flowcrafts_padding() {
        let mut p = Spacing::default();
        p.parse("[top=48,left=48,bottom=48,right=48]").unwrap();
        assert_eq!(p, Spacing::uniform(48.0));
        let mut p = Spacing::default();
        p.parse("top=1; right = 2.5").unwrap();
        assert_eq!((p.top, p.right, p.bottom, p.left), (1.0, 2.5, 0.0, 0.0));
        assert!(Spacing::default().parse("[top=1,left]").is_err());
        assert!(Spacing::default().parse("[top=x]").is_err());
        assert!(Spacing::default().parse("[top=1,]").is_ok());
    }

    #[test]
    fn split_drops_trailing_empty_pieces() {
        assert_eq!(java_split("a,,b,,", &[',']), vec!["a", "", "b"]);
        assert_eq!(java_split(",a", &[',']), vec!["", "a"]);
        assert_eq!(java_split("a=", &['=']), vec!["a"]);
        assert_eq!(java_split(",", &[',']), Vec::<&str>::new());
    }
}
