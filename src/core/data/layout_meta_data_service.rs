// Copyright (c) 2008, 2020 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.core/src/org/eclipse/elk/core/data/LayoutMetaDataService.java
// (getOptionDataBySuffix) and the option registrations of the meta data providers elkjs 0.11.1
// registers. Changes: the registry is a static list of the 234 option ids elkjs knows (from
// its knownLayoutOptions()) and one legacy id; only the options FlowCraft passes are applied,
// through a table of setters; any other known option is rejected as unsupported, an unknown key
// is ignored as in ELK.

use crate::alg::layered::options::fixed_alignment::FixedAlignment;
use crate::alg::layered::options::layered_options as LayeredOptions;
use crate::alg::layered::options::node_placement_strategy::NodePlacementStrategy;
use crate::alg::layered::options::ordering_strategy::OrderingStrategy;
use crate::alg::layered::options::self_loop_distribution_strategy::SelfLoopDistributionStrategy;
use crate::alg::layered::options::self_loop_ordering_strategy::SelfLoopOrderingStrategy;
use crate::core::data::layout_option_data as parse;
use crate::core::options::core_options as CoreOptions;
use crate::core::options::direction::Direction;
use crate::core::options::edge_label_placement::EdgeLabelPlacement;
use crate::core::options::edge_routing::EdgeRouting;
use crate::error::ElkError;
use crate::graph::properties::{Properties, Property};

