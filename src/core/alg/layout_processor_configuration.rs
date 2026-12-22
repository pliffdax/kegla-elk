// Copyright (c) 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/alg/
// LayoutProcessorConfiguration.java and AbstractRandomListAccessor.java. Changes: specialised
// to ELK Layered (five phases, IntermediateProcessorStrategy factories); the set of factories
// of a slot, a HashSet in Java that the assembler sorts by ordinal before use, is an EnumSet,
// whose iteration is that sorted order.

use crate::alg::layered::intermediate::intermediate_processor_strategy::IntermediateProcessorStrategy;
use crate::alg::layered::layered_phases::LayeredPhases;
use crate::java::util::{EnumSet, JavaEnum};

/// The intermediate processors to run before, between and after the phases: slot `i` holds
/// those before phase `i`, slot 5 those after the last phase.
#[derive(Clone, Debug, Default)]
pub struct LayoutProcessorConfiguration {
    slots: Vec<EnumSet<IntermediateProcessorStrategy>>,
    /// The slot `before`/`after` selected for `add`; -1 when none is.
    current_index: i32,
}

impl LayoutProcessorConfiguration {
    /// `LayoutProcessorConfiguration.create()`.
    pub fn create() -> Self {
        LayoutProcessorConfiguration {
            slots: Vec::new(),
            current_index: -1,
        }
    }

    /// `createFrom(source)`.
    pub fn create_from(source: &LayoutProcessorConfiguration) -> Self {
        let mut c = Self::create();
        c.add_all(source);
        c
    }

    /// `clear()`.
    pub fn clear(&mut self) -> &mut Self {
        self.slots.clear();
        self.current_index = -1;
        self
    }

    /// `getListItem(index)`, growing the list with empty sets.
    fn slot(&mut self, index: usize) -> &mut EnumSet<IntermediateProcessorStrategy> {
        while self.slots.len() <= index {
            self.slots.push(EnumSet::none_of());
        }
        &mut self.slots[index]
    }

    /// `before(phase)`.
    pub fn before(&mut self, phase: LayeredPhases) -> &mut Self {
        self.current_index = phase.ordinal() as i32;
        self
    }

    /// `after(phase)`.
    pub fn after(&mut self, phase: LayeredPhases) -> &mut Self {
        self.current_index = phase.ordinal() as i32 + 1;
        self
    }

    /// `add(processor)` into the slot selected by `before` or `after`.
    pub fn add(&mut self, processor: IntermediateProcessorStrategy) -> &mut Self {
        assert!(
            self.current_index >= 0,
            "Did not call before(...) or after(...) before calling add(...)."
        );
        let index = self.current_index as usize;
        self.slot(index).add(processor);
        self
    }

    /// `addBefore(phase, processor)`.
    pub fn add_before(
        &mut self,
        phase: LayeredPhases,
        processor: IntermediateProcessorStrategy,
    ) -> &mut Self {
        self.current_index = -1;
        self.slot(phase.ordinal()).add(processor);
        self
    }

    /// `addAfter(phase, processor)`.
    pub fn add_after(
        &mut self,
        phase: LayeredPhases,
        processor: IntermediateProcessorStrategy,
    ) -> &mut Self {
        self.current_index = -1;
        self.slot(phase.ordinal() + 1).add(processor);
        self
    }

    /// `addAll(configuration)`.
    pub fn add_all(&mut self, configuration: &LayoutProcessorConfiguration) -> &mut Self {
        for (i, set) in configuration.slots.iter().enumerate() {
            self.slot(i).add_all(set);
        }
        self
    }

    /// `processorsBefore(phase)`.
    pub fn processors_before(
        &self,
        phase: LayeredPhases,
    ) -> EnumSet<IntermediateProcessorStrategy> {
        self.processors(phase.ordinal())
    }

    /// `processorsAfter(phase)`.
    pub fn processors_after(&self, phase: LayeredPhases) -> EnumSet<IntermediateProcessorStrategy> {
        self.processors(phase.ordinal() + 1)
    }

    fn processors(&self, index: usize) -> EnumSet<IntermediateProcessorStrategy> {
        self.slots.get(index).copied().unwrap_or_default()
    }
}
