// Copyright (c) 2015, 2017 Kiel University and others.
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0
//
// Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
// v0.11.0, plugins/org.eclipse.elk.alg.common/src/org/eclipse/elk/alg/common/nodespacing/
// internal/NodeLabelLocation.java. Changes: the constants' constructor arguments are matches
// over the constant (a null argument of `UNDEFINED` is `None`); the assigned placements are
// built on each call instead of once.

use crate::alg::common::nodespacing::cellsystem::container_area::ContainerArea;
use crate::alg::common::nodespacing::cellsystem::horizontal_label_alignment::HorizontalLabelAlignment;
use crate::alg::common::nodespacing::cellsystem::vertical_label_alignment::VerticalLabelAlignment;
use crate::core::options::node_label_placement::NodeLabelPlacement;
use crate::core::options::port_side::PortSide;
use crate::java::util::{EnumSet, JavaEnum};
use crate::java_enum;

java_enum! {
    /// `NodeLabelLocation`: where a node label goes, outside (`OUT_`) or inside (`IN_`) the node,
    /// by side and position (`T`op, `C`enter, `B`ottom, `L`eft, `R`ight).
    pub enum NodeLabelLocation {
        OutTL = "OUT_T_L",
        OutTC = "OUT_T_C",
        OutTR = "OUT_T_R",
        OutBL = "OUT_B_L",
        OutBC = "OUT_B_C",
        OutBR = "OUT_B_R",
        OutLT = "OUT_L_T",
        OutLC = "OUT_L_C",
        OutLB = "OUT_L_B",
        OutRT = "OUT_R_T",
        OutRC = "OUT_R_C",
        OutRB = "OUT_R_B",
        InTL = "IN_T_L",
        InTC = "IN_T_C",
        InTR = "IN_T_R",
        InCL = "IN_C_L",
        InCC = "IN_C_C",
        InCR = "IN_C_R",
        InBL = "IN_B_L",
        InBC = "IN_B_C",
        InBR = "IN_B_R",
        Undefined = "UNDEFINED",
    }
}