/// The ids of every layout option elkjs 0.11.1 registers, in registration order
/// (`new ELK().knownLayoutOptions()`).
pub const KNOWN_OPTION_IDS: [&str; 234] = [
    "org.eclipse.elk.algorithm",
    "org.eclipse.elk.resolvedAlgorithm",
    "org.eclipse.elk.alignment",
    "org.eclipse.elk.aspectRatio",
    "org.eclipse.elk.bendPoints",
    "org.eclipse.elk.contentAlignment",
    "org.eclipse.elk.debugMode",
    "org.eclipse.elk.direction",
    "org.eclipse.elk.edgeRouting",
    "org.eclipse.elk.expandNodes",
    "org.eclipse.elk.hierarchyHandling",
    "org.eclipse.elk.padding",
    "org.eclipse.elk.interactive",
    "org.eclipse.elk.interactiveLayout",
    "org.eclipse.elk.omitNodeMicroLayout",
    "org.eclipse.elk.portConstraints",
    "org.eclipse.elk.position",
    "org.eclipse.elk.priority",
    "org.eclipse.elk.randomSeed",
    "org.eclipse.elk.separateConnectedComponents",
    "org.eclipse.elk.junctionPoints",
    "org.eclipse.elk.commentBox",
    "org.eclipse.elk.hypernode",
    "org.eclipse.elk.labelManager",
    "org.eclipse.elk.softwrappingFuzziness",
    "org.eclipse.elk.margins",
    "org.eclipse.elk.noLayout",
    "org.eclipse.elk.scaleFactor",
    "org.eclipse.elk.childAreaWidth",
    "org.eclipse.elk.childAreaHeight",
    "org.eclipse.elk.topdownLayout",
    "org.eclipse.elk.animate",
    "org.eclipse.elk.animTimeFactor",
    "org.eclipse.elk.layoutAncestors",
    "org.eclipse.elk.maxAnimTime",
    "org.eclipse.elk.minAnimTime",
    "org.eclipse.elk.progressBar",
    "org.eclipse.elk.validateGraph",
    "org.eclipse.elk.validateOptions",
    "org.eclipse.elk.zoomToFit",
    "org.eclipse.elk.box.packingMode",
    "org.eclipse.elk.json.shapeCoords",
    "org.eclipse.elk.json.edgeCoords",
    "org.eclipse.elk.spacing.commentComment",
    "org.eclipse.elk.spacing.commentNode",
    "org.eclipse.elk.spacing.componentComponent",
    "org.eclipse.elk.spacing.edgeEdge",
    "org.eclipse.elk.spacing.edgeLabel",
    "org.eclipse.elk.spacing.edgeNode",
    "org.eclipse.elk.spacing.labelLabel",
    "org.eclipse.elk.spacing.labelNode",
    "org.eclipse.elk.spacing.labelPortHorizontal",
    "org.eclipse.elk.spacing.labelPortVertical",
    "org.eclipse.elk.spacing.nodeNode",
    "org.eclipse.elk.spacing.nodeSelfLoop",
    "org.eclipse.elk.spacing.portPort",
    "org.eclipse.elk.spacing.individual",
    "org.eclipse.elk.spacing.portsSurrounding",
    "org.eclipse.elk.partitioning.partition",
    "org.eclipse.elk.partitioning.activate",
    "org.eclipse.elk.nodeLabels.padding",
    "org.eclipse.elk.nodeLabels.placement",
    "org.eclipse.elk.portAlignment.default",
    "org.eclipse.elk.portAlignment.north",
    "org.eclipse.elk.portAlignment.south",
    "org.eclipse.elk.portAlignment.west",
    "org.eclipse.elk.portAlignment.east",
    "org.eclipse.elk.nodeSize.constraints",
    "org.eclipse.elk.nodeSize.options",
    "org.eclipse.elk.nodeSize.minimum",
    "org.eclipse.elk.nodeSize.fixedGraphSize",
    "org.eclipse.elk.edgeLabels.placement",
    "org.eclipse.elk.edgeLabels.inline",
    "org.eclipse.elk.font.name",
    "org.eclipse.elk.font.size",
    "org.eclipse.elk.port.anchor",
    "org.eclipse.elk.port.index",
    "org.eclipse.elk.port.side",
    "org.eclipse.elk.port.borderOffset",
    "org.eclipse.elk.portLabels.placement",
    "org.eclipse.elk.portLabels.nextToPortIfPossible",
    "org.eclipse.elk.portLabels.treatAsGroup",
    "org.eclipse.elk.topdown.sizeCategories",
    "org.eclipse.elk.topdown.sizeCategoriesHierarchicalNodeWeight",
    "org.eclipse.elk.topdown.scaleFactor",
    "org.eclipse.elk.topdown.sizeApproximator",
    "org.eclipse.elk.topdown.hierarchicalNodeWidth",
    "org.eclipse.elk.topdown.hierarchicalNodeAspectRatio",
    "org.eclipse.elk.topdown.nodeType",
    "org.eclipse.elk.topdown.scaleCap",
    "org.eclipse.elk.insideSelfLoops.activate",
    "org.eclipse.elk.insideSelfLoops.yo",
    "org.eclipse.elk.edge.thickness",
    "org.eclipse.elk.edge.type",
    "org.eclipse.elk.layered.directionCongruency",
    "org.eclipse.elk.layered.feedbackEdges",
    "org.eclipse.elk.layered.interactiveReferencePoint",
    "org.eclipse.elk.layered.mergeEdges",
    "org.eclipse.elk.layered.mergeHierarchyEdges",
    "org.eclipse.elk.layered.allowNonFlowPortsToSwitchSides",
    "org.eclipse.elk.layered.portSortingStrategy",
    "org.eclipse.elk.layered.thoroughness",
    "org.eclipse.elk.layered.unnecessaryBendpoints",
    "org.eclipse.elk.layered.generatePositionAndLayerIds",
    "org.eclipse.elk.layered.cycleBreaking.strategy",
    "org.eclipse.elk.layered.layering.strategy",
    "org.eclipse.elk.layered.layering.layerConstraint",
    "org.eclipse.elk.layered.layering.layerChoiceConstraint",
    "org.eclipse.elk.layered.layering.layerId",
    "org.eclipse.elk.layered.layering.minWidth.upperBoundOnWidth",
    "org.eclipse.elk.layered.layering.minWidth.upperLayerEstimationScalingFactor",
    "org.eclipse.elk.layered.layering.nodePromotion.strategy",
    "org.eclipse.elk.layered.layering.nodePromotion.maxIterations",
    "org.eclipse.elk.layered.layering.coffmanGraham.layerBound",
    "org.eclipse.elk.layered.crossingMinimization.strategy",
    "org.eclipse.elk.layered.crossingMinimization.forceNodeModelOrder",
    "org.eclipse.elk.layered.crossingMinimization.hierarchicalSweepiness",
    "org.eclipse.elk.layered.crossingMinimization.semiInteractive",
    "org.eclipse.elk.layered.crossingMinimization.inLayerPredOf",
    "org.eclipse.elk.layered.crossingMinimization.inLayerSuccOf",
    "org.eclipse.elk.layered.crossingMinimization.positionChoiceConstraint",
    "org.eclipse.elk.layered.crossingMinimization.positionId",
    "org.eclipse.elk.layered.crossingMinimization.greedySwitch.activationThreshold",
    "org.eclipse.elk.layered.crossingMinimization.greedySwitch.type",
    "org.eclipse.elk.layered.crossingMinimization.greedySwitchHierarchical.type",
    "org.eclipse.elk.layered.nodePlacement.strategy",
    "org.eclipse.elk.layered.nodePlacement.favorStraightEdges",
    "org.eclipse.elk.layered.nodePlacement.bk.edgeStraightening",
    "org.eclipse.elk.layered.nodePlacement.bk.fixedAlignment",
    "org.eclipse.elk.layered.nodePlacement.linearSegments.deflectionDampening",
    "org.eclipse.elk.layered.nodePlacement.networkSimplex.nodeFlexibility",
    "org.eclipse.elk.layered.nodePlacement.networkSimplex.nodeFlexibility.default",
    "org.eclipse.elk.layered.edgeRouting.selfLoopDistribution",
    "org.eclipse.elk.layered.edgeRouting.selfLoopOrdering",
    "org.eclipse.elk.layered.edgeRouting.splines.mode",
    "org.eclipse.elk.layered.edgeRouting.splines.sloppy.layerSpacingFactor",
    "org.eclipse.elk.layered.edgeRouting.polyline.slopedEdgeZoneWidth",
    "org.eclipse.elk.layered.spacing.baseValue",
    "org.eclipse.elk.layered.spacing.edgeNodeBetweenLayers",
    "org.eclipse.elk.layered.spacing.edgeEdgeBetweenLayers",
    "org.eclipse.elk.layered.spacing.nodeNodeBetweenLayers",
    "org.eclipse.elk.layered.priority.direction",
    "org.eclipse.elk.layered.priority.shortness",
    "org.eclipse.elk.layered.priority.straightness",
    "org.eclipse.elk.layered.compaction.connectedComponents",
    "org.eclipse.elk.layered.compaction.postCompaction.strategy",
    "org.eclipse.elk.layered.compaction.postCompaction.constraints",
    "org.eclipse.elk.layered.highDegreeNodes.treatment",
    "org.eclipse.elk.layered.highDegreeNodes.threshold",
    "org.eclipse.elk.layered.highDegreeNodes.treeHeight",
    "org.eclipse.elk.layered.wrapping.strategy",
    "org.eclipse.elk.layered.wrapping.additionalEdgeSpacing",
    "org.eclipse.elk.layered.wrapping.correctionFactor",
    "org.eclipse.elk.layered.wrapping.cutting.strategy",
    "org.eclipse.elk.layered.wrapping.cutting.cuts",
    "org.eclipse.elk.layered.wrapping.cutting.msd.freedom",
    "org.eclipse.elk.layered.wrapping.validify.strategy",
    "org.eclipse.elk.layered.wrapping.validify.forbiddenIndices",
    "org.eclipse.elk.layered.wrapping.multiEdge.improveCuts",
    "org.eclipse.elk.layered.wrapping.multiEdge.distancePenalty",
    "org.eclipse.elk.layered.wrapping.multiEdge.improveWrappedEdges",
    "org.eclipse.elk.layered.layerUnzipping.strategy",
    "org.eclipse.elk.layered.layerUnzipping.minimizeEdgeLength",
    "org.eclipse.elk.layered.layerUnzipping.layerSplit",
    "org.eclipse.elk.layered.layerUnzipping.resetOnLongEdges",
    "org.eclipse.elk.layered.edgeLabels.sideSelection",
    "org.eclipse.elk.layered.edgeLabels.centerLabelPlacementStrategy",
    "org.eclipse.elk.layered.considerModelOrder.strategy",
    "org.eclipse.elk.layered.considerModelOrder.portModelOrder",
    "org.eclipse.elk.layered.considerModelOrder.noModelOrder",
    "org.eclipse.elk.layered.considerModelOrder.components",
    "org.eclipse.elk.layered.considerModelOrder.longEdgeStrategy",
    "org.eclipse.elk.layered.considerModelOrder.crossingCounterNodeInfluence",
    "org.eclipse.elk.layered.considerModelOrder.crossingCounterPortInfluence",
    "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cycleBreakingId",
    "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.crossingMinimizationId",
    "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.componentGroupId",
    "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cbGroupOrderStrategy",
    "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cbPreferredSourceId",
    "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cbPreferredTargetId",
    "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cmGroupOrderStrategy",
    "org.eclipse.elk.layered.considerModelOrder.groupModelOrder.cmEnforcedGroupOrders",
    "org.eclipse.elk.stress.fixed",
    "org.eclipse.elk.stress.desiredEdgeLength",
    "org.eclipse.elk.stress.dimension",
    "org.eclipse.elk.stress.epsilon",
    "org.eclipse.elk.stress.iterationLimit",
    "org.eclipse.elk.mrtree.compaction",
    "org.eclipse.elk.mrtree.edgeEndTextureLength",
    "org.eclipse.elk.mrtree.treeLevel",
    "org.eclipse.elk.mrtree.positionConstraint",
    "org.eclipse.elk.mrtree.weighting",
    "org.eclipse.elk.mrtree.edgeRoutingMode",
    "org.eclipse.elk.mrtree.searchOrder",
    "org.eclipse.elk.radial.centerOnRoot",
    "org.eclipse.elk.radial.orderId",
    "org.eclipse.elk.radial.radius",
    "org.eclipse.elk.radial.rotate",
    "org.eclipse.elk.radial.compactor",
    "org.eclipse.elk.radial.compactionStepSize",
    "org.eclipse.elk.radial.sorter",
    "org.eclipse.elk.radial.wedgeCriteria",
    "org.eclipse.elk.radial.optimizationCriteria",
    "org.eclipse.elk.radial.rotation.targetAngle",
    "org.eclipse.elk.radial.rotation.computeAdditionalWedgeSpace",
    "org.eclipse.elk.radial.rotation.outgoingEdgeAngles",
    "org.eclipse.elk.force.model",
    "org.eclipse.elk.force.iterations",
    "org.eclipse.elk.force.repulsivePower",
    "org.eclipse.elk.force.temperature",
    "org.eclipse.elk.force.repulsion",
    "org.eclipse.elk.underlyingLayoutAlgorithm",
    "org.eclipse.elk.structure.structureExtractionStrategy",
    "org.eclipse.elk.processingOrder.treeConstruction",
    "org.eclipse.elk.processingOrder.spanningTreeCostFunction",
    "org.eclipse.elk.processingOrder.preferredRoot",
    "org.eclipse.elk.processingOrder.rootSelection",
    "org.eclipse.elk.compaction.compactionStrategy",
    "org.eclipse.elk.compaction.orthogonal",
    "org.eclipse.elk.overlapRemoval.maxIterations",
    "org.eclipse.elk.overlapRemoval.runScanline",
    "org.eclipse.elk.rectpacking.trybox",
    "org.eclipse.elk.rectpacking.currentPosition",
    "org.eclipse.elk.rectpacking.desiredPosition",
    "org.eclipse.elk.rectpacking.inNewRow",
    "org.eclipse.elk.rectpacking.orderBySize",
    "org.eclipse.elk.rectpacking.widthApproximation.strategy",
    "org.eclipse.elk.rectpacking.widthApproximation.targetWidth",
    "org.eclipse.elk.rectpacking.widthApproximation.optimizationGoal",
    "org.eclipse.elk.rectpacking.widthApproximation.lastPlaceShift",
    "org.eclipse.elk.rectpacking.packing.strategy",
    "org.eclipse.elk.rectpacking.packing.compaction.rowHeightReevaluation",
    "org.eclipse.elk.rectpacking.packing.compaction.iterations",
    "org.eclipse.elk.rectpacking.whiteSpaceElimination.strategy",
];

