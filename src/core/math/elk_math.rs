// Copyright (c) 2009, 2015 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/math/ElkMath.java. Changes:
// only the method the ported code calls (maxd), taking a slice for the varargs.

/// `ElkMath.maxd(values...)`: the largest value, by `>` from `-Double.MAX_VALUE` (so a `NaN` is
/// skipped, and no values give `-Double.MAX_VALUE`).
pub fn maxd(values: &[f64]) -> f64 {
    let mut max = -f64::MAX;
    for &value in values {
        if value > max {
            max = value;
        }
    }
    max
}
