// Copyright (c) 2025 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/intermediate/
// preserveorder/CMGroupModelOrderCalculator.java. Changes: the element (an `LGraphElement` in
// Java) is passed as its property holder.

use crate::alg::layered::graph::{GraphId, LGraphArena};
use crate::alg::layered::options::group_order_strategy::GroupOrderStrategy;
use crate::alg::layered::options::internal_properties as InternalProperties;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::graph::properties::Properties;

/// `calculateModelOrderOrGroupModelOrder(element, other, parent, offset)`.
pub fn calculate_model_order_or_group_model_order(
    element: &Properties,
    other: &Properties,
    g: &LGraphArena,
    parent: GraphId,
    offset: i32,
) -> i32 {
    let enforce_group_model_order = g[parent]
        .props
        .get(LayeredOptions::CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CM_GROUP_ORDER_STRATEGY)
        == GroupOrderStrategy::Enforced;
    let enforced_orders = g[parent]
        .props
        .get(LayeredOptions::CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CM_ENFORCED_GROUP_ORDERS);
    let Some(model_order) = element.get_opt(InternalProperties::MODEL_ORDER) else {
        return -1;
    };
    if enforce_group_model_order {
        let element_id = element
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CROSSING_MINIMIZATION_ID);
        let other_id = other
            .get(LayeredOptions::CONSIDER_MODEL_ORDER_GROUP_MODEL_ORDER_CROSSING_MINIMIZATION_ID);
        if enforced_orders.contains(&element_id) && enforced_orders.contains(&other_id) {
            return offset * element_id + model_order;
        }
    } else {
        return model_order;
    }
    model_order
}