/// Legacy ids of registered options (`LayoutOptionData.getLegacyIds()`): one, in ELK Layered.
pub const LEGACY_OPTION_IDS: [&str; 1] = ["org.eclipse.elk.layered.northOrSouthPort"];

/// Whether `id` ends with `suffix` at a dot (or is `suffix`).
fn has_suffix(id: &str, suffix: &str) -> bool {
    id.ends_with(suffix)
        && (suffix.len() == id.len() || id.as_bytes()[id.len() - suffix.len() - 1] == b'.')
}

/// `getOptionDataBySuffix(suffix)`: the one registered option whose id ends with `suffix` (at a
/// dot), else the one whose legacy id does; `None` if there is none or more than one.
pub fn option_id_by_suffix(suffix: &str) -> Option<&'static str> {
    if suffix.is_empty() {
        return None;
    }
    let mut found = None;
    for id in KNOWN_OPTION_IDS {
        if has_suffix(id, suffix) {
            if found.is_some() {
                return None;
            }
            found = Some(id);
        }
    }
    if found.is_none() {
        for legacy in LEGACY_OPTION_IDS {
            if has_suffix(legacy, suffix) {
                if found.is_some() {
                    return None;
                }
                found = Some(legacy);
            }
        }
    }
    found
}

type Setter = fn(&mut Properties, &str);