impl NodeLabelLocation {
    /// `assignedPlacements`: the label placements that mean this location.
    fn assigned_placements(self) -> Vec<EnumSet<NodeLabelPlacement>> {
        match self {
            NodeLabelLocation::OutTL => vec![EnumSet::of(&[
                NodeLabelPlacement::Outside,
                NodeLabelPlacement::VTop,
                NodeLabelPlacement::HLeft,
            ])],
            NodeLabelLocation::OutTC => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Outside,
                    NodeLabelPlacement::VTop,
                    NodeLabelPlacement::HCenter,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Outside,
                    NodeLabelPlacement::VTop,
                    NodeLabelPlacement::HCenter,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::OutTR => vec![EnumSet::of(&[
                NodeLabelPlacement::Outside,
                NodeLabelPlacement::VTop,
                NodeLabelPlacement::HRight,
            ])],
            NodeLabelLocation::OutBL => vec![EnumSet::of(&[
                NodeLabelPlacement::Outside,
                NodeLabelPlacement::VBottom,
                NodeLabelPlacement::HLeft,
            ])],
            NodeLabelLocation::OutBC => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Outside,
                    NodeLabelPlacement::VBottom,
                    NodeLabelPlacement::HCenter,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Outside,
                    NodeLabelPlacement::VBottom,
                    NodeLabelPlacement::HCenter,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::OutBR => vec![EnumSet::of(&[
                NodeLabelPlacement::Outside,
                NodeLabelPlacement::VBottom,
                NodeLabelPlacement::HRight,
            ])],
            NodeLabelLocation::OutLT => vec![EnumSet::of(&[
                NodeLabelPlacement::Outside,
                NodeLabelPlacement::HLeft,
                NodeLabelPlacement::VTop,
                NodeLabelPlacement::HPriority,
            ])],
            NodeLabelLocation::OutLC => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Outside,
                    NodeLabelPlacement::HLeft,
                    NodeLabelPlacement::VCenter,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Outside,
                    NodeLabelPlacement::HLeft,
                    NodeLabelPlacement::VCenter,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::OutLB => vec![EnumSet::of(&[
                NodeLabelPlacement::Outside,
                NodeLabelPlacement::HLeft,
                NodeLabelPlacement::VBottom,
                NodeLabelPlacement::HPriority,
            ])],
            NodeLabelLocation::OutRT => vec![EnumSet::of(&[
                NodeLabelPlacement::Outside,
                NodeLabelPlacement::HRight,
                NodeLabelPlacement::VTop,
                NodeLabelPlacement::HPriority,
            ])],
            NodeLabelLocation::OutRC => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Outside,
                    NodeLabelPlacement::HRight,
                    NodeLabelPlacement::VCenter,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Outside,
                    NodeLabelPlacement::HRight,
                    NodeLabelPlacement::VCenter,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::OutRB => vec![EnumSet::of(&[
                NodeLabelPlacement::Outside,
                NodeLabelPlacement::HRight,
                NodeLabelPlacement::VBottom,
                NodeLabelPlacement::HPriority,
            ])],
            NodeLabelLocation::InTL => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VTop,
                    NodeLabelPlacement::HLeft,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VTop,
                    NodeLabelPlacement::HLeft,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::InTC => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VTop,
                    NodeLabelPlacement::HCenter,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VTop,
                    NodeLabelPlacement::HCenter,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::InTR => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VTop,
                    NodeLabelPlacement::HRight,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VTop,
                    NodeLabelPlacement::HRight,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::InCL => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VCenter,
                    NodeLabelPlacement::HLeft,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VCenter,
                    NodeLabelPlacement::HLeft,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::InCC => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VCenter,
                    NodeLabelPlacement::HCenter,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VCenter,
                    NodeLabelPlacement::HCenter,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::InCR => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VCenter,
                    NodeLabelPlacement::HRight,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VCenter,
                    NodeLabelPlacement::HRight,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::InBL => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VBottom,
                    NodeLabelPlacement::HLeft,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VBottom,
                    NodeLabelPlacement::HLeft,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::InBC => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VBottom,
                    NodeLabelPlacement::HCenter,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VBottom,
                    NodeLabelPlacement::HCenter,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::InBR => vec![
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VBottom,
                    NodeLabelPlacement::HRight,
                ]),
                EnumSet::of(&[
                    NodeLabelPlacement::Inside,
                    NodeLabelPlacement::VBottom,
                    NodeLabelPlacement::HRight,
                    NodeLabelPlacement::HPriority,
                ]),
            ],
            NodeLabelLocation::Undefined => vec![],
        }
    }

    /// `fromNodeLabelPlacement(labelPlacement)`: the first location one of whose assigned
    /// placements equals the given one, else `UNDEFINED`.
    pub fn from_node_label_placement(
        label_placement: &EnumSet<NodeLabelPlacement>,
    ) -> NodeLabelLocation {
        for &location in NodeLabelLocation::VALUES {
            if location.assigned_placements().contains(label_placement) {
                return location;
            }
        }
        NodeLabelLocation::Undefined
    }

    /// `getHorizontalAlignment()`.
    pub fn horizontal_alignment(self) -> Option<HorizontalLabelAlignment> {
        match self {
            NodeLabelLocation::OutTL => Some(HorizontalLabelAlignment::Left),
            NodeLabelLocation::OutTC => Some(HorizontalLabelAlignment::Center),
            NodeLabelLocation::OutTR => Some(HorizontalLabelAlignment::Right),
            NodeLabelLocation::OutBL => Some(HorizontalLabelAlignment::Left),
            NodeLabelLocation::OutBC => Some(HorizontalLabelAlignment::Center),
            NodeLabelLocation::OutBR => Some(HorizontalLabelAlignment::Right),
            NodeLabelLocation::OutLT => Some(HorizontalLabelAlignment::Right),
            NodeLabelLocation::OutLC => Some(HorizontalLabelAlignment::Right),
            NodeLabelLocation::OutLB => Some(HorizontalLabelAlignment::Right),
            NodeLabelLocation::OutRT => Some(HorizontalLabelAlignment::Left),
            NodeLabelLocation::OutRC => Some(HorizontalLabelAlignment::Left),
            NodeLabelLocation::OutRB => Some(HorizontalLabelAlignment::Left),
            NodeLabelLocation::InTL => Some(HorizontalLabelAlignment::Left),
            NodeLabelLocation::InTC => Some(HorizontalLabelAlignment::Center),
            NodeLabelLocation::InTR => Some(HorizontalLabelAlignment::Right),
            NodeLabelLocation::InCL => Some(HorizontalLabelAlignment::Left),
            NodeLabelLocation::InCC => Some(HorizontalLabelAlignment::Center),
            NodeLabelLocation::InCR => Some(HorizontalLabelAlignment::Right),
            NodeLabelLocation::InBL => Some(HorizontalLabelAlignment::Left),
            NodeLabelLocation::InBC => Some(HorizontalLabelAlignment::Center),
            NodeLabelLocation::InBR => Some(HorizontalLabelAlignment::Right),
            NodeLabelLocation::Undefined => None,
        }
    }

    /// `getVerticalAlignment()`.
    pub fn vertical_alignment(self) -> Option<VerticalLabelAlignment> {
        match self {
            NodeLabelLocation::OutTL => Some(VerticalLabelAlignment::Bottom),
            NodeLabelLocation::OutTC => Some(VerticalLabelAlignment::Bottom),
            NodeLabelLocation::OutTR => Some(VerticalLabelAlignment::Bottom),
            NodeLabelLocation::OutBL => Some(VerticalLabelAlignment::Top),
            NodeLabelLocation::OutBC => Some(VerticalLabelAlignment::Top),
            NodeLabelLocation::OutBR => Some(VerticalLabelAlignment::Top),
            NodeLabelLocation::OutLT => Some(VerticalLabelAlignment::Top),
            NodeLabelLocation::OutLC => Some(VerticalLabelAlignment::Center),
            NodeLabelLocation::OutLB => Some(VerticalLabelAlignment::Bottom),
            NodeLabelLocation::OutRT => Some(VerticalLabelAlignment::Top),
            NodeLabelLocation::OutRC => Some(VerticalLabelAlignment::Center),
            NodeLabelLocation::OutRB => Some(VerticalLabelAlignment::Bottom),
            NodeLabelLocation::InTL => Some(VerticalLabelAlignment::Top),
            NodeLabelLocation::InTC => Some(VerticalLabelAlignment::Top),
            NodeLabelLocation::InTR => Some(VerticalLabelAlignment::Top),
            NodeLabelLocation::InCL => Some(VerticalLabelAlignment::Center),
            NodeLabelLocation::InCC => Some(VerticalLabelAlignment::Center),
            NodeLabelLocation::InCR => Some(VerticalLabelAlignment::Center),
            NodeLabelLocation::InBL => Some(VerticalLabelAlignment::Bottom),
            NodeLabelLocation::InBC => Some(VerticalLabelAlignment::Bottom),
            NodeLabelLocation::InBR => Some(VerticalLabelAlignment::Bottom),
            NodeLabelLocation::Undefined => None,
        }
    }

    /// `getContainerRow()`.
    pub fn container_row(self) -> Option<ContainerArea> {
        match self {
            NodeLabelLocation::OutTL => Some(ContainerArea::Begin),
            NodeLabelLocation::OutTC => Some(ContainerArea::Begin),
            NodeLabelLocation::OutTR => Some(ContainerArea::Begin),
            NodeLabelLocation::OutBL => Some(ContainerArea::End),
            NodeLabelLocation::OutBC => Some(ContainerArea::End),
            NodeLabelLocation::OutBR => Some(ContainerArea::End),
            NodeLabelLocation::OutLT => Some(ContainerArea::Begin),
            NodeLabelLocation::OutLC => Some(ContainerArea::Center),
            NodeLabelLocation::OutLB => Some(ContainerArea::End),
            NodeLabelLocation::OutRT => Some(ContainerArea::Begin),
            NodeLabelLocation::OutRC => Some(ContainerArea::Center),
            NodeLabelLocation::OutRB => Some(ContainerArea::End),
            NodeLabelLocation::InTL => Some(ContainerArea::Begin),
            NodeLabelLocation::InTC => Some(ContainerArea::Begin),
            NodeLabelLocation::InTR => Some(ContainerArea::Begin),
            NodeLabelLocation::InCL => Some(ContainerArea::Center),
            NodeLabelLocation::InCC => Some(ContainerArea::Center),
            NodeLabelLocation::InCR => Some(ContainerArea::Center),
            NodeLabelLocation::InBL => Some(ContainerArea::End),
            NodeLabelLocation::InBC => Some(ContainerArea::End),
            NodeLabelLocation::InBR => Some(ContainerArea::End),
            NodeLabelLocation::Undefined => None,
        }
    }

    /// `getContainerColumn()`.
    pub fn container_column(self) -> Option<ContainerArea> {
        match self {
            NodeLabelLocation::OutTL => Some(ContainerArea::Begin),
            NodeLabelLocation::OutTC => Some(ContainerArea::Center),
            NodeLabelLocation::OutTR => Some(ContainerArea::End),
            NodeLabelLocation::OutBL => Some(ContainerArea::Begin),
            NodeLabelLocation::OutBC => Some(ContainerArea::Center),
            NodeLabelLocation::OutBR => Some(ContainerArea::End),
            NodeLabelLocation::OutLT => Some(ContainerArea::Begin),
            NodeLabelLocation::OutLC => Some(ContainerArea::Begin),
            NodeLabelLocation::OutLB => Some(ContainerArea::Begin),
            NodeLabelLocation::OutRT => Some(ContainerArea::End),
            NodeLabelLocation::OutRC => Some(ContainerArea::End),
            NodeLabelLocation::OutRB => Some(ContainerArea::End),
            NodeLabelLocation::InTL => Some(ContainerArea::Begin),
            NodeLabelLocation::InTC => Some(ContainerArea::Center),
            NodeLabelLocation::InTR => Some(ContainerArea::End),
            NodeLabelLocation::InCL => Some(ContainerArea::Begin),
            NodeLabelLocation::InCC => Some(ContainerArea::Center),
            NodeLabelLocation::InCR => Some(ContainerArea::End),
            NodeLabelLocation::InBL => Some(ContainerArea::Begin),
            NodeLabelLocation::InBC => Some(ContainerArea::Center),
            NodeLabelLocation::InBR => Some(ContainerArea::End),
            NodeLabelLocation::Undefined => None,
        }
    }

    /// `isInsideLocation()`.
    pub fn is_inside_location(self) -> bool {
        matches!(
            self,
            NodeLabelLocation::InTL
                | NodeLabelLocation::InTC
                | NodeLabelLocation::InTR
                | NodeLabelLocation::InCL
                | NodeLabelLocation::InCC
                | NodeLabelLocation::InCR
                | NodeLabelLocation::InBL
                | NodeLabelLocation::InBC
                | NodeLabelLocation::InBR
        )
    }

    /// `getOutsideSide()`: the side of the node an outside location lies on, else `UNDEFINED`.
    pub fn outside_side(self) -> PortSide {
        match self {
            NodeLabelLocation::OutTL | NodeLabelLocation::OutTC | NodeLabelLocation::OutTR => {
                PortSide::North
            }
            NodeLabelLocation::OutBL | NodeLabelLocation::OutBC | NodeLabelLocation::OutBR => {
                PortSide::South
            }
            NodeLabelLocation::OutLT | NodeLabelLocation::OutLC | NodeLabelLocation::OutLB => {
                PortSide::West
            }
            NodeLabelLocation::OutRT | NodeLabelLocation::OutRC | NodeLabelLocation::OutRB => {
                PortSide::East
            }
            _ => PortSide::Undefined,
        }
    }
}
