# kegla-elk

A Rust translation of the part of ELK Layered (Eclipse Layout Kernel, tag `v0.11.0`) that FlowCraft
uses, written to give the same layouts as elkjs 0.11.1 byte for byte. The scope, the slices and
the measurements behind every rule below are in
[`docs/evidence/flow/elk-port`](../../docs/evidence/flow/elk-port/README.md) (the scoping) and
[`docs/evidence/flow/elk-corpus`](../../docs/evidence/flow/elk-corpus/README.md) (the reference
corpus); the corpus itself is [`crates/kegla-flow/tests/golden/elk`](../kegla-flow/tests/golden/elk/README.md).

The translated files are EPL-2.0 and the files derived from GWT are Apache-2.0: see
[`NOTICE`](NOTICE), [`LICENSE`](LICENSE) (EPL-2.0) and [`LICENSE-APACHE`](LICENSE-APACHE). This
crate's source is published with each Kegla release that contains it.

## What is here: ELK Layered for FlowCraft's option sets, complete (slices S0 to S8)

`js::elk_js::layout(graph)` is `elk.layout(graph)` as FlowCraft calls it: the JSON graph in, the
same JSON graph with positions, sizes and edge sections out, or the error elkjs rejects with.
Every processor any FlowCraft option set selects is ported, so the port lays out every graph of
FlowCraft's input form by itself, from import to export, with no recorded state: on the reference
corpus (the five option sets and the FlowCraft-built graphs, 2,966 cases) its result equals
elkjs 0.11.1's byte for byte in **2,966 of 2,966** cases (2,925 `elk.out.json` and the 41
errors elkjs throws, with its message; `tests/end_to_end.rs`), and with every processor traced,
every one of the 208,301 recorded processor events is computed for real and equal, element ids
included (`tests/corpus.rs`). What the port does not have is outside FlowCraft's option sets and
fails with `ElkError::Unsupported`, never with a substitute layout (below, *Not ported*).

Import, configuration, splitting into components, processor assembly, combining components and
export are ported (S1), and so is every processor before the layering phase, with the two late
processors of cycle breaking and partitioning (S2), every processor from the layerer through
`PortListSorter`, with `LongEdgeJoiner` (S3), crossing minimization with model order through
`InLayerConstraintProcessor` (S4), node sizes, port placement and node margins through
`InnermostNodeMarginCalculator` (S5), every processor from there to the node placer, with the
late label processors (S6), both node placers, Brandes and Köpf (S7a, the protocol, state graph
and fallback families) and network simplex (S7b, the class and ER families), with
`LayerSizeAndGraphHeightCalculator`, and orthogonal edge routing with every processor after it
(S8). S9's self-loop processors are ported where FlowCraft's graphs reach them (in S2, S4, S6);
the scoping's S9 row is otherwise the polyline and spline self-loop routers and label management,
which no FlowCraft option set selects.

### Using the crate (for whoever wires it into Flow)

- **Entry point:** `kegla_elk::js::elk_js::layout(&Json) -> Result<Json, ElkError>`, with the
  graph as FlowCraft passes it to `elk.layout` (parse it with `kegla_elk::trace::Json::parse`;
  `Json::to_js_string` writes the result as `JSON.stringify` does). One call is one `new ELK()`
  layout: no state is kept between calls. `layout_with_observer` is the same with ELK Layered's
  test-controller hooks, for tests.
- **Errors:** `ElkError::Java` and `ElkError::Js` are the errors elkjs itself throws (41 corpus
  layouts; `ElkError::message` is the text FlowCraft shows, `is_elkjs_error` is true);
  `ElkError::Unsupported` means the input or an option is outside what is ported (FlowCraft's
  input form and option values), never a failure elkjs reports: treat it as a bug in the caller
  or a gap in the port, and do not show it as elkjs's error.
- **Stack:** layouts need a deep stack. `NetworkSimplexLayerer.connectedComponentsDFS` and the
  network simplex recurse once per node, and `BKCompactor.placeBlock` once per block in a chain,
  as ELK does; run `layout` on a thread with a large stack (the tests use 256 MiB:
  `std::thread::Builder::new().stack_size(256 << 20)`). How deep a layout gets was not measured:
  256 MiB lays out every corpus graph; a smaller stack is untested.
- **Speed:** the dev profile lays out the whole corpus in about 90 s over 7 threads (reading the
  archives included); nothing was measured in the release profile.

### What each slice covers