fn set_if<P: Property>(props: &mut Properties, property: P, value: Option<P::Value>) {
    if let Some(v) = value {
        props.set(property, v);
    }
}

/// The options the port applies: id and setter (parseValue by the option's type, then
/// setProperty if the value parsed).
pub const SUPPORTED_OPTIONS: [(&str, Setter); 25] = [
    ("org.eclipse.elk.algorithm", |p, v| {
        set_if(p, CoreOptions::ALGORITHM, parse::parse_string(v))
    }),
    ("org.eclipse.elk.direction", |p, v| {
        set_if(p, CoreOptions::DIRECTION, parse::parse_enum::<Direction>(v))
    }),
    ("org.eclipse.elk.edgeRouting", |p, v| {
        set_if(
            p,
            CoreOptions::EDGE_ROUTING,
            parse::parse_enum::<EdgeRouting>(v),
        )
    }),
    ("org.eclipse.elk.randomSeed", |p, v| {
        set_if(p, CoreOptions::RANDOM_SEED, parse::parse_int(v))
    }),
    ("org.eclipse.elk.padding", |p, v| {
        set_if(p, CoreOptions::PADDING, parse::parse_spacing(v))
    }),
    ("org.eclipse.elk.spacing.nodeNode", |p, v| {
        set_if(p, CoreOptions::SPACING_NODE_NODE, parse::parse_double(v))
    }),
    (
        "org.eclipse.elk.layered.spacing.nodeNodeBetweenLayers",
        |p, v| {
            set_if(
                p,
                LayeredOptions::SPACING_NODE_NODE_BETWEEN_LAYERS,
                parse::parse_double(v),
            )
        },
    ),
    (
        "org.eclipse.elk.layered.spacing.edgeNodeBetweenLayers",
        |p, v| {
            set_if(
                p,
                LayeredOptions::SPACING_EDGE_NODE_BETWEEN_LAYERS,
                parse::parse_double(v),
            )
        },
    ),
    ("org.eclipse.elk.spacing.edgeNode", |p, v| {
        set_if(p, CoreOptions::SPACING_EDGE_NODE, parse::parse_double(v))
    }),
    ("org.eclipse.elk.spacing.edgeEdge", |p, v| {
        set_if(p, CoreOptions::SPACING_EDGE_EDGE, parse::parse_double(v))
    }),
    (
        "org.eclipse.elk.layered.spacing.edgeEdgeBetweenLayers",
        |p, v| {
            set_if(
                p,
                LayeredOptions::SPACING_EDGE_EDGE_BETWEEN_LAYERS,
                parse::parse_double(v),
            )
        },
    ),
    ("org.eclipse.elk.spacing.edgeLabel", |p, v| {
        set_if(p, CoreOptions::SPACING_EDGE_LABEL, parse::parse_double(v))
    }),
    ("org.eclipse.elk.spacing.labelNode", |p, v| {
        set_if(p, CoreOptions::SPACING_LABEL_NODE, parse::parse_double(v))
    }),
    ("org.eclipse.elk.spacing.labelLabel", |p, v| {
        set_if(p, CoreOptions::SPACING_LABEL_LABEL, parse::parse_double(v))
    }),
    ("org.eclipse.elk.partitioning.activate", |p, v| {
        set_if(
            p,
            CoreOptions::PARTITIONING_ACTIVATE,
            parse::parse_boolean(v),
        )
    }),
    ("org.eclipse.elk.partitioning.partition", |p, v| {
        set_if(p, CoreOptions::PARTITIONING_PARTITION, parse::parse_int(v))
    }),
    (
        "org.eclipse.elk.layered.considerModelOrder.strategy",
        |p, v| {
            set_if(
                p,
                LayeredOptions::CONSIDER_MODEL_ORDER_STRATEGY,
                parse::parse_enum::<OrderingStrategy>(v),
            )
        },
    ),
    ("org.eclipse.elk.edgeLabels.inline", |p, v| {
        set_if(p, CoreOptions::EDGE_LABELS_INLINE, parse::parse_boolean(v))
    }),
    ("org.eclipse.elk.edgeLabels.placement", |p, v| {
        set_if(
            p,
            CoreOptions::EDGE_LABELS_PLACEMENT,
            parse::parse_enum::<EdgeLabelPlacement>(v),
        )
    }),
    ("org.eclipse.elk.layered.mergeEdges", |p, v| {
        set_if(p, LayeredOptions::MERGE_EDGES, parse::parse_boolean(v))
    }),
    ("org.eclipse.elk.layered.nodePlacement.strategy", |p, v| {
        set_if(
            p,
            LayeredOptions::NODE_PLACEMENT_STRATEGY,
            parse::parse_enum::<NodePlacementStrategy>(v),
        )
    }),
    (
        "org.eclipse.elk.layered.crossingMinimization.semiInteractive",
        |p, v| {
            set_if(
                p,
                LayeredOptions::CROSSING_MINIMIZATION_SEMI_INTERACTIVE,
                parse::parse_boolean(v),
            )
        },
    ),
    (
        "org.eclipse.elk.layered.nodePlacement.bk.fixedAlignment",
        |p, v| {
            set_if(
                p,
                LayeredOptions::NODE_PLACEMENT_BK_FIXED_ALIGNMENT,
                parse::parse_enum::<FixedAlignment>(v),
            )
        },
    ),
    (
        "org.eclipse.elk.layered.edgeRouting.selfLoopDistribution",
        |p, v| {
            set_if(
                p,
                LayeredOptions::EDGE_ROUTING_SELF_LOOP_DISTRIBUTION,
                parse::parse_enum::<SelfLoopDistributionStrategy>(v),
            )
        },
    ),
    (
        "org.eclipse.elk.layered.edgeRouting.selfLoopOrdering",
        |p, v| {
            set_if(
                p,
                LayeredOptions::EDGE_ROUTING_SELF_LOOP_ORDERING,
                parse::parse_enum::<SelfLoopOrderingStrategy>(v),
            )
        },
    ),
];

/// `JsonImporter.setOption(holder, key, value)`: finds the option by suffix and sets the parsed
/// value; a key no option ends with is ignored, a value that does not parse is ignored, and a
/// known option the port does not apply is an error.
pub fn set_option(props: &mut Properties, key: &str, value: &str) -> Result<(), ElkError> {
    let Some(id) = option_id_by_suffix(key) else {
        return Ok(());
    };
    match SUPPORTED_OPTIONS.iter().find(|(option, _)| *option == id) {
        Some((_, setter)) => {
            setter(props, value);
            Ok(())
        }
        None => Err(ElkError::unsupported(format!(
            "layout option {id} (given as {key:?})"
        ))),
    }
}
