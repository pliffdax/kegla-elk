// Copyright (c) 2016 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/labels/
// LabelManagementOptions.java. Changes: the label manager is never set from JSON, so its value
// type is a placeholder; a set value would select processors the port does not have.

#![allow(non_camel_case_types)]

use crate::properties;

properties! {
    /// `ILabelManager`: never set in a JSON layout.
    LABEL_MANAGER: () => label_manager; "org.eclipse.elk.labels.labelManager"
}
