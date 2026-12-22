// Copyright (c) 2010, 2019 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/graph/LLabel.java.
// Changes: an arena element (see l_graph.rs) that carries its id in the corpus's trace.

use super::l_graph::{LGraphArena, LabelId};
use crate::core::math::kvector::KVector;
use crate::graph::properties::Properties;
use crate::java::lang::object::IdentityHash;
use crate::trace::dump::{ElementKind, TraceId};

/// `LLabel`.
#[derive(Debug)]
pub struct LLabel {
    pub id: i32,
    pub props: Properties,
    pub hash: IdentityHash,
    pub pos: KVector,
    pub size: KVector,
    /// `getText()`.
    pub text: String,
    /// The element's id in the corpus's trace (`crate::trace::dump::TraceId`).
    pub trace_id: TraceId,
}

impl LGraphArena {
    /// `new LLabel(text)`.
    pub fn new_label(&mut self, text: String) -> LabelId {
        let id = LabelId(self.labels.len() as u32);
        let trace_id = self.new_trace_id(ElementKind::Label);
        self.labels.push(LLabel {
            id: 0,
            props: Properties::default(),
            hash: IdentityHash::default(),
            pos: KVector::default(),
            size: KVector::default(),
            text,
            trace_id,
        });
        id
    }
}
