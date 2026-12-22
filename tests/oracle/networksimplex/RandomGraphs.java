// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0
//
// Arkush's own code: writes tests/fixtures/networksimplex/random.json (see capture.sh).

import java.util.ArrayList;
import java.util.List;

import org.eclipse.elk.alg.common.networksimplex.NEdge;
import org.eclipse.elk.alg.common.networksimplex.NGraph;
import org.eclipse.elk.alg.common.networksimplex.NNode;
import org.eclipse.elk.alg.common.networksimplex.NetworkSimplex;
import org.eclipse.elk.alg.common.networksimplex.NsCapture;

/**
 * Random acyclic NGraphs run through the Java oracle's NetworkSimplex. tests/networksimplex.rs
 * builds the same graphs with the same generator (SplitMix64, below) and compares the digest of
 * every run.
 *
 * <p>Graph k of seed s draws from {@code SplitMix64(s ^ (k * 0x9E3779B97F4A7C15))}. Shapes: small,
 * medium, large (40 to 160 nodes, so subtrees are removed), trees with a few extra edges,
 * multi-edges between 2 to 6 nodes, several components with isolated nodes, dense, and graphs with
 * weights up to 10^9 with fractions (cut values large enough that the order of floating-point
 * operations shows past FUZZY_ST_ZERO). Edges join two
 * different nodes and point from the lower to the higher rank of a random permutation, so the
 * graph is acyclic; parallel edges and ties are common. Weights include ELK's 0, 0.1, 4, 10000,
 * 20000 and fractions; deltas 0 to 499. Every graph goes through {@code isAcyclic} and
 * {@code makeConnected} (which joins the components through a root), then {@code execute} with a
 * random iteration limit (from 0 to unlimited, ELK's 28·⌊√n⌋ and 7·n among them), balancing on or
 * off, and a random previous layering or none; one graph in six then gets new weights on a third
 * of its edges and runs again on the same graph.
 *
 * <p>A run that throws (with weights this large, a rounding error can leave a negative cut value
 * with no edge to enter the tree, and {@code exchange} dereferences null) ends the graph.
 *
 * <p>The digest is FNV-1a over 64-bit words: isAcyclic, whether a root was made, then after each
 * run whether it finished (1) or threw (0), the node count and per node of {@code graph.nodes} its creation number, layer, outgoing and
 * incoming edges (length, then creation numbers), then per edge in creation order source, target,
 * delta and the bits of the weight.
 *
 * usage: java -cp <oracle classes>:<jars>/lib-unsigned/* RandomGraphs.java <seed> <count>
 */
public class RandomGraphs {

    static final class SplitMix64 {
        long state;

        SplitMix64(final long seed) {
            state = seed;
        }

        long next() {
            long z = (state += 0x9E3779B97F4A7C15L);
            z = (z ^ (z >>> 30)) * 0xBF58476D1CE4E5B9L;
            z = (z ^ (z >>> 27)) * 0x94D049BB133111EBL;
            return z ^ (z >>> 31);
        }

        int below(final int n) {
            return (int) Long.remainderUnsigned(next(), n);
        }

        int range(final int lo, final int hi) {
            return lo + below(hi - lo + 1);
        }
    }

    static final double[] WEIGHTS = { 0, 0.1, 1, 1, 1, 2, 4, 10000, 20000, 0.5, 1.5, 3 };

    static double weight(final SplitMix64 r) {
        int k = r.below(14);
        if (k < WEIGHTS.length) {
            return WEIGHTS[k];
        }
        return k == 12 ? r.below(1000) / 7.0 : r.below(100) / 10.0;
    }

    /** Weights whose cut values reach 10^11 with fractions, so that rounding exceeds FUZZY_ST_ZERO. */
    static double bigWeight(final SplitMix64 r) {
        switch (r.below(4)) {
        case 0:
            return 1e9 + r.below(1000) / 7.0;
        case 1:
            return r.below(1000) / 3.0;
        case 2:
            return 0.1 * r.below(30);
        default:
            return 123456789.0 / (r.below(97) + 1);
        }
    }

