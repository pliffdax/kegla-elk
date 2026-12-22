// Copyright (c) 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// loops/SelfLoopEdge.java. Changes: an element of its SelfLoopHolder (see self_loop_holder.rs);
// its ports and hyper loop are indices into the holder's; it carries the identity hash
// Object.hashCode() gives it (it is a key of SelfHyperLoop's HashSet). getLabelSide, which
// reaches the loop's labels through the holder, is written at its caller.

use crate::alg::layered::graph::{EdgeId, LGraphArena};
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::java::lang::object::IdentityHash;

/// `SelfLoopEdge`: a self loop of a node, between two of the holder's self loop ports.
#[derive(Debug)]
pub struct SelfLoopEdge {
    l_edge: EdgeId,
    sl_hyper_loop: Option<usize>,
    sl_source: usize,
    sl_target: usize,
    /// `$H`, drawn at the first `hashCode()` call.
    pub(crate) hash: IdentityHash,
}

impl SelfLoopEdge {
    /// `new SelfLoopEdge(lEdge, slSource, slTarget)` without the registration at the two ports,
    /// which the holder does (it owns the ports).
    pub(crate) fn new(l_edge: EdgeId, sl_source: usize, sl_target: usize) -> Self {
        SelfLoopEdge {
            l_edge,
            sl_hyper_loop: None,
            sl_source,
            sl_target,
            hash: IdentityHash::default(),
        }
    }

    /// `getLEdge()`.
    pub fn l_edge(&self) -> EdgeId {
        self.l_edge
    }

    /// `getSLHyperLoop()`: the index of the hyper loop in the holder.
    pub fn sl_hyper_loop(&self) -> Option<usize> {
        self.sl_hyper_loop
    }

    /// `setSLHyperLoop(slLoop)`.
    pub(crate) fn set_sl_hyper_loop(&mut self, sl_loop: usize) {
        self.sl_hyper_loop = Some(sl_loop);
    }

    /// `getSLSource()`: the index of the source port in the holder.
    pub fn sl_source(&self) -> usize {
        self.sl_source
    }

    /// `getSLTarget()`.
    pub fn sl_target(&self) -> usize {
        self.sl_target
    }

    /// `isInline()`: whether one of the edge's labels is an inline label.
    pub fn is_inline(&self, g: &LGraphArena) -> bool {
        for &label in &g[self.l_edge].labels {
            if g[label].props.get(LayeredOptions::EDGE_LABELS_INLINE) {
                return true;
            }
        }
        false
    }
}