S2 runs, in list order: `GraphTransformer`, `EdgeAndLayerConstraintEdgeReverser`,
`PartitionPreprocessor`, `SelfLoopPreProcessor`, `GreedyCycleBreaker`, `LabelDummyInserter`,
`LayerConstraintPreprocessor`, `PartitionMidprocessor`; and late in the list `PartitionPostprocessor`
and `ReversedEdgeRestorer`. The scoping's S2 row names six of these; the other three
(`SelfLoopPreProcessor` with the self-loop model it builds, `LabelDummyInserter` with
`LongEdgeSplitter.splitEdge`, `LayerConstraintPreprocessor`) sit between them in every
partitioned list, so S2's test ("trace up to `PartitionMidprocessor`") needs them. The rest of
their slices (S9's self-loop routing, S6's label processors, S3's `LongEdgeSplitter.process`) is
not here. `GreedyCycleBreaker` is the only cycle breaker the five option sets select.

S3 runs, after S2's prefix: `NetworkSimplexLayerer`, `LayerConstraintPostprocessor`,
`PartitionPostprocessor` (S2's, now in the real prefix), `LongEdgeSplitter`, `PortSideProcessor`,
`PortListSorter`; and late in the list `LongEdgeJoiner`. Every component of the corpus has exactly
one of two sequences in that stretch (3,999 components without partitions, 3,515 with
`PartitionPostprocessor`), and `NetworkSimplexLayerer` is the only layerer the five option sets
select, over the network simplex port (`src/networksimplex`). Nothing else runs between the
layerer and `PortListSorter`. `PortListSorter` caches each node's port-side index ranges
(`LNode.cachePortSides`, added to `LNode` for S4's `getPortSideView`). `LongEdgeJoiner` is in the
scoping's S3 row but runs after the edge router; since S8 it runs for real after it.

S4 runs, after S3's prefix, the corpus's five sequences of that stretch:
`SortByInputModelProcessor` (the four option sets with model order), `LayerSweepCrossingMinimizer`
(barycenter, as the phase), `LayerSweepCrossingMinimizer` again (two-sided greedy switch, as an
intermediate processor, for components of fewer than 40 nodes), `SelfLoopPortRestorer` (where a
node has self loops) and `InLayerConstraintProcessor`. Behind them: the barycenter heuristic with
`ForsterConstraintResolver`, the node-relative and layer-total port distributors (one drawn at
random per run, as ELK does), `compareDifferentRandomizedLayouts` with its restarts per
thoroughness and its `random.setSeed`, `SweepCopy`, `GraphInfoHolder` with ELK's order of
initializers (which decides the element ids the arrays are indexed by), the counters
(`AllCrossingsCounter`, `CrossingsCounter`, `BinaryIndexedTree`), the greedy switch
(`GreedySwitchHeuristic`, `SwitchDecider`, `CrossingMatrixFiller`,
`BetweenLayerEdgeTwoNodeCrossingsCounter`, `NorthSouthEdgeNeighbouringNodeCrossingsCounter`) with
`GreedyPortDistributor`, the model order comparators (`ModelOrderNodeComparator`,
`ModelOrderPortComparator`, `CMGroupModelOrderCalculator`), and for the self loops
`PortSideAssigner`, `PortRestorer`, `SelfLoopType` and `SelfHyperLoop.computePortsPerSide`
(from S9's classes). `SelfLoopPortRestorer` is S9's in the scoping but sits in the stretch in 2,932
components, so S4 needs it.

S5 runs, after S4's prefix, the one sequence every component of the corpus has in that stretch
(7,506 of the 7,543 components; the other 37 throw earlier, in the greedy switch):
`LabelAndNodeSizeProcessor` and `InnermostNodeMarginCalculator`. No other processor, and no
`EndLabel*` or label side processor, sits between them and the next phase's stretch. Behind them:
ELK's `nodespacing` package of `org.eclipse.elk.alg.common` in full (`NodeDimensionCalculation`,
`NodeLabelAndSizeCalculator` with its seven phases, `NodeMarginCalculator`, the cell system
`cellsystem` with `AtomicCell`, `LabelCell`, `StripContainerCell`, `GridContainerCell`, and
`internal` with `NodeContext`, `PortContext`, `NodeLabelLocation` and the eleven steps of
`internal.algorithm`), `LGraphAdapters` (the layered graph as `GraphAdapter`; the ElkGraph
adapters, which serve hierarchy, are not ported), `IndividualSpacings.getIndividualOrInherited`,
`ElkUtil.getLabelsBounds`/`computeInsidePart`, `ElkRectangle`, `ElkMath.maxd`, `PortAlignment`,
`PortLabelPlacement.isValid`, `NodeLabelPlacement.isValid`, Guava's `DoubleMath.fuzzyEquals`, and
the `overlaps` package (`RectangleStripOverlapRemover`, `GreedyRectangleStripOverlapRemover`,
from S9's classes), which the constrained outside port label placement runs for every side with
more than two northern or southern ports. The options the size calculation reads and no FlowCraft
option sets are defined at ELK's defaults: `portAlignment.default` (`DISTRIBUTED`, CoreOptions'
default, which is the one the size calculation reads; ELK Layered's `JUSTIFIED` is never stored
on a node) and `.north/.south/.east/.west`, `portLabels.treatAsGroup`, `spacing.portsSurrounding`,
and the internal `TOP_COMMENTS`/`BOTTOM_COMMENTS`.

What S5 changes in the corpus's traces is the position of the ports of normal nodes
(`LabelAndNodeSizeProcessor`: 144,612 port positions change in the events of the 2,937 graphs
outside `flowcraft-oob`, 65,707 eastern, 65,570 western, 12,299 northern and 1,036 southern,
counted on the recorded traces; sizes stay, since no FlowCraft node has size constraints).
`InnermostNodeMarginCalculator` sets every node's margins, and each of its events equals the
event before it: ports have no size and sit on the node's border, and no node or port of the
corpus has labels, so every margin it computes is 0, the value it had. Its events are compared
like every other, but the corpus does not distinguish its arithmetic from a calculator that
writes zeros; `tests/node_label_variants.rs` (opt-in, below) does, on 248 graphs with node labels
whose recorded margins are above 0 for 2,962 nodes.

S6 runs, after S5's prefix, every processor the corpus's components have between
`InnermostNodeMarginCalculator` and the node placer, in one of eight sequences (counted on the
recorded traces, 7,506 components reach the stretch): none (1,329 to `BKNodePlacer`, 443 to
`NetworkSimplexPlacer`), `SelfLoopRouter` alone (435 + 19), `LabelDummySwitcher`,
`LabelSideSelector` (936 + 507), `SelfLoopRouter`, `LabelDummySwitcher`, `LabelSideSelector`
(2,090 + 585), `EndLabelPreprocessor`, `LabelDummySwitcher`, `LabelSideSelector` (549),
`SelfLoopRouter`, `EndLabelPreprocessor`, `LabelDummySwitcher`, `LabelSideSelector` (590), and
`EndLabelPreprocessor`, `LabelSideSelector` with or without `SelfLoopRouter` before it (12 + 7);
2 components throw in `LabelDummySwitcher` and 2 end after `LabelSideSelector` (their layouts
throw in `BKNodePlacer`). So S6's processors are `SelfLoopRouter` (3,726 events),
`EndLabelPreprocessor` (1,158), `LabelDummySwitcher` (5,259) and `LabelSideSelector` (5,278);
`LabelDummyInserter`, in the scoping's S6 row, was ported in S2. `SelfLoopRouter` is S9's in the
scoping but sits in the stretch, so S6 needs it, with `loops.routing` (`RoutingDirector`,
`LabelPlacer`, `RoutingSlotAssigner`, `OrthogonalSelfLoopRouter`; the polyline and spline routers
are unsupported errors), the routing state of `SelfHyperLoop` and the placement of
`SelfHyperLoopLabels`, and from S8's `p5edges.orthogonal` what the routing slot assigner reuses:
`HyperEdgeSegment` (marks, weights, routing slot, dependency lists), `HyperEdgeSegmentDependency`,
`HyperEdgeCycleDetector` (which draws from the shared generator) and
`OrthogonalRoutingGenerator.breakNonCriticalCycles`. Also behind them: `LabelSide`,
`CenterEdgeLabelPlacementStrategy`, `LGraphUtil.findMaxNonDummyNodeWidth`,
`LNode.isInlineEdgeLabel`, `ElkRectangle.move`, `PortSide.left/right` and the
`LabelCell(gap, horizontalLayoutMode)` constructor. The late label processors,
`LabelDummyRemover`, `EndLabelSorter` and `EndLabelPostprocessor` (after the node placer and the
edge router), are ported and, since S8, run for real after the router, and so is S9's
`SelfLoopPostProcessor`: it restores the hidden self loops with the bend points and label
positions `SelfLoopRouter` computed, which no event before it shows (`SelfLoopRouter`'s own event
shows only the node margins those routes give), so it is the corpus's only test of them.

Two FlowCraft-built layouts (`flowcraft/strata/partition-multi-large/protocol/a/25` and
`stategraph/a/2`) throw in `LabelDummySwitcher`: the median layer it computes for a label dummy
lies left of the dummy's leftmost layer (why the layer ids come out that way was not traced), and
the reversed view of the left long edge dummies (Guava's `Lists.reverse`) rejects the negative
index with
`java.lang.IndexOutOfBoundsException: index (-5) must not be negative` (`-10` in the other). The
port throws there for real with that message.

S7a runs, after S6's prefix, in every component whose node placer is `BKNodePlacer` (the protocol,
state graph and fallback families, 1,858 inputs; 4,790 components reach the placer),
`BKNodePlacer` and `LayerSizeAndGraphHeightCalculator`, which follows the node placer in every
list of the corpus (after either placer, and before `OrthogonalEdgeRouter`). Behind the placer: the
six classes of `p4nodes.bk` (`NeighborhoodInformation`, `BKAligner`, `BKCompactor` with
`ICompactor`, `BKAlignedLayout`, `ThresholdStrategy` with both subclasses) and the options
`nodePlacement.bk.edgeStraightening` and `priority.straightness` at their defaults (FlowCraft
sets neither). `LayerSizeAndGraphHeightCalculator` is shared with S7b's `NetworkSimplexPlacer`
and has its own file. `BKAlignedLayout`'s arrays of boxed `Double`s are `Option<f64>`, unboxed
as elkjs compiles it (`$doubleValue`, with `checkCriticalNotNull`), so a null throws
`java.lang.NullPointerException` (`java::lang::double::double_value`).

The two FlowCraft-built layouts S6 left to the node placer
(`flowcraft/strata/partition-multi-large/protocol/b/67` and `stategraph/a/88`) throw in
`BKNodePlacer` with `java.lang.NullPointerException`: in one of the four compactions the class
graph `BKCompactor.placeBlock` builds has a cycle, so `placeClasses`'s longest-path propagation
never reaches the classes on it or after it, their `classShift` stays null and is stored as their
sink's `shift`, and unboxing it when the final coordinates are applied
(`double sinkShift = bal.shift[bal.sink[v.id].id]`) throws. It is the only null the corpus
unboxes (measured once with temporary counters). The port throws there for real with that
message.

What S7a's corpus run exercises, measured once with temporary counters (not kept): balanced
layouts computed 1,288 times (the 545 inputs with `nodePlacement.bk.fixedAlignment` `BALANCED`),
every one passing the order check, so the fallback after a rejected balanced layout is not
reached; otherwise the smallest feasible layout is chosen (`RIGHTDOWN` 2,656 times, `RIGHTUP`
367, `LEFTDOWN` 245, `LEFTUP` 231), with 53 infeasible layouts and 3 runs in which no layout is
feasible and `RIGHTDOWN` is taken; 9,134 type 1 conflicts marked; the simple threshold strategy's
bounds (89,365 for block roots, 14,696 for last nodes), 19,911 postponed blocks, 822 moved in the
first post-processing pass and 4,640 stacked (139 of them moved from the stack), shifts in both
directions (4,998 up, 5,100 down, 4 with a delta of 0); in-layer edges skipped (138) and kept for
blocks of dummies only (454); class graph edges, with both the `min` (612) and the `max` (567) of
the propagation. Translated but not reached: `NullThresholdStrategy` (`edgeStraightening`
`NONE`), the single fixed alignments (`LEFTUP`, `RIGHTUP`, `LEFTDOWN`, `RIGHTDOWN`), a balanced
layout without `BALANCED` (it needs `favorStraightEdges` false, and the graph configurator sets it
true whenever routing is orthogonal, which FlowCraft always passes), straightness priorities
above 0, and `LayerSizeAndGraphHeightCalculator`'s empty layers (no event before a node placer of
the corpus has one) and external port dummies (no FlowCraft graph has ports). FlowCraft passes
`fixedAlignment` only as `BALANCED` and none of the other options, so no variant through
FlowCraft's options reaches them; the opt-in node-label variants (below) give the placer node
margins above 0.

S7b runs, after S6's prefix, in every component whose node placer is `NetworkSimplexPlacer` (the
class and ER diagrams: 2,712 components, none of which throws there or before), the two
processors of that stretch: `NetworkSimplexPlacer` and `LayerSizeAndGraphHeightCalculator`. Nothing
else sits between them in any list of the corpus. The placer builds its auxiliary graph and runs
the network simplex of S3 (`src/networksimplex`) on it; `LayerSizeAndGraphHeightCalculator` is
S7a's (one file, shared; S7b ported it identically and the merge kept one). Behind
them: `NodeFlexibility.getNodeFlexibility` (moved from the layout transferrer, its only caller
until now), `isFlexibleSize`/`isFlexiblePorts`, `Math.round` as elkjs computes it
(`java::lang::math::round`: V8's `Math.round`, then GWT's `long`), and the option
`priority.straightness` at its default.

What the corpus exercises of the placer, measured by changing one computation at a time and
counting the class, ER and FlowCraft-built cases whose first difference is then the
`NetworkSimplexPlacer` event (`class`, `er`, `flowcraft` and `flowcraft-oob` run, with S7b's
prefix; the case then pinned aside): the edge straightening that
`GraphConfigurator` switches on for orthogonal routing (`favorStraightEdges`, which FlowCraft
never sets, so it is `true` in every class and ER layout) is reached throughout: leaving out the
post-processing of two-paths changes 569 cases, leaving out the reweighting of longer paths 371,
both with the path search 709, leaving out the crossing marks 193, and dropping the probe that
postpones a two-path with equal room above and below 14; the rounding of port positions to
integers (`prepare`, the restriction the class's comment states) changes 1,010. **The stale
port-side cache is reached**: `markCrossingEdges` is the first reader of `getPortSideView` after
`SelfLoopPortRestorer` added the self loops' ports to a node whose sides `SweepCopy` had cached,
so the eastern and western views of such a node are ranges into the longer list that no longer
hold its eastern and western ports. The port reads them through the cache as elkjs does; reading
the sides afresh instead changes 90 cases. The iteration limit of the network simplex
(`thoroughness` times the auxiliary graph's node count) never binds: running without it changes
no case. Not reached by any FlowCraft graph, and not reachable through FlowCraft's options:
flexible nodes (`nodePlacement.networkSimplex.nodeFlexibility`, which FlowCraft never passes and
the port rejects as an option: every node is non-flexible, so `transformFixedOrderNode`,
`transformPorts`, `insertFlexibleWhereSpaceAuxiliaryEdges`, the second network simplex run and
the port and label moves of `applyPositions` are translated but not exercised), north and south
port dummies and in-layer edges (no port constraints, and without partitions every edge joins
consecutive layers: corpus README, reason 19), and external ports. Every node margin of the
corpus is 0, so the margins in the separation edges, in `improveTwoPath` and in the layer
heights are not distinguished by the corpus; the opt-in node-label variants are
(`tests/node_label_variants.rs`, below: 165 placer events, 90 cases with margins above 0).
`LayerSizeAndGraphHeightCalculator`'s external port branches are not reached.

S8 runs, after either node placer's stretch, `OrthogonalEdgeRouter` and every processor after it to the end of
the list: the late processors of S2, S3 and S6 (`LongEdgeJoiner`, `SelfLoopPostProcessor`,
`ReversedEdgeRestorer`, `LabelDummyRemover`, `EndLabelSorter`, `EndLabelPostprocessor`, as each
list has them) and the last graph transformer, then the port combines the components and exports
its own result. Behind the router: `OrthogonalRoutingGenerator` (segments per layer gap, conflicts
and crossings, dependencies, critical cycles broken by splitting, non-critical cycles broken by
removing or reversing dependencies, the topological numbering), `HyperEdgeSegment` in full (ports,
connection coordinates, extent, `simulateSplit`, `splitAt`; S6 ported its dependency lists, marks
and weights), `HyperEdgeSegmentSplitter` (free areas, the choice of the segments to split, area
ratings, the use of an area), `BaseRoutingDirectionStrategy` with its three subclasses (only
`WEST_TO_EAST` is reached: the other two serve `HierarchicalPortOrthogonalEdgeRouter`, for
external ports, which FlowCraft graphs do not have), `PolylineEdgeRouter`'s
`PRED_EXTERNAL_WEST_OR_EAST_PORT`, `LGraphUtil.placeNodesHorizontally` and `KVector`'s `hashCode`
and `equals` (for the strategy's `HashSet` of junction points). The router draws from the shared
generator where `HyperEdgeCycleDetector` picks one of several segments of maximal outflow; with
the router loaded, S2 to S7a pinned `class` `gen/values/13`, whose first component's router draws
so that its third component's crossing minimization starts from another state. With the router
for real the case is equal and the pin is gone. S8 was cut from S7a, so it ran the router after
the loaded `NetworkSimplexPlacer` in the class and ER families; with S7b merged, every processor of
every list runs for real (*Tests*).

What S8's corpus run exercises, measured once with temporary counters (not kept): 7,502 router
runs (4,790 after `BKNodePlacer`, 2,712 after `NetworkSimplexPlacer`, then loaded) over 38,970
layer gaps, 15,896 of them with routing slots (15,865 between two layers, 10,527 of these widened
to the node spacing, and 31 after the last layer) and 23,074 without (7,502 before the first
layer, 7,471 after the last, 8,101 between two layers whose edges are all straight); dependencies broken
in non-critical cycles (69,915 of weight 0 removed, 3,356 reversed); two or more critical
dependencies in 311 gaps, critical cycles in 9 of them, and 147 segments split, each into a free
area (one of several 146 times, a better one than the first 1,206 times; the area kept in parts
129 times, used up 18 times); a dependency skipped because its source was already chosen 6 times
and because its target alone was (line 124) 3 times, all in `flowcraft-oob`'s
`flowcraft/hubs/class/9/16`; random draws in 9 critical and 27 non-critical cycle detections (28
router runs). Translated but not reached: junction points (no FlowCraft port has two edges, so no
segment has more than one coordinate per side, and a bend point is never inside a segment or at a
shared end: the router makes none, no recorded `elk.out.json` has `junctionPoints`, and
`LongEdgeJoiner` joins empty lists), the preference for splitting a segment that is not a
hyperedge (`representsHyperedge`, for the same reason), the rightward pass of the topological
numbering (it needs a segment without incoming coordinates, that is a west-side output port,
which only inverted ports give), external port layers, and a split without a free area.

**Out-of-range reads** follow `docs/evidence/flow/elk-oob`, section 5: `BinaryIndexedTree` has an
`f64` size and keeps the elements written past `numsPerIndex` apart (`outside`), `rank` past the
tree is `NaN`; crossing counts are `f64` in the 20 places named there and never converted back;
the comparisons are written as in Java (`crossings < bestCrossings`, `while (old > now)`,
`upperLowerCrossings > lowerUpperCrossings`), so a `NaN` count answers every one of them with
false, as in elkjs. The greedy switch's `portPositions.get(port)` of a port outside the
neighbouring layers is unboxed from null as elkjs does it: the layout fails with
`Cannot read properties of null (reading 'a')` (T1). A negative index, which elkjs never returns
from, panics.

### Translated but not reached

The paths below are translated line by line with the rest of their classes but no corpus graph
reaches them, and none can through FlowCraft's options (each slice's paragraph above says why),
so no test compares them with elkjs. Where a path is reachable only through node labels, the
opt-in node-label variants (`tests/node_label_variants.rs`) reach it.

- **S3:** layer constraints `FIRST`, `LAST` and `*_SEPARATE`, hidden nodes, port dummies,
  `FIXED_ORDER` ports with indices, `PORT_DEGREE` port sorting; `LayerConstraintPostprocessor`'s
  and `PortListSorter`'s error paths.
- **S4:** north/south port dummies, in-layer successor constraints and layout units, external
  port dummies, `PortConstraints.FIXED_ORDER` before crossing minimization,
  `SelfLoopDistributionStrategy` other than `NORTH`, `SelfLoopOrderingStrategy` other than
  `STACKED`, `GroupOrderStrategy.ENFORCED`, `OrderingStrategy.PREFER_EDGES`/`PREFER_NODES`, the
  one-sided greedy switch. `GreedyPortDistributor`'s switches are reached only in a layout that
  throws later in the same run (`flowcraft-oob` `stategraph/e/6451`), so no event shows them.
- **S5:** node labels placed by the size calculation (FlowCraft sets no `nodeLabels.placement`),
  port labels, size constraints, `FIXED_POS`/`FIXED_RATIO` ports, port border offsets,
  `PORTS_OVERHANG`, port alignments other than `DISTRIBUTED`, external port dummies, comment
  boxes, compound nodes, edge end labels in the margins.
- **S6:** two-, three- and four-sided self-loop routes, label alignments other than centred on
  the northern side, `SEQUENCED` self-loop ordering, the routing slot assigner's cycle breaking
  (and its draws from the generator), layer widths for a `centerLabelPlacementStrategy` other
  than `MEDIAN_LAYER`, the `INLINE` label side, end label placements other than below the edge,
  `EndLabelSorter`'s sorting (it needs two edges with end labels on one port).
- **S7a:** `NullThresholdStrategy` (`edgeStraightening` `NONE`), the single fixed alignments, a
  balanced layout without `fixedAlignment` `BALANCED`, the fallback after a rejected balanced
  layout, straightness priorities above 0, `LayerSizeAndGraphHeightCalculator`'s empty layers and
  external port dummies.
- **S7b:** flexible nodes (`transformFixedOrderNode`, `transformPorts`,
  `insertFlexibleWhereSpaceAuxiliaryEdges`, the second network simplex run, the port and label
  moves of `applyPositions`), north/south port dummies and in-layer edges, external ports; the
  network simplex's iteration limit never binds.
- **S8:** junction points (no FlowCraft port has two edges), the preference for splitting a
  segment that is not a hyperedge, the rightward pass of the topological numbering, external
  port layers, a split without a free area, and the `NORTH_TO_SOUTH`/`SOUTH_TO_NORTH` routing
  strategies (they serve `HierarchicalPortOrthogonalEdgeRouter`, for external ports).

### Not ported

Each of these is an `ElkError::Unsupported` (never an elkjs error and never a substitute
layout), and no FlowCraft graph reaches one: no corpus layout returns `Unsupported`
(`tests/end_to_end.rs`, which also checks that polyline and spline routing return it).

- **Strategies no FlowCraft option set selects:** cycle breakers other than `GREEDY`, layerers
  other than `NETWORK_SIMPLEX`, crossing minimizers other than `LAYER_SWEEP`, the simple, linear
  segments and interactive node placers, polyline and spline edge routing with their
  `PolylineEdgeRouter`/`SplineEdgeRouter` and their self-loop routers
  (`PolylineSelfLoopRouter`, `SplineSelfLoopRouter`), `elk.randomSeed` 0 (a generator seeded from
  the clock), `ModelOrderBarycenterHeuristic` (`crossingMinimization.forceNodeModelOrder`),
  `MedianHeuristic`, the model-order-weighted crossing count
  (`considerModelOrder.crossingCounterNodeInfluence`), and any registered layout option outside
  the 25 FlowCraft passes (`nodePlacement.networkSimplex.nodeFlexibility`,
  `edgeRouting.selfLoopDistribution` and `.selfLoopOrdering` among them).
- **Label management** (`LabelPlacer.manageLabels`, `SelfHyperLoopLabels.applyLabelManagement`):
  a label manager is never set from JSON.
- **`HyperedgeCrossingsCounter`:** a port with two or more edges when crossings are counted; the
  importer makes one port per edge end and edges are not merged.
- **Input outside FlowCraft's form:** ports, hierarchy (nested nodes, edges into or across
  them, `INCLUDE_CHILDREN`), edge sections, bend points or edge layout in the input,
  `individualSpacings`, labels of the graph itself, `elk.noLayout` nodes, top-down layout,
  `elk.scaleFactor`, `spacing.baseValue`, inside self loops, the size options that resize nodes
  (`COMPUTE_PADDING`, a node with ports resized).

### Modules

| Module | What it is | Slice |
| --- | --- | --- |
| `alg::layered::intermediate::{edge_and_layer_constraint_edge_reverser, partition_preprocessor, partition_midprocessor, partition_postprocessor, reversed_edge_restorer}` | the processors of S2's row | S2 |
| `alg::layered::p1cycles::greedy_cycle_breaker` | `GreedyCycleBreaker`, drawing from the layout's shared `Random` where ELK does | S2 |
| `alg::layered::intermediate::{self_loop_pre_processor, label_dummy_inserter, layer_constraint_preprocessor}` | the three processors between them in the list | S2 (from S9, S6, S3) |
| `alg::layered::intermediate::loops` | `SelfLoopHolder`, `SelfHyperLoop`, `SelfLoopEdge`, `SelfLoopPort`, and of `SelfHyperLoopLabels` what the pre-processor reaches; the holder owns its ports, edges and hyper loops by index and is shared as `Rc<RefCell<_>>` from the node's property | S2 (from S9) |
| `alg::layered::intermediate::long_edge_splitter` | `splitEdge` (S2), `process` and `createDummyNode` (S3) | S2, S3 |
| `alg::layered::p2layers::network_simplex_layerer` | `NetworkSimplexLayerer`: connected components, the network simplex graph (identity-hashed node map), layers from the network simplex's `layer` | S3 |
| `alg::layered::intermediate::{layer_constraint_postprocessor, port_side_processor, port_list_sorter}` | the other processors between the layerer and `PortListSorter`; `PortListSorter`'s comparators are public for S4 (`cmp_combined` and the others) | S3 |
| `alg::layered::intermediate::long_edge_joiner` | `LongEdgeJoiner` (after the edge router) | S3 |
| `alg::layered::p3order` | `LayerSweepCrossingMinimizer` (the phase and the greedy switch processors), `GraphInfoHolder` (with `ISweepPortDistributor` and `ICrossingMinimizationHeuristic` as enums, and `IInitializable`'s traversal), `BarycenterHeuristic`, `ForsterConstraintResolver`, the node-relative, layer-total and greedy port distributors, `SweepCopy`, `LayerSweepTypeDecider` (root graphs) | S4 |
| `alg::layered::p3order::counting` | `AllCrossingsCounter`, `CrossingsCounter` (port positions shared as `IntArray`), `BinaryIndexedTree` (elkjs's behaviour past the tree), `CrossMinUtil` | S4 |
| `alg::layered::intermediate::greedyswitch` | `GreedySwitchHeuristic`, `SwitchDecider`, `CrossingMatrixFiller`, `BetweenLayerEdgeTwoNodeCrossingsCounter`, `NorthSouthEdgeNeighbouringNodeCrossingsCounter` | S4 |
| `alg::layered::intermediate::{sort_by_input_model_processor, preserveorder}` | `SortByInputModelProcessor`, `ModelOrderNodeComparator`, `ModelOrderPortComparator`, `CMGroupModelOrderCalculator` | S4 |
| `alg::layered::intermediate::{self_loop_port_restorer, in_layer_constraint_processor}`, `loops::{ordering, self_loop_type}` | `SelfLoopPortRestorer` with `PortSideAssigner`, `PortRestorer`, `SelfLoopType`, `SelfHyperLoop.computePortsPerSide`; `InLayerConstraintProcessor` | S4 (from S9) |
| `alg::layered::options::{long_edge_ordering_strategy, group_order_strategy}` | the two option enums model order reads; the options `considerModelOrder.longEdgeStrategy`, `.portModelOrder`, `.groupModelOrder.{crossingMinimizationId, cmGroupOrderStrategy, cmEnforcedGroupOrders}`, `crossingMinimization.hierarchicalSweepiness` at their defaults, and the internal properties S4 reads (`FIRST_TRY_WITH_INITIAL_ORDER` and `SECOND_TRY_WITH_INITIAL_ORDER` share one slot: ELK gives both the id `firstTryWithInitialOrder`) | S4 |
| `alg::layered::intermediate::{label_and_node_size_processor, innermost_node_margin_calculator}` | the two processors of S5's stretch | S5 |
| `alg::common::nodespacing` | `NodeDimensionCalculation`, `NodeLabelAndSizeCalculator`, `NodeMarginCalculator`; `cellsystem` (the cells of one node in an arena, `CellSystem`, named by `CellId`; each Java subclass a `CellKind` with its methods in its own file); `internal` (`NodeContext` with the `TreeMultimap` of port contexts as `PortContexts`, `PortContext`, `NodeLabelLocation`) and `internal::algorithm` | S5 |
| `alg::common::overlaps` | `RectangleStripOverlapRemover` (on copies of the rectangles, handed back by key), `GreedyRectangleStripOverlapRemover` | S5 (from S9) |
| `alg::layered::graph::l_graph_adapters` | `LGraphAdapters`: Copy structs naming an element, every method taking the arena; the interfaces of `GraphAdapters` are not traits | S5 |
| `core::util::individual_spacings`, `core::math::{elk_rectangle, elk_math}`, `core::options::port_alignment` | `IndividualSpacings.getIndividualOrInherited` (plain and for `Cloneable` defaults), `ElkRectangle`, `ElkMath.maxd`, `PortAlignment` | S5 |
| `alg::layered::intermediate::{self_loop_router, end_label_preprocessor, label_dummy_switcher, label_side_selector}` | the processors of S6's stretch | S6 (`SelfLoopRouter` from S9) |
| `alg::layered::intermediate::loops::routing` | `RoutingDirector`, `LabelPlacer` (label management is an unsupported error: no label manager is set from JSON), `RoutingSlotAssigner` (segments in their own arena; the maps by loop are vectors by loop index, the loop's identity hash drawn where Java puts it), `OrthogonalSelfLoopRouter` | S6 (from S9) |
| `alg::layered::p5edges::orthogonal::{hyper_edge_segment, hyper_edge_segment_dependency, hyper_edge_cycle_detector, orthogonal_routing_generator}` | what `RoutingSlotAssigner` reuses: segments and dependencies in one arena, the cycle detector (its `TreeSet` by mark a `BTreeMap`), `breakNonCriticalCycles` | S6 (from S8) |
| `alg::layered::p5edges::orthogonal_edge_router`, `alg::layered::p5edges::orthogonal::{orthogonal_routing_generator, hyper_edge_segment, hyper_edge_segment_splitter}` | `OrthogonalEdgeRouter` (`float xpos` an `f64`), the routing generator (each `routeEdges` call keeps its segments in one arena; the splitter is a unit struct passed the generator), the segments in full (a segment keeps its `RoutingDirection` for the strategy), `HyperEdgeSegmentSplitter` (its `LinkedHashSet` keyed by mark, as the segments' `hashCode` and `equals` are) | S8 |
| `alg::layered::p5edges::orthogonal::direction` | `BaseRoutingDirectionStrategy` (one struct; the subclasses' methods are functions in their own files, dispatched on the direction), `RoutingDirection`, `WestToEastRoutingStrategy`, `NorthToSouthRoutingStrategy`, `SouthToNorthRoutingStrategy` | S8 |
| `alg::layered::p5edges::polyline_edge_router`, `LGraphUtil.placeNodesHorizontally`, `KVector`'s `JavaHash` | `PRED_EXTERNAL_WEST_OR_EAST_PORT` (polyline routing itself is not ported), the layers' horizontal placement, `KVector.hashCode`/`equals` | S8 |
| `alg::layered::intermediate::{label_dummy_remover, end_label_sorter, end_label_postprocessor}` | the late label processors; `END_LABELS` is the cell system and port map `EndLabelPreprocessor` makes, shared by reference | S6 |
| `alg::layered::intermediate::self_loop_post_processor` | `SelfLoopPostProcessor`, which restores the self loops with `SelfLoopRouter`'s routes | S6 (from S9) |
| `core::options::label_side`, `alg::layered::options::center_edge_label_placement_strategy` | `LabelSide`, `CenterEdgeLabelPlacementStrategy` (only `MEDIAN_LAYER`, the default, is reached) | S6 |
| `alg::layered::p4nodes::bk` | `BKNodePlacer`, `BKAligner`, `BKCompactor` (the class graph's nodes in a vector), `BKAlignedLayout` (arrays of node ids and of `Option<f64>` for the boxed `Double`s), `NeighborhoodInformation`, `ThresholdStrategy` (one struct, the subclass as `Kind`) | S7a |
| `alg::layered::intermediate::layer_size_and_graph_height_calculator` | `LayerSizeAndGraphHeightCalculator`, after either node placer | S7a, S7b |
| `alg::layered::p4nodes::network_simplex_placer` | `NetworkSimplexPlacer`: the fields of one `process` call as a `Run` dropped at its end, the network simplex graph's origins as `Elem` (node or port), `portMap` a GWT `HashMap` by the ports' identity hashes (elkjs constructs `HashMap` and `HashSet` where the Java source asks Guava for linked ones), `Path`'s methods as functions | S7b |
| `alg::layered::options::node_flexibility` | `NodeFlexibility` with `getNodeFlexibility`, `isFlexibleSize`, `isFlexiblePorts` | S1, S7b |
| `java::lang::math::round` | `Math.round` as elkjs computes it (V8's `Math.round`, then GWT's `long`) | S7b |
| `alg::layered::options::edge_straightening_strategy` | `EdgeStraighteningStrategy`, with the options `NODE_PLACEMENT_BK_EDGE_STRAIGHTENING` and `PRIORITY_STRAIGHTNESS` at their ELK defaults (no FlowCraft option sets them) | S7a |
| `alg::layered::options::port_sorting_strategy` | `PortSortingStrategy`, with the options `PORT_SORTING_STRATEGY`, `THOROUGHNESS`, `PRIORITY_SHORTNESS`, `UNNECESSARY_BENDPOINTS` and the internal `PORT_DUMMY` at their ELK defaults (no FlowCraft option sets them) | S3 |
| `js::elk_js` | elkjs's `ElkJs.layout`: import, layout engine, `logging` removal, transfer | S1 |
| `graph::json::json_importer` | `JsonImporter` as elkjs compiles it with its own JSON adapter: ids (string or integer), `optDouble`, `stringVal`, every error message, and the layout written back with JavaScript's key order | S1 |
| `graph::elk_graph` | the ELK graph (`ElkNode`, `ElkEdge`, …, `ElkGraphUtil`) as an arena | S1 |
| `graph::properties` | property holders: one typed slot per property, constants as marker types (see below) | S1 |
| `core::data` | option lookup by suffix over the 234 options elkjs registers, `parseValue` per type; the 25 options FlowCraft passes are applied, any other registered option is unsupported, an unknown key is ignored (as in ELK) | S1 |
| `core::recursive_graph_layout_engine` | the engine and `LayoutAlgorithmResolver` (with its error text) | S1 |
| `core::alg` | `AlgorithmAssembler`, `LayoutProcessorConfiguration`, `ILayoutProcessor` | S1 |
| `alg::layered::{elk_layered, layered_layout_provider, graph_configurator, layered_phases}` | `doLayout`, configuration, phase strategies and the processor configuration of each reached phase | S1 |
| `alg::layered::graph` | `LGraph`, `Layer`, `LNode`, `LPort`, `LEdge`, `LLabel`, `LGraphUtil`; `transform`: `ElkGraphImporter`, `ElkGraphLayoutTransferrer` | S1 |
| `alg::layered::components` | `ComponentsProcessor`, `SimpleRowGraphPlacer` | S1 |
| `alg::layered::intermediate` | `IntermediateProcessorStrategy`, `GraphTransformer` | S1 |
| `alg::layered::options` | `LayeredOptions`, `InternalProperties`, `Spacings` and the option enums | S1 |
| `java::lang` | `Math.max`/`min`, `Double.compare`, `Double.parseDouble`, `Integer.parseInt` as elkjs computes them; GWT's identity hash counter | S1 |
| `java::util::EnumSet` | ordinal-ordered enum sets | S1 |
| `trace::{dump, TracePolicy}` | the trace patch's graph dump from the port's graph, with the element ids of trace format 2 (`TraceId`: assigned by the importer and, for elements made while a processor runs, by the arena); the comparer's rule for the 21 out-of-range cases | S1 |
| `java::util::Random` | `java.util.Random` as GWT emulates it: Java's 48-bit generator; `nextInt(bound)` never draws twice | S0 |
| `java::util::{HashMap, HashSet}` | GWT's hash containers: string keys first in insertion order, then one chain per hash code in first-insertion order; `JavaHash` gives each key type GWT's `hashCode`/`equals` | S0 |
| `java::util::{LinkedHashMap, LinkedHashSet}` | insertion order, with GWT's iterator removal | S0 |
| `java::util::{sort, sort_range, sort_doubles, sort_ints}` | GWT's merge sort, calling the comparator exactly as elkjs does | S0 |
| `trace::{Json, compare_case, …}` | JSON with JavaScript's numbers and key order; the comparer that reports the first differing trace event (component, processor slot, processor) and field, then the result | S0 |

The library has no dependencies.

## Graph representation

Both graphs are arenas of plain structs addressed by typed indices, with no `Rc`, `RefCell` or
lifetimes between elements:

- `ElkGraph` holds every `ElkNode`, `ElkPort`, `ElkEdge`, `ElkLabel` and `ElkEdgeSection` of a
  layout (the root is `ElkNodeId(0)`); `ElkGraphUtil`'s operations are methods on it.
- `LGraphArena` holds every `LGraph` (the input graph and its components), `Layer`, `LNode`,
  `LPort`, `LEdge` and `LLabel`; `g[node]` is an `LNode`, `g[node].ports` a `Vec<PortId>`. Methods
  that change several elements in Java (`LNode.setLayer`, `LPort.setNode`, `LEdge.setSource`,
  `LEdge.reverse`) are methods of the arena that keep both sides' lists as Java does (removal is
  `List.remove(Object)`, the first occurrence). An element is never freed; one Java drops is only
  unlinked. Processors are `ILayoutProcessor`s taking `&mut LGraphArena` and a `GraphId`.
- Properties (`MapPropertyHolder`) are a struct with one `Option` slot per property id, in
  `graph::properties`. A Java property constant is a zero-sized marker type
  (`LayeredOptions::DIRECTION`, `InternalProperties::ORIGIN`) that names its slot and default, so
  `node.getProperty(LayeredOptions.PORT_CONSTRAINTS)` is
  `g[node].props.get(LayeredOptions::PORT_CONSTRAINTS)`. Two constants with one id
  (`CoreOptions.PADDING`, `LayeredOptions.PADDING`) share the slot and keep their own defaults, as
  in Java. `get` of a property whose default is a mutable object returns a copy and does not store
  it, which Java does; sites that change such a default in place, or where storing it is
  observable (`hasProperty` afterwards, `copyProperties`), use `get_mut`. `copyProperties` copies
  values; the one mutable value Java shares between holders that the ported code mutates, the
  random generator, is shared (`RandomRef`). A later slice that mutates another shared value
  (`GRAPH_PROPERTIES` and the like) after `ComponentsProcessor.split` must share it the same way.
- Object references in properties (`ORIGIN`, `COORDINATE_SYSTEM_ORIGIN`) are ids (`Origin`).
- **Identity hashes.** GWT gives an object its `$H` from a global counter at its first
  `hashCode()` call. Every element of both graphs carries an `IdentityHash`, and the ELK graph's
  nodes also one for their JSON object; ported code draws it where Java hashes the object (the
  importer's maps so far), from one counter per layout shared by both graphs
  (`java::lang::object`). elkjs's counter runs for the life of its JavaScript realm and also
  counts process-wide objects (enum constants) the first time they are hashed, so absolute values
  differ; the order of first calls, which is what decides the iteration order of a GWT hash
  container (one chain per identity-hashed key, in first-insertion order), is the one elkjs has:
  `tests/identity_hash.rs` checks it against the `$H` elkjs leaves in its output. Keys of a ported
  hash container that inherit `Object.hashCode()` must be built from these values
  (`HashKey::Identity`). The tests read the corpus with `zstd`, `tar` and `sha2`, at the
versions the workspace already pins.

## Porting rules

Every slice follows these; `tests/porting_rules.rs` checks the mechanical ones on every file under
`src/`.

1. **File layout mirrors the Java packages.** A class `org.eclipse.elk.<path>.<Class>` becomes
   `src/<path>/<class_in_snake_case>.rs`, so `org.eclipse.elk.alg.layered.p1cycles.GreedyCycleBreaker`
   is `src/alg/layered/p1cycles/greedy_cycle_breaker.rs` and `crate::alg::layered::p1cycles`. One
   Rust file per Java file; inner and anonymous classes stay in their outer class's file. Java
   library classes live under `src/java/` by their package (`java.util.HashMap` is
   `crate::java::util::HashMap`). Kegla's own code is never mixed into a translated file.
2. **Every translated file starts with ELK's header and a notice of translation**, the Java
   file's own copyright line or lines unchanged:

   ```rust
   // Copyright (c) 2010, 2015 Kiel University and others.
   //
   // This program and the accompanying materials are made available under the
   // terms of the Eclipse Public License 2.0 which is available at
   // http://www.eclipse.org/legal/epl-2.0.
   //
   // SPDX-License-Identifier: EPL-2.0
   //
   // Translated to Rust and modified by the Kegla authors, 2026, from Eclipse Layout Kernel
   // v0.11.0, plugins/org.eclipse.elk.alg.layered/src/org/eclipse/elk/alg/layered/p1cycles/
   // GreedyCycleBreaker.java. Changes: <what differs from a line-by-line translation>.
   ```

   A file translated from several Java files keeps every copyright line and names every file.
   Code derived from GWT keeps GWT's Apache-2.0 header instead (see `src/java/util/`).
3. **`float` is `f64`.** GWT computes Java `float` as a JavaScript number and never rounds to
   single precision, so no `f32` appears in the crate. A `float` *literal* keeps its single-precision
   value, because GWT folds it to the double of that value: `0.07f` is written
   `0.070_000_000_298_023_22 /* 0.07f */`, `1.6f` is `1.600_000_023_841_858`, as `elk-worker.js`
   has them. (`BarycenterHeuristic.RANDOM_AMOUNT / 2` appears there as `0.03500000014901161`.)
4. **The order of floating-point operations is kept**: the same operations in the same order as
   the Java, no algebraic rewriting, no `mul_add` (rule 1 of *Rules for the port* in
   `docs/flow.md`). `Math.max`/`Math.min` keep Java's (and JavaScript's) handling of `NaN` and
   `-0`, which Rust's `f64::max`/`min` do not; `(int)` of a double is `as i32` (saturating, `NaN`
   to 0).
5. **Ordered containers only.** Every `HashMap`, `HashSet`, `Maps.newHashMap`, `Sets.newHashSet`
   and `HashMultimap` of ELK becomes `crate::java::util::HashMap`/`HashSet` (a multimap: a
   `HashMap` of `HashSet`s), `LinkedHashMap`/`LinkedHashSet` and their Guava factories become
   `LinkedHashMap`/`LinkedHashSet`, at every site, whether or not its order seems to matter. A key
   type implements `JavaHash` with GWT's `hashCode()`: its own formula where the Java class
   overrides `hashCode()` (`Pair`, `KVector`, boxed numbers), `HashKey::Identity` with an id unique
   among the keys of the map where it inherits `Object.hashCode()` (nodes, ports, edges, enums).
   `std::collections::HashMap` and `HashSet` never appear in ported code. `TreeMap`/`TreeSet` with a
   comparator keep Java's rule that keys comparing equal are one key. `ArrayDeque` is `VecDeque`.
   Do not modify a container while iterating it, except through `retain` (GWT's `Iterator.remove`).
6. **GWT's sort only.** `Collections.sort`, `List.sort`, `Arrays.sort(Object[])` and
   `Stream.sorted` become `crate::java::util::sort` (or `sort_range`) with the comparator
   translated as written, including any state it keeps. Never `slice::sort*`: it calls the
   comparator in another sequence, and since Rust 1.81 it may panic on a comparator that is not a
   total order (it does on 139 of the 142 stateful cases of `tests/sort.rs`).
7. **`Random` draws in ELK's order.** One `Random` per layout from `elk.randomSeed`
   (`new Random(1)` for every FlowCraft call), passed where ELK passes it; every call ELK makes is
   made, including those whose result ELK ignores. `next_int_bounded` is GWT's `nextInt(bound)`,
   `next_float` returns the `f64` GWT computes.
8. **`int` does not wrap in elkjs.** GWT compiles Java `int` arithmetic to JavaScript numbers,
   truncated only by division and casts. Ported `int` arithmetic is `i32` with overflow checks on
   in tests (the dev profile has them); an overflow panic marks a place where Java and elkjs part,
   to be resolved for elkjs.
9. **Code inside `elkjs-exclude` regions is not ported** (debug output, `JsonAdapter`); elkjs does
   not contain it.
10. **Each slice ends with a test at 100% on the corpus**: the port's trace compared with the
    recorded one by `trace::compare_case`, event by event, then the result.

## Tests

`cargo test --locked -p kegla-elk` (about 5 minutes in the dev profile on an M-series Mac, most of
it the corpus: `tests/corpus.rs` lays every case out three times, `tests/end_to_end.rs`
once):

| Test | What it checks | Result |
| --- | --- | --- |
| `tests/random.rs` | 10⁶ draws of each of 26 methods (`next(1, 13, 24, 26, 27, 31, 32)`, `nextInt()`, `nextInt(bound)` for 13 bounds from 1 to 2³¹−1, `nextLong`, `nextBoolean`, `nextFloat`, `nextDouble`, and a mixed sequence of all of them) for 8 seeds, digested per case, against elkjs's compiled `Random` and against OpenJDK 25's | 208 cases, **208,000,000 draws, all equal to elkjs**; 181 cases equal to the JDK, and the 27 others are exactly those in which the JDK's `nextInt(bound)` rejected a draw (GWT never does) |
| `tests/sort.rs` | 321 sorts through elkjs's compiled `mergeSort`: lengths 0 to 40, 50, 63 to 65, 100, 127 to 129, 255, 1000 and 5 sub-ranges; comparators by keys with ties, by noise drawn per call, and by cached non-transitive decisions | **321 of 321 equal**: result, number of calls and the sequence of `(a, b)` pairs (66,913 calls) |
| `tests/hash_containers.rs` | 16 random sequences of 250 operations on elkjs's compiled `HashMap`, `HashSet`, `LinkedHashMap`, `LinkedHashSet`, with string, Integer, Double (`NaN`, `-0`, saturating values), ELK `Pair` and identity-hashed keys whose hash codes collide | **4,016 of 4,016 operations equal**, results and the 240 iteration orders |
| `tests/corpus.rs` | every case of all fourteen archives (the five sets and the FlowCraft-built graphs, `flowcraft` and `flowcraft-oob`) read and checked against `manifest.json` and `index.json`, every trace's shape and element ids (present, unique per kind in each event, incoming edges among the event's edges); **slice S1's acceptance**: the port lays out every case with the phases stood in for by the recorded states, loaded by element id (`tests/support/stub.rs`, below), and its slot -1 events (ids included), its result and its processor lists are compared with the recording; the graph transformer runs for real and its events are compared; a second run per case loads the state recorded after every processor that does not run; on the recorded traces, a missing or changed last event is a difference in every case (no case is exempt); one-ulp, element-id, missing-event, key-order and `$H` mutations of every tenth case. These check the harness (loader, dump, comparer, export on recorded layouts); no acceptance of a ported processor rests on a loaded state | **2,966 cases, 215,844 trace events**, 7,543 components, 20,224,299 element ids. **1. slot -1: 2,966 of 2,966 cases** (every component). **2. result: 2,966 of 2,966** (2,925 `elk.out.json` equal, 41 errors with elkjs's message), **0 cases paired by the recorded output** (328,339 recorded elements paired by id). **3. processor sequence: 2,966 of 2,966** (a prefix for the 41 failing components). Graph transformer at slot 0: 5,882 of 5,882 events equal; at the last slot, on the loaded state: 5,852 of 5,852; loaded states: 7,502 of 7,502 dump as recorded. Every state loaded: 2,966 of 2,966 cases, 196,567 loaded states all dumping as recorded, the result unchanged (18,515,224 elements paired by id, 860,962 made from `@` ids). 300 mutation checks; 2,966 trace end checks |
| `tests/end_to_end.rs` | **the port's acceptance, end to end**: `elk_js::layout`, the public entry point, with no observer, no stub and nothing loaded, on every case of all seven archives; the result written as `JSON.stringify` writes it (`Json::to_js_string`) against the recorded `elk.out.json` byte for byte, an error against `elk.err` (an elkjs error with that message); no case exempt. Also: polyline and spline routing return `ElkError::Unsupported` | **2,966 of 2,966 cases**: 2,925 `elk.out.json` equal byte for byte, 41 errors with elkjs's message; `protocol` 627, `stategraph` 635, `class` 551, `er` 551, `fallback` 544, `flowcraft` 29, `flowcraft-oob` 29, each all of its cases |
| `tests/corpus.rs`, traced | **the traced acceptance** (every slice's, S2 to S8, in one run): every processor of every component runs for real from the input (`Stub::real_everything`), the last graph transformer and the export included, with the generator the components share as the port leaves it; nothing is loaded; each event is compared with the recording, element ids included, and the port's own result with `elk.out.json`/`elk.err`; a layout elkjs throws in must throw in the same processor, for real, with elkjs's message; the real events per processor class must equal the recorded events per class (every recorded event computed for real); no pin, no exemption | **1. every recorded event real and equal, and the result equal: 2,966 of 2,966 cases, 7,543 of 7,543 components**, every case of every archive (`protocol` 627, `stategraph` 635, `class` 551, `er` 551, `fallback` 544, `flowcraft` 29, `flowcraft-oob` 29). **208,301 of 208,301 recorded processor events computed for real and equal**: `GraphTransformer` 11,734 (both slots), `EdgeAndLayerConstraintEdgeReverser` 7,543, `PartitionPreprocessor` 3,543, `SelfLoopPreProcessor` 3,726, `GreedyCycleBreaker` 7,543, `LabelDummyInserter` 5,298, `LayerConstraintPreprocessor` 7,543, `PartitionMidprocessor` 3,543, `NetworkSimplexLayerer` 7,543, `LayerConstraintPostprocessor` 7,543, `PartitionPostprocessor` 3,543, `LongEdgeSplitter` 7,543, `PortSideProcessor` 7,543, `PortListSorter` 7,543, `SortByInputModelProcessor` 6,255, `LayerSweepCrossingMinimizer` 13,497 (both), `SelfLoopPortRestorer` 3,726, `InLayerConstraintProcessor` 7,506, `LabelAndNodeSizeProcessor` 7,506, `InnermostNodeMarginCalculator` 7,506, `SelfLoopRouter` 3,726, `EndLabelPreprocessor` 1,158, `LabelDummySwitcher` 5,259, `LabelSideSelector` 5,278, **`BKNodePlacer` 4,790, `NetworkSimplexPlacer` 2,712**, `LayerSizeAndGraphHeightCalculator` 7,502, **`OrthogonalEdgeRouter` 7,502**, `LongEdgeJoiner` 7,502, `SelfLoopPostProcessor` 3,726, `ReversedEdgeRestorer` 7,502, `LabelDummyRemover` 5,257, `EndLabelSorter` 7,502, `EndLabelPostprocessor` 1,158. 3,760 components drew from the generator (2,667 first, 1,093 later): `GreedyCycleBreaker` 1,326 events, `LayerSweepCrossingMinimizer` 7,185, `OrthogonalEdgeRouter` 28. **2. layouts elkjs throws in: 41 of 41 throw in the same processor, for real, with elkjs's message** (37 in the greedy switch, `Cannot read properties of null (reading 'a')`; 2 in `LabelDummySwitcher`, `java.lang.IndexOutOfBoundsException: index (-5)` / `(-10) must not be negative`; 2 in `BKNodePlacer`, `java.lang.NullPointerException`). The 28 layouts whose last event elkjs computes from out-of-range reads: 28 of 28; the 31 layouts elkjs completes despite out-of-range reads: 31 of 31; `class` `gen/values/13`, whose first component's router draws for its third component (pinned from S4 to S7a): 1 of 1; `flowcraft-oob` `flowcraft/hubs/class/9/16` (`HyperEdgeSegmentSplitter` line 124): 1 of 1. The 7 layouts whose traces the Java oracle matches only with GWT's sort are among the equal ones. **3. result: 2,966 of 2,966** |
| `tests/node_label_variants.rs` (opt-in) | with `KEGLA_ELK_NODE_LABEL_CASES` and `KEGLA_ELK_NODE_LABEL_RECORDED` set: node-label variants of corpus inputs (`tests/oracle/node-label-variants.py`: every twelfth input, one or two labels per node, mostly reaching outside it, so node margins are above 0, which no corpus graph has), recorded with elkjs 0.11.1 by `docs/evidence/flow/elk-corpus/record.mjs`; each laid out traced, every processor for real and every event compared, ids included, and through `elk_js::layout` with no observer, its result compared byte for byte; without the variables it does nothing (the 157 MB of recordings are not in the repository) | measured on 2026-12-01 with every slice: **248 of 248 cases equal end to end**: every one of 15,880 recorded events computed for real and equal (390 of `BKNodePlacer`, 165 of `NetworkSimplexPlacer`, 555 of `OrthogonalEdgeRouter`), and `elk_js::layout`'s result byte for byte (244 layouts, 4 errors with elkjs's message); 2,962 recorded node margins above 0 |
| `tests/java_lang.rs` | `Math.max`, `Math.min`, `Double.compare` on all 441 pairs of 21 special values, `Double.parseDouble` and `Integer.parseInt` on 32 strings, against elkjs's compiled functions | all equal (`Integer.parseInt("-0")` is -0 in elkjs and 0 in an `i32`; equal as an int) |
| `tests/elkjs_import.rs` | 10 inputs the importer or the engine rejects and 2 graphs without nodes, against `elk.bundled.js` | 10 messages equal, 2 results equal |
| `tests/identity_hash.rs` | the `$H` elkjs leaves on node objects, relative to the root's, for 2 graphs | equal |
| `tests/porting_rules.rs` | headers, no `f32`, no `mul_add`, no std hash containers or sorts in `src/` | passes |
| unit tests in `src/` | containers, sort, `Random`, JSON parser, JavaScript number printing and property order, comparer, `parseDouble`, padding parsing, trace ids, `BinaryIndexedTree` inside and past the tree (elk-oob section 5, S1) | 36 pass |

**The stub.** `tests/support/stub.rs` is a `LayoutObserver` (the test-controller hooks of ELK
Layered): the port imports, configures and splits the graph and assembles the processors itself,
and the observer compares every event of a processor it lets run with the recording.
`Stub::real_everything()` lets every processor run, which is the traced acceptance. Its other
modes stand in for processors with recorded states, a harness feature kept from the slices
before S8: by default (S1) only the graph transformer at slot 0 runs, the recorded state before
the last graph transformer is loaded into the port's graph and that transformer runs on it (for
direction `RIGHT` the last state is loaded), so that the export runs on the recorded layout;
`Stub::real_through(n)` runs every slot up to `n`; `Stub::load_every_state()` loads the state
recorded after every processor that does not run, not only the last. For a failing layout the
stub raises elkjs's recorded error where elkjs threw, unless that processor runs for real, in
which case the layout fails with the port's own error.

**The random generator across components.** ELK lays the components out one after another with
one `Random` (`InternalProperties.RANDOM`, shared by `ComponentsProcessor.split`). Crossing
minimization (S4) draws from it in every component and reseeds it (`setSeed` with a `nextLong`
drawn at its start), so until S4 the generator reached the second and later components in another
state than elkjs's, and S2 and S3 took each component's starting state from the Java oracle (a
fixture, now removed with its tool). S5's processors and both node placers draw nothing; S6's
`SelfLoopRouter` draws only when its routing slot assigner breaks a cycle of self loops with
positive weights, which no corpus graph has. The edge router draws (`HyperEdgeCycleDetector`, when
it breaks cycles of routing segments with several candidates: 28 router runs of the corpus); with
it loaded, S4 to S7a had to pin `class` `gen/values/13`, whose first component's router changes
the third component's crossing minimization. In the traced acceptance every draw is the port's
own and every component of the corpus is equal.

Loading pairs elements by id (trace format 2, `docs/evidence/flow/elk-port/trace/README.md`,
"Element ids"): each recorded node, port, edge and label is the port's element with that id, or,
for the id of an element a processor made (`@<slot>.<k>`), a new element given that id; what the
state does not have is unlinked. Nothing comes from `elk.out.json`. The ids are the port's own:
`trace::dump::TraceId`, set by the importer (input id, `<edge id>>s`/`>t` for the ports it makes
per edge end) and by the arena for elements made while a processor runs (`begin_trace_slot`, the
same count elkjs's hook keeps), and dumped and compared in every event.

The 7 failing layouts whose traces the Java oracle matches only with GWT's sort (corpus README,
section 3), the acceptance cases for `ModelOrderPortComparator`
(`pick/5/partition-multi/{72,107,232,245,295,311}` and `pick/4/values/83`), are equal in S4 and
S5.

### Regenerating the fixtures

The fixtures under `tests/fixtures` (about 250 KB) were written on 2026-11-30 with Node 25.7.0,
elkjs 0.11.1 (`lib/elk-worker.js`, sha256 checked by the scripts) and OpenJDK 25.0.5; the tests
only read them. From `tests/oracle`:

```sh
W=/path/to/scratch; (mkdir -p $W && cd $W && npm pack elkjs@0.11.1 && tar -xzf elkjs-0.11.1.tgz)
java RandomOracle.java > ../fixtures/random-java.json                                  # 2 s
node gwt-random.mjs $W/package/lib/elk-worker.js > ../fixtures/random-gwt.json         # 3 min
node gwt-sort.mjs $W/package/lib/elk-worker.js > ../fixtures/sort-gwt.json
node gwt-hash.mjs $W/package/lib/elk-worker.js > ../fixtures/hash-gwt.json
node gwt-lang.mjs $W/package/lib/elk-worker.js > ../fixtures/lang-gwt.json
node elkjs-import.mjs $W/package/lib/elk.bundled.js > ../fixtures/elkjs-import.json
node elkjs-hash.mjs $W/package/lib/elk.bundled.js > ../fixtures/elkjs-hash.json
```

The scripts load `elk-worker.js` into a fresh V8 context and call its compiled functions
(`Random_0`, `$nextInternal`, `$nextInt`, `$nextLong`, `$nextDouble`, `mergeSort`, `HashMap`,
`HashSet`, `LinkedHashMap`, `LinkedHashSet`, `Pair`). GWT pruned `nextInt()` and `next(bits)` from
the bundle; those two are written from GWT 2.11.0's `Random.java` on top of the compiled
`$nextInternal`.

## What GWT changes, as established

From GWT 2.11.0's sources (`AbstractHashMap`, `InternalHashCodeMap`, `InternalStringMap`,
`LinkedHashMap`, `Arrays`, `Random`), `elk-worker.js`, and the tests above:

- **Hash containers.** String keys live in a JavaScript `Map` keyed by the text and iterate
  first. Every other key lives in the chain of its `hashCode()`; chains iterate in the order their
  hash code first got an entry since the chain last became empty, entries within a chain in
  insertion order. Putting a present key keeps its place and its key object. GWT's `Double` is a
  JavaScript number: `hashCode()` is `(int) value` (so 1.25 and 1.75 share a chain with Integer 1),
  `equals()` is `===` (`0.0` equals `-0.0`, `NaN` equals nothing). `Boolean` hashes to 1231/1237.
- **Iterator removal.** The entry-set iterator looks ahead, so `Iterator.remove()` after the last
  entry of a chain does not step back. With a `NaN` key, which `remove(key)` cannot find, an entry
  in the middle of a chain is visited twice; in a `LinkedHashMap` the entry leaves the order but
  stays in the map and in `size()`. Both reproduced.
- **Sort.** Runs under 7 by insertion with `compare(earlier, later)`, top-down halves, merge
  skipped when `compare(left.last, right.first) <= 0`; `Arrays.sort(double[])` is JavaScript's
  sort with `Double.compare`.
- **Random.** The state step equals Java's. `nextInt(bound)` with a bound that is not a power of
  two returns `next(31) % bound` and never rejects: the JDK rejects with probability
  `(2³¹ mod bound) / 2³¹` per call, which happened once in 10⁶ draws of `nextInt(1000)` for 3 of 8
  seeds. `nextFloat` and `nextBoolean` are inlined at ELK's call sites as
  `$nextInternal(r, 24) * 2^-24` and `$nextInternal(r, 1) != 0`.
- **Float literals** are folded to their single-precision value (rule 3), which corrects the
  scoping's §5 ("`0.07f` is `0.07`").
- **Exceptions.** A Java exception reaches JavaScript as an `Error` whose `message` is
  `<class name>: <message>` (`Throwable.toString()`); class names survive in `elk.bundled.js`
  (`tests/elkjs_import.rs`).
- **JSON.** `JSONObject.put(key, null)` sets the key to `undefined`, which `JSON.stringify` leaves
  out, so an input's `logging` key is gone from elkjs's result. A JSON number is read only where
  it is a number (`"width": "10"` is width 0); option values that are numbers or booleans are
  turned into text the JavaScript way (`'' + value`).
- **`int`.** `Integer.parseInt("-0")` is -0, a JavaScript number; it behaves as 0 everywhere an
  `int` is used.

## Not measured

- **`nextGaussian`.** GWT pruned it from elkjs and no reached ELK code calls it, so `Random` has
  none. GWT's source computes it with `Math.log`, and V8's `Math.log` (Node 25.7.0) is not Java's
  `StrictMath.log`: on 10⁶ arguments in (0, 1) they differ in 16,533, V8 and `libm` 0.2.16 in
  23,773, `StrictMath` and `libm` in 19,650, V8 and macOS's `log` in 68,363; Java's and the
  GWT-source sequences part at the 19th value of seed 1. A slice that needs it must first choose
  its reference.
- `Random()` seeded from the clock (ELK uses it only for `elk.randomSeed` 0, which FlowCraft never
  passes) and `nextBytes`: not implemented.
- `TreeMap`, `TreeSet`, `TreeMultimap` (3 + 1 reached sites, e.g. `CrossingsCounter`'s
  `TreeSet` by port position), `EnumMap`, `EnumSet`, `ArrayDeque`, `PriorityQueue`: GWT's versions
  not compared with elkjs. Their order is defined by the comparator, the ordinal or the
  operations; not tested.
- Guava's `HashMultimap`, `LinkedHashMultimap`, `ArrayListMultimap` as guava-gwt 31.1 builds them:
  assumed to be GWT `HashMap`/`LinkedHashMap` of GWT collections, not read or tested.
- `HashKey::Identity` never sharing a chain with a `HashKey::Code` key: true when a map holds keys
  of one class; not checked site by site. Mixed-class maps with `$H` values equal to Integer keys
  are modelled only by giving the object its recorded `$H` as a `Code`, as `tests/hash_containers.rs`
  does.
- Changing a container while iterating it (JavaScript's live `Map` iteration): not modelled.
- `Stream.sorted` reaching `mergeSort`: read from GWT's source, not traced in `elk-worker.js`.
- Lone UTF-16 surrogates in JSON strings: the parser replaces them with U+FFFD; whether the corpus
  has any was not checked (every file parsed).
- Resolved in S1: an error message must equal elkjs's (`ElkError::message`, compared exactly).
- Resolved in S4: the last trace event of the failing layouts that elkjs computes from
  out-of-range reads (21 generated, 5 + 2 FlowCraft-built) is computed by the port and equal, so
  S1's exemption for the 21 (`TracePolicy::LastRecordedEventExempt`, `OUT_OF_RANGE_READ_INPUTS`)
  is removed: every trace is compared exactly.
- Resolved with trace format 2: S1's acceptance 2 no longer rests on the recorded output (in
  format 1, 498 cases took the pairing of indistinguishable parallel edges and equal-text labels
  from `elk.out.json`). Every recorded element is paired by id.
- Loading a state sets structure and geometry only. Properties a real processor left on the
  elements (`REVERSED`, `ORIGIN` of dummies, the self-loop holders, …) stay as they were, and a
  loaded dummy has none. S2's `PartitionPostprocessor` and `ReversedEdgeRestorer` read only
  `PARTITION_DUMMY` and `REVERSED`, which in the reached code only S2's processors (and
  `LEdge.reverse`) write, and only on elements the real prefix made or kept; that is read from
  the Java source, and their runs on the loaded states are equal, but a run of the whole chain
  for real (S3 to S9) is the test that settles it. Since S8 with S7b the whole chain runs for
  real in every component, and every event and result is equal: settled.
- The identity hashes S2's hash containers draw (`PartitionPreprocessor`'s BFS set,
  `PartitionMidprocessor`'s multimap, the self-loop holder's port map and edge sets) are drawn
  where Java hashes; their values are not compared with elkjs's (no trace records them), only the
  iteration orders they decide, through the events.
- The random generator's state after a component's last processor is not recorded. Since S8
  the port's generator is its own through every processor that draws (the node placers draw
  nothing), and every component of the corpus is equal.