    static int delta(final SplitMix64 r) {
        int k = r.below(10);
        switch (k) {
        case 0:
            return 0;
        case 6:
            return 2;
        case 7:
            return 3;
        case 8:
            return r.below(100);
        case 9:
            return r.below(500);
        default:
            return 1;
        }
    }

    static long fnv(final long h, final long w) {
        return (h ^ w) * 0x100000001b3L;
    }

    static long word(final long h, final int v) {
        return fnv(h, v & 0xffffffffL);
    }

    /** The state after a run; nodes and edges by creation number (their {@code id}). */
    static long state(long h, final NGraph graph, final List<NEdge> allEdges) {
        h = word(h, graph.nodes.size());
        for (NNode n : graph.nodes) {
            h = word(h, n.id);
            h = word(h, n.layer);
            h = word(h, n.getOutgoingEdges().size());
            for (NEdge e : n.getOutgoingEdges()) {
                h = word(h, e.id);
            }
            h = word(h, n.getIncomingEdges().size());
            for (NEdge e : n.getIncomingEdges()) {
                h = word(h, e.id);
            }
        }
        h = word(h, allEdges.size());
        for (NEdge e : allEdges) {
            h = word(h, e.source.id);
            h = word(h, e.target.id);
            h = word(h, e.delta);
            h = fnv(h, Double.doubleToRawLongBits(e.weight));
        }
        return h;
    }

    /** Draws the options and runs; false when the run threw (its state is still digested). */
    static boolean run(final SplitMix64 r, final NGraph graph) {
        int n = graph.nodes.size();
        int iter;
        switch (r.below(6)) {
        case 1:
            iter = 28 * (int) Math.sqrt(n);
            break;
        case 2:
            iter = 7 * n;
            break;
        case 3:
            iter = r.below(3);
            break;
        case 4:
            iter = r.range(3, 30);
            break;
        default:
            iter = Integer.MAX_VALUE;
        }
        boolean balance = r.below(2) == 0;
        int[] prev = null;
        if (r.below(4) == 0) {
            prev = new int[r.below(2 * n + 2)];
            for (int i = 0; i < prev.length; i++) {
                prev[i] = r.below(10);
            }
        }
        try {
            NetworkSimplex.forGraph(graph).withIterationLimit(iter).withPreviousLayering(prev)
                    .withBalancing(balance).execute();
            return true;
        } catch (RuntimeException e) {
            NsCapture.reset();
            return false;
        }
    }

