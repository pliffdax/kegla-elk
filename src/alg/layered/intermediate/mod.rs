// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! `org.eclipse.elk.alg.layered.intermediate`: the intermediate processors.

pub mod edge_and_layer_constraint_edge_reverser;
pub mod end_label_postprocessor;
pub mod end_label_preprocessor;
pub mod end_label_sorter;
pub mod graph_transformer;
pub mod greedyswitch;
pub mod in_layer_constraint_processor;
pub mod innermost_node_margin_calculator;
pub mod intermediate_processor_strategy;
pub mod label_and_node_size_processor;
pub mod label_dummy_inserter;
pub mod label_dummy_remover;
pub mod label_dummy_switcher;
pub mod label_side_selector;
pub mod layer_constraint_postprocessor;
pub mod layer_constraint_preprocessor;
pub mod layer_size_and_graph_height_calculator;
pub mod long_edge_joiner;
pub mod long_edge_splitter;
pub mod loops;
pub mod partition_midprocessor;
pub mod partition_postprocessor;
pub mod partition_preprocessor;
pub mod port_list_sorter;
pub mod port_side_processor;
pub mod preserveorder;
pub mod reversed_edge_restorer;
pub mod self_loop_port_restorer;
pub mod self_loop_post_processor;
pub mod self_loop_pre_processor;
pub mod self_loop_router;
pub mod sort_by_input_model_processor;