- S4's paths no FlowCraft input reaches (north/south port dummies, in-layer successor
  constraints and layout units, external port dummies, `PortConstraints.FIXED_ORDER` before
  crossing minimization, `SelfLoopDistributionStrategy` other than `NORTH`,
  `SelfLoopOrderingStrategy` other than `STACKED`, `GroupOrderStrategy.ENFORCED`,
  `OrderingStrategy.PREFER_EDGES`/`PREFER_NODES`, the one-sided greedy switch) are translated
  but not exercised by the corpus. `GreedyPortDistributor` switches ports only where the
  barycenter run transferred no order (every run's count `NaN`, or no crossings with model order
  kept), since the transfer fixes every node's port order. The corpus reaches its switches only
  in `flowcraft-oob`'s `stategraph/e/6451`, which throws later in the same greedy switch run: the
  port throws there with elkjs's message, but no event records the switched ports, so they are
  not compared.
- The identity hashes S4's hash containers draw (the model order comparators' maps of decisions,
  `TARGET_NODE_MODEL_ORDER`, the greedy switch's port and adjacency maps, the minimizer's set of
  graphs) are drawn where Java hashes; only the comparators' sets are iterated, and their order
  decides nothing but the order of later additions to other sets.
- Options: only the 25 FlowCraft passes are applied; values outside the ones FlowCraft uses that
  select an unported phase are rejected, others (such as direction `LEFT`) are applied but not
  tested beyond the graph transformer.
