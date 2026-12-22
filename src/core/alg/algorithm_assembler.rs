// Copyright (c) 2017 cds and others.
// Copyright (c) 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/alg/AlgorithmAssembler.java
// and EnumBasedFactoryComparator.java. Changes: specialised to ELK Layered; the processors are
// listed as ProcessorKind values, and ElkLayered makes one processor object per list entry
// (Java caches one object per factory in the assembler and so reuses it across layouts of the
// same layout provider; no reached processor keeps state from one process() call to the next).
// Sorting a slot's factories by ordinal (EnumBasedFactoryComparator) is the EnumSet's order.

use super::layout_processor_configuration::LayoutProcessorConfiguration;
use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::alg::layered::intermediate::intermediate_processor_strategy::ProcessorKind;
use crate::alg::layered::layered_phases::{LayeredPhases, PhaseKind};
use crate::error::ElkError;
use crate::java::util::{EnumSet, JavaEnum};

/// `AlgorithmAssembler<LayeredPhases, LGraph>`.
#[derive(Debug, Default)]
pub struct AlgorithmAssembler {
    phases: [Option<PhaseKind>; 5],
    configured_phases: EnumSet<LayeredPhases>,
    additional_processors: LayoutProcessorConfiguration,
}

impl AlgorithmAssembler {
    /// `AlgorithmAssembler.create(LayeredPhases.class)`.
    pub fn create() -> Self {
        AlgorithmAssembler {
            phases: [None; 5],
            configured_phases: EnumSet::none_of(),
            additional_processors: LayoutProcessorConfiguration::create(),
        }
    }

    /// `reset()`.
    pub fn reset(&mut self) -> &mut Self {
        self.phases = [None; 5];
        self.configured_phases = EnumSet::none_of();
        self.additional_processors.clear();
        self
    }

    /// `setPhase(phase, phaseFactory)`; the factory is the phase's strategy, already resolved
    /// to the phase it creates.
    pub fn set_phase(&mut self, phase: LayeredPhases, implementation: PhaseKind) -> &mut Self {
        self.phases[phase.ordinal()] = Some(implementation);
        self.configured_phases.add(phase);
        self
    }

    /// `addProcessorConfiguration(config)`.
    pub fn add_processor_configuration(
        &mut self,
        config: &LayoutProcessorConfiguration,
    ) -> &mut Self {
        self.additional_processors.add_all(config);
        self
    }

    /// `build(graph)`: the processors before each phase (by ordinal), the phase, and the
    /// processors after the last phase.
    pub fn build(&self, g: &LGraphArena, graph: GraphId) -> Result<Vec<ProcessorKind>, ElkError> {
        let number_of_phases = LayeredPhases::VALUES.len();
        if self.configured_phases.len() < number_of_phases {
            return Err(ElkError::java(
                crate::error::class::ILLEGAL_STATE_EXCEPTION,
                format!(
                    "Expected {number_of_phases} phases to be configured; only found {}",
                    self.configured_phases.len()
                ),
            ));
        }

        let mut processor_configuration = LayoutProcessorConfiguration::create();
        for phase in self.phases.iter().flatten() {
            if let Some(config) = phase.layout_processor_configuration(g, graph)? {
                processor_configuration.add_all(&config);
            }
        }
        processor_configuration.add_all(&self.additional_processors);

        let mut algorithm = Vec::new();
        for &phase in LayeredPhases::VALUES {
            for factory in processor_configuration.processors_before(phase).iter() {
                algorithm.push(factory.create());
            }
            if let Some(implementation) = self.phases[phase.ordinal()] {
                algorithm.push(ProcessorKind::Phase(implementation));
            }
        }
        let last = LayeredPhases::VALUES[number_of_phases - 1];
        for factory in processor_configuration.processors_after(last).iter() {
            algorithm.push(factory.create());
        }
        Ok(algorithm)
    }
}