    /** Graph k of the seed: its digest; {@code stats} counts shape, nodes, edges, runs. */
    static long graph(final long seed, final int k, final long[] stats) {
        SplitMix64 r = new SplitMix64(seed ^ (k * 0x9E3779B97F4A7C15L));
        int shape = r.below(8);
        int n;
        switch (shape) {
        case 0:
            n = r.range(1, 12);
            break;
        case 1:
            n = r.range(13, 39);
            break;
        case 2:
            n = r.range(40, 160);
            break;
        case 3:
            n = r.range(2, 120);
            break;
        case 4:
            n = r.range(2, 6);
            break;
        case 5:
            n = r.range(2, 60);
            break;
        case 7:
            n = r.range(5, 60);
            break;
        default:
            n = r.range(2, 20);
        }
        NGraph graph = new NGraph();
        List<NNode> nodes = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            nodes.add(NNode.of().id(i).create(graph));
        }
        int[] rank = new int[n];
        for (int i = 0; i < n; i++) {
            rank[i] = i;
        }
        for (int i = n - 1; i > 0; i--) {
            int j = r.below(i + 1);
            int t = rank[i];
            rank[i] = rank[j];
            rank[j] = t;
        }
        // component of each node (shape 5 only; one component otherwise)
        int comps = shape == 5 ? r.range(2, 6) : 1;
        List<List<Integer>> members = new ArrayList<>();
        for (int c = 0; c < comps; c++) {
            members.add(new ArrayList<>());
        }
        int[] comp = new int[n];
        for (int i = 0; i < n; i++) {
            comp[i] = comps == 1 ? 0 : r.below(comps);
            members.get(comp[i]).add(i);
        }
        List<int[]> pairs = new ArrayList<>();
        if (n >= 2) {
            int m;
            switch (shape) {
            case 2:
                m = r.range(n - 1, 3 * n);
                break;
            case 3:
                for (int i = 1; i < n; i++) {
                    pairs.add(new int[] { i, r.below(i) });
                }
                m = r.below(n / 4 + 1);
                break;
            case 4:
                m = r.range(1, 40);
                break;
            case 6:
                m = r.range(n, n * (n - 1) / 2 + n);
                break;
            case 7:
                m = r.range(n, 3 * n);
                break;
            default:
                m = r.below(3 * n);
            }
            for (int i = 0; i < m; i++) {
                int a = r.below(n);
                List<Integer> same = members.get(comp[a]);
                if (same.size() < 2) {
                    continue;
                }
                int b = same.get(r.below(same.size() - 1));
                if (b == a) {
                    b = same.get(same.size() - 1);
                }
                pairs.add(new int[] { a, b });
            }
        }
        List<NEdge> edges = new ArrayList<>();
        for (int[] p : pairs) {
            int s = rank[p[0]] < rank[p[1]] ? p[0] : p[1];
            int t = s == p[0] ? p[1] : p[0];
            edges.add(NEdge.of().id(edges.size()).weight(shape == 7 ? bigWeight(r) : weight(r)).delta(delta(r))
                    .source(nodes.get(s)).target(nodes.get(t)).create());
        }
        long h = 0xcbf29ce484222325L;
        h = word(h, graph.isAcyclic() ? 1 : 0);
        NNode root = graph.makeConnected();
        h = word(h, root != null ? 1 : 0);
        if (root != null) {
            root.id = n;
            for (NEdge e : root.getOutgoingEdges()) {
                e.id = edges.size();
                edges.add(e);
            }
        }
        boolean ok = run(r, graph);
        h = word(h, ok ? 1 : 0);
        h = state(h, graph, edges);
        int runs = 1;
        if (ok && r.below(6) == 0) {
            for (NEdge e : edges) {
                if (r.below(3) == 0) {
                    e.weight = shape == 7 ? bigWeight(r) : weight(r);
                }
            }
            ok = run(r, graph);
            h = word(h, ok ? 1 : 0);
            h = state(h, graph, edges);
            runs++;
        }
        if (!ok) {
            stats[11]++;
        }
        stats[shape]++;
        stats[8] += graph.nodes.size();
        stats[9] += edges.size();
        stats[10] += runs;
        return h;
    }

    public static void main(String[] args) {
        long seed = Long.parseLong(args[0]);
        int count = Integer.parseInt(args[1]);
        long[] stats = new long[12];
        StringBuilder sb = new StringBuilder();
        for (int k = 0; k < count; k++) {
            NsCapture.reset();
            long h = graph(seed, k, stats);
            sb.append(k == 0 ? "" : ",").append(k % 8 == 0 ? "\n" : "").append('"')
                    .append(String.format("%016x", h)).append('"');
        }
        System.out.println("{\"seed\":" + seed + ",\"count\":" + count + ",\"shapes\":["
                + stats[0] + "," + stats[1] + "," + stats[2] + "," + stats[3] + "," + stats[4] + ","
                + stats[5] + "," + stats[6] + "," + stats[7] + "],\"nodes\":" + stats[8] + ",\"edges\":"
                + stats[9] + ",\"runs\":" + stats[10] + ",\"threw\":" + stats[11] + ",\"digests\":[" + sb + "\n]}");
    }
}