- Java-semantics helpers not compared with elkjs on their own (only through the corpus):
  `DoubleMath.fuzzyEquals` and ELK's fuzzy comparisons, `Math.round` (`java::lang::math`),
  `TreeSet`/`TreeMap` with a comparator, `ArrayDeque`, `PriorityQueue`.
- `LongEdgeJoiner` (S3) runs after the edge router and reads `JUNCTION_POINTS`, which the router
  sets and the trace does not record, and `UNNECESSARY_BENDPOINTS` (default `false`). Since S8 it
  runs for real after the router (7,502 events), but the router makes no junction point in the
  corpus (S8's paragraph above), so its joining of junction points runs only on empty lists; a
  junction point would show in `elk.out.json`, which is compared.
- The S3 processors that read properties: `NetworkSimplexLayerer` (`THOROUGHNESS`,
  `PRIORITY_SHORTNESS`, defaults), `LayerConstraintPostprocessor` (`LAYERING_LAYER_CONSTRAINT`,
  `HIDDEN_NODES`, `ORIGINAL_OPPOSITE_PORT`), `LongEdgeSplitter` (`EDGE_THICKNESS`, the long edge
  properties), `PortSideProcessor` (`PORT_CONSTRAINTS`, `PORT_DUMMY`), `PortListSorter`
  (`PORT_CONSTRAINTS`, `PORT_SORTING_STRATEGY`, `PORT_INDEX`, `REVERSED`) all run in the real
  prefix, so they read what the port's own earlier processors set, not a loaded state. The
  branches no FlowCraft input reaches (layer constraints `FIRST`/`LAST`/`*_SEPARATE`, hidden
  nodes, port dummies, `FIXED_ORDER` ports with indices, `PORT_DEGREE` sorting) are translated
  but not exercised by the corpus. `PortListSorter`'s `findPortSideRange` reads the side of the
  port at `lowIdx` in its second loop, as ELK does, so the range it reverses runs from the
  side's first port to the list's second-to-last port (when that spans at least three ports).
  The corpus reaches it: after `PortListSorter`, 4,649 of 207,054 nodes in 1,465 cases have four
  or more west ports (counted on the recorded traces); no node has a south port.
- The error paths of S3 (`LayerConstraintPostprocessor`'s two UnsupportedConfigurationExceptions,
  which need the node's designation and are unsupported errors here, and `PortListSorter`'s
  IllegalStateException for a port without a side) are not reached by the corpus.
- The identity hashes `NetworkSimplexLayerer`'s node map draws are drawn where Java hashes; the
  map is only read, so no order depends on them.
- S5's paths no FlowCraft input reaches are translated but not exercised by the corpus: node
  labels placed by the size calculation (FlowCraft sets no `nodeLabels.placement`, so a node
  label's location is `UNDEFINED` and it is skipped; `NodeMarginCalculator` would still count
  it, but no node of the corpus has labels), port labels (the importer makes ports without
  labels, so every port label cell is empty and every label placement loop skips its port;
  `RectangleStripOverlapRemover` runs, on no rectangles, for every side with more than two
  northern or southern ports), size constraints (none: every node keeps its size, and the cell
  system's minimum sizes are computed but not used), `FIXED_POS`/`FIXED_RATIO` ports, port
  border offsets, `PORTS_OVERHANG`, alignments other than `DISTRIBUTED`, external port dummies,
  comment boxes, compound nodes, edge end labels in the margins (`InnermostNodeMarginCalculator`
  excludes them, so the edge adapters and the self-loop holder's port map are never asked).
  What the corpus exercises: free port placement on all four sides with `DISTRIBUTED`
  alignment, the single port centred, ports squeezed onto a side too short for them (for
  example 7 western ports on a node 56 high, placed 7 apart), the cell layout of the node
  container, and margins of 0; the opt-in node-label variants add margins above 0 from node
  labels (248 of 248 equal, measured once; the recordings are not kept in the repository).
- The properties S5's processors read that the trace does not record: `PORT_CONSTRAINTS`,
  `NODE_SIZE_CONSTRAINTS`, `NODE_SIZE_OPTIONS`, `NODE_SIZE_MINIMUM`, `PORT_LABELS_PLACEMENT`,
  `NODE_LABELS_PLACEMENT`, `PORT_LABELS_TREAT_AS_GROUP`, the port alignments,
  `PORT_BORDER_OFFSET`, `PORT_RATIO_OR_POSITION`, `COMPOUND_NODE`, `INSIDE_CONNECTIONS`,
  `INSIDE_SELF_LOOPS_ACTIVATE`, `TOPDOWN_LAYOUT`, `SPACING_INDIVIDUAL`, the graph's
  `DIRECTION`, `NODE_SIZE_FIXED_GRAPH_SIZE`, `GRAPH_PROPERTIES`, the label, label-label,
  port-port and label-port spacings, `NODE_LABELS_PADDING`, `SPACING_PORTS_SURROUNDING`,
  `EDGE_LABELS_PLACEMENT`, `TOP_COMMENTS`/`BOTTOM_COMMENTS`, `SELF_LOOP_HOLDER`, `PORT_DUMMY`.
  Both processors run in the real prefix, so they read what the port's own earlier processors
  and importer left, not a loaded state; none of S5's processors is tested only on a loaded
  state, and none is provisional.
- `getProperty` of a `Cloneable` default stores the default on the holder in Java and in elkjs
  (GWT's `ElkReflect` clones `EnumSet`, `KVector`, `ElkPadding`, `ElkMargin`). S5's code does the
  same where it reads one (the node's `NODE_SIZE_CONSTRAINTS`, `NODE_SIZE_OPTIONS`,
  `PORT_LABELS_PLACEMENT`, `NODE_LABELS_PLACEMENT`, `NODE_SIZE_MINIMUM`; the graph's
  `NODE_LABELS_PADDING`, `SPACING_PORTS_SURROUNDING`, `GRAPH_PROPERTIES`, `PORT_LABELS_PLACEMENT`), since a later
  `hasProperty` or `copyProperties` could see it. Earlier slices' `get` of such defaults does not
  store; no trace records properties, so neither is compared.
- The size calculation sets each port's `id` (its volatile id) to its index among its node's
  ports, as Java does; a later processor that reads `LPort.id` without setting it first sees
  that value. The stub's loaded states do not set it.
- The port-side cache (`LNode.cachePortSides`, stale after `SelfLoopPortRestorer` adds ports) is
  not read in S5: the size calculation groups a node's ports by `getSide()` over `getPorts()`,
  in elkjs as in Java. S6's processors do not read it either (`EndLabelPreprocessor` filters `getPorts(side)`). `NetworkSimplexPlacer` (S7b) reads it in `markCrossingEdges` (and, for flexible nodes and north/south ports, which no FlowCraft graph has, elsewhere) and reproduces it stale; reading fresh sides would change 90 cases (S7b, above).
- What S6's corpus run exercises, and what it does not (read from the code and the options; the
  paths not reached are translated but not compared). Every self loop of a FlowCraft graph has
  its own two ports, which `PortSideAssigner` puts on the northern side
  (`edgeRouting.selfLoopDistribution` is `NORTH`; FlowCraft sets neither it nor
  `selfLoopOrdering`, and the port rejects both options), so every self hyper loop is one-sided
  and northern, the label placer only centres labels on the northern side, and nested `STACKED`
  loops give the routing slot assigner an acyclic crossing graph: its cycle breaker draws from
  the generator in none of the 3,726 `SelfLoopRouter` runs (no event of the corpus records a
  draw there), and the two-, three- and four-sided routes, the other label alignments and
  `SEQUENCED` ordering are not reached. No variant test can reach them without accepting options
  FlowCraft never passes. `LabelDummySwitcher` runs only `MEDIAN_LAYER` (FlowCraft sets no
  `centerLabelPlacementStrategy`), so layer widths are never computed. `LabelSideSelector` runs
  `SMART_UP` (the graphs laid out `DOWN`, whose transposition turns the default `SMART_DOWN`
  around) and `SMART_DOWN` (`RIGHT`); no label is inline (`edgeLabels.inline` is `false` or
  unset), so no `INLINE` side. `EndLabelPreprocessor` runs before `LabelSideSelector`, so every
  end label's side is still `UNKNOWN` there and only the "below" placements are reached; its
  overlap removal runs. `EndLabelSorter` sorts a port's labels only when two or more of its edges
  have end labels there, and the importer makes one port per edge end: it sorts nothing in the
  corpus (its 7,501 events equal their input) and no FlowCraft graph can reach its sorting.
  `SelfLoopRouter`'s bend points and self loop label positions appear first in
  `SelfLoopPostProcessor`'s event, where they are compared (3,726 events), on the loaded state.
- The opt-in node-label variants (`tests/node_label_variants.rs`) run every processor for real;
  node labels change the margins `SelfLoopRouter`, `EndLabelPreprocessor`, both node placers and
  the edge router start from.
- The properties S6's late processors read that the trace does not record, all left by the real
  prefix on elements the loaded states keep: `LabelDummyRemover` reads `ORIGIN`,
  `REPRESENTED_LABELS` and `LABEL_SIDE` of label dummies, `EDGE_THICKNESS`, `EDGE_LABELS_INLINE`,
  the graph's `SPACING_EDGE_LABEL`, `SPACING_LABEL_LABEL`, `DIRECTION` and `EDGE_ROUTING`, and
  through `LongEdgeJoiner.joinAt` `JUNCTION_POINTS` (empty on the loaded state, as for
  `LongEdgeJoiner`); `EndLabelSorter` reads `END_LABELS`, `END_LABEL_EDGE` and
  `EDGE_LABELS_PLACEMENT`, and sets the `id` of nodes and ports itself; `EndLabelPostprocessor`
  reads `END_LABELS` (the cells' rectangles and alignments, from `EndLabelPreprocessor`);
  `SelfLoopPostProcessor` reads `SELF_LOOP_HOLDER` (the hidden self loops, their ports, the bend
  points and label boxes `SelfLoopRouter` computed). They run for real after either node placer
  and the edge router, so they read what the port's own processors left.
  The properties S6's prefix processors read are
  set by the port's own earlier processors; the two that read `LPort.id` set it first, as Java
  does (`SelfLoopRouter` in its routing director, `EndLabelPreprocessor` per node).
- The identity hashes S6 draws (the self hyper loops in `RoutingSlotAssigner`'s maps, the ports
  of `END_LABELS`, the edges of `EndLabelSorter`'s groups) are drawn where Java hashes; only the
  `END_LABELS` map is iterated (`EndLabelPostprocessor`), and the order of its cells decides
  nothing, since each label is in one cell.
- The properties S7b's processors read that the trace does not record, all set by the port's own
  importer, configurator and earlier processors: `SPACINGS`, `NODE_PLACEMENT_FAVOR_STRAIGHT_EDGES`,
  `THOROUGHNESS`, `PRIORITY_STRAIGHTNESS`, `PORT_CONSTRAINTS`, the node flexibility and its
  default, `SPACING_INDIVIDUAL`, `SPACING_PORT_PORT`, `SPACING_PORTS_SURROUNDING` (stored on the
  node or graph when read, as Java's `getProperty` stores a `Cloneable` default),
  `NODE_LABELS_PLACEMENT`, `PORT_DUMMY`. The placer sets the volatile `id` of every node and edge
  in the layers, as Java does. The identity hashes the placer's port map draws are drawn where
  Java hashes; the map is only looked up.
- The identity hashes S7a draws (the marked edges, `getBlocks`'s roots, the finished blocks, the
  class graph's sinks) are drawn where Java hashes; `getBlocks`'s map and the class graph are
  iterated, and with one identity hash per object a GWT hash container iterates in insertion
  order, so their values decide nothing here.
- `NeighborhoodInformation.buildFor` sets every layer's and node's `id` (its volatile id) to its
  running index, as Java does; the late processors see those values (the edge router reads no
  `id`). The node placer reads no port-side cache and no `LPort.id`.
- `BKNodePlacer`'s `favorStraightEdges` and `LayerSizeAndGraphHeightCalculator`'s
  `SPACING_PORTS_SURROUNDING` (stored on the graph where it is read, a `Cloneable` default, on the
  unreached external-port path) are read as Java reads them; no trace records properties.
- Anything on Windows, Linux or x86-64; release-profile timings.
