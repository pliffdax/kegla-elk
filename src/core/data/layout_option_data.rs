// Copyright (c) 2009, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/data/LayoutOptionData.java.
// Changes: parseValue as one function per option type (the Rust type of the value is known at
// the call site); enumeration classes are JavaEnum types; the types FlowCraft's options do not
// use (STRING aside, ENUMSET) are left out.

use crate::core::math::spacing::Spacing;
use crate::java::lang::double;
use crate::java::util::JavaEnum;

/// The part of `parseValue` all types share: `null` for a null string, the string `"null"`, or
/// an empty string.
fn usable(value: &str) -> Option<&str> {
    if value == "null" || value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// `parseValue` of a BOOLEAN option: `true` or `false`, ignoring case.
pub fn parse_boolean(value: &str) -> Option<bool> {
    let value = usable(value)?;
    if value.eq_ignore_ascii_case("true") {
        Some(true)
    } else if value.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

/// `parseValue` of an INT option: `Integer.valueOf`, `None` where it throws.
pub fn parse_int(value: &str) -> Option<i32> {
    double::parse_int(usable(value)?).ok()
}

/// `parseValue` of a DOUBLE option: `Double.valueOf`, `None` where it throws.
pub fn parse_double(value: &str) -> Option<f64> {
    double::parse_double(usable(value)?).ok()
}

/// `parseValue` of a STRING option.
pub fn parse_string(value: &str) -> Option<String> {
    usable(value).map(str::to_owned)
}

/// `parseValue` of an ENUM option (`enumForString`): the constant of that name, else the
/// constant at that ordinal.
pub fn parse_enum<E: JavaEnum>(value: &str) -> Option<E> {
    let value = usable(value)?;
    if let Some(e) = E::value_of(value) {
        return Some(e);
    }
    let index = double::parse_int(value).ok()?;
    if index >= 0 && (index as usize) < E::VALUES.len() {
        Some(E::VALUES[index as usize])
    } else {
        None
    }
}

/// `parseValue` of an OBJECT option of class `ElkPadding` (or `ElkMargin`): a fresh spacing
/// parsed from the string, `None` where `parse` throws.
pub fn parse_spacing(value: &str) -> Option<Spacing> {
    let value = usable(value)?;
    let mut spacing = Spacing::default();
    spacing.parse(value).ok()?;
    Some(spacing)
}
