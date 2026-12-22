// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0
//
// Arkush's own code: the capture hook for tests/networksimplex.rs. capture.patch calls it from
// NetworkSimplex.execute and NGraph.makeConnected of the Java oracle.

package org.eclipse.elk.alg.common.networksimplex;

import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;

/**
 * Records every call of {@code NetworkSimplex.execute} and {@code NGraph.makeConnected}: the graph
 * as the call receives it, the options, and what the caller can read afterwards.
 *
 * <p>The graph is written in its canonical form: nodes by their position in {@code graph.nodes},
 * edges numbered by first appearance in the outgoing lists of the nodes in that order (the order
 * {@code NetworkSimplex.initialize} collects them in), so sources never decrease. {@code "n"} is
 * the node count, {@code "deg"} the out-degree per node (it gives each edge's source), and per edge
 * {@code "t"} its target minus its source, {@code "w"} its weight and {@code "d"} its delta.
 * Creating the nodes in order and the edges by number reproduces every outgoing list and every
 * incoming list that is ascending; {@code "in"} maps a node to its incoming list where that is not. A graph
 * equal to the previous call's graph afterwards (same object, same canonical form) is written as
 * {@code "same"}, so that the test continues on its own graph.
 *
 * <p>Afterwards: {@code "layer"} per node of {@code graph.nodes} (execute only), {@code "order"} the
 * input positions of {@code graph.nodes} when they moved, {@code "root"} whether makeConnected made a
 * root, and {@code "h"}, FNV-1a over the whole state the caller can see (see {@link #state}).
 */
public final class NsCapture {

    /** The events of the current run, one JSON object each. */
    public static final List<String> EVENTS = new ArrayList<>();

    private static NGraph lastGraph;
    private static String lastForm;
    private static List<NNode> preNodes;
    private static List<NEdge> preEdges;
    private static StringBuilder pending;

    private NsCapture() {
    }

    /** Forgets everything; call before each layout. */
    public static void reset() {
        EVENTS.clear();
        lastGraph = null;
        lastForm = null;
        pending = null;
    }

    /** True when a call began and did not finish (it threw). */
    public static boolean unfinished() {
        return pending != null;
    }

    static void beforeExecute(final NGraph graph, final int iterationLimit, final boolean balance,
            final int[] previous) {
        StringBuilder sb = begin("ns", graph);
        sb.append(",\"iter\":").append(iterationLimit);
        sb.append(",\"balance\":").append(balance);
        sb.append(",\"prev\":");
        if (previous == null) {
            sb.append("null");
        } else {
            ints(sb, previous);
        }
    }

    static void afterExecute(final NGraph graph) {
        finish(graph, true, null);
    }

    static void beforeMakeConnected(final NGraph graph) {
        begin("mc", graph);
    }

    static void afterMakeConnected(final NGraph graph, final NNode root) {
        finish(graph, false, root);
    }

    private static StringBuilder begin(final String op, final NGraph graph) {
        if (pending != null) {
            throw new IllegalStateException("nested capture");
        }
        preNodes = new ArrayList<>(graph.nodes);
        preEdges = edgesOf(preNodes);
        String form = form(preNodes, preEdges);
        StringBuilder sb = new StringBuilder();
        sb.append("{\"op\":\"").append(op).append("\",\"g\":");
        if (graph == lastGraph && form.equals(lastForm)) {
            sb.append("\"same\"");
        } else {
            sb.append(form);
        }
        pending = sb;
        return sb;
    }

    private static void finish(final NGraph graph, final boolean layers, final NNode root) {
        StringBuilder sb = pending;
        List<NNode> post = new ArrayList<>(graph.nodes);
        if (layers) {
            sb.append(",\"layer\":[");
            for (int i = 0; i < post.size(); i++) {
                sb.append(i == 0 ? "" : ",").append(post.get(i).layer);
            }
            sb.append(']');
        } else {
            sb.append(",\"root\":").append(root != null);
        }
        boolean moved = post.size() != preNodes.size();
        for (int i = 0; !moved && i < post.size(); i++) {
            moved = post.get(i) != preNodes.get(i);
        }
        if (moved) {
            Map<NNode, Integer> pre = index(preNodes);
            sb.append(",\"order\":[");
            for (int i = 0; i < post.size(); i++) {
                Integer p = pre.get(post.get(i));
                sb.append(i == 0 ? "" : ",").append(p == null ? -1 : p);
            }
            sb.append(']');
        }
        sb.append(",\"h\":\"").append(String.format("%016x", state(post, layers))).append("\"}");
        EVENTS.add(sb.toString());
        pending = null;
        lastGraph = graph;
        List<NNode> nodes = new ArrayList<>(graph.nodes);
        lastForm = form(nodes, edgesOf(nodes));
    }

    /**
     * FNV-1a over 64-bit words of the state after a call, nodes and edges numbered by their input
     * number, new ones numbered on from there in order of discovery (nodes in list order; edges
     * through the outgoing, then the incoming lists of the nodes in list order): the node count;
     * per node of {@code graph.nodes} its number, its layer (execute only), its outgoing and its
     * incoming list (length, then numbers); then per edge in number order its source, target,
     * delta and the bits of its weight.
     */
    static long state(final List<NNode> post, final boolean layers) {
        Map<NNode, Integer> nodeNo = index(preNodes);
        Map<NEdge, Integer> edgeNo = new IdentityHashMap<>();
        List<NEdge> edges = new ArrayList<>(preEdges);
        for (int i = 0; i < preEdges.size(); i++) {
            edgeNo.put(preEdges.get(i), i);
        }
        for (NNode n : post) {
            if (!nodeNo.containsKey(n)) {
                nodeNo.put(n, nodeNo.size());
            }
        }
        for (NNode n : post) {
            for (NEdge e : n.getOutgoingEdges()) {
                if (!edgeNo.containsKey(e)) {
                    edgeNo.put(e, edges.size());
                    edges.add(e);
                }
            }
        }
        for (NNode n : post) {
            for (NEdge e : n.getIncomingEdges()) {
                if (!edgeNo.containsKey(e)) {
                    edgeNo.put(e, edges.size());
                    edges.add(e);
                }
            }
        }
        long h = 0xcbf29ce484222325L;
        h = word(h, post.size());
        for (NNode n : post) {
            h = word(h, nodeNo.get(n));
            if (layers) {
                h = word(h, n.layer);
            }
            h = word(h, n.getOutgoingEdges().size());
            for (NEdge e : n.getOutgoingEdges()) {
                h = word(h, edgeNo.get(e));
            }
            h = word(h, n.getIncomingEdges().size());
            for (NEdge e : n.getIncomingEdges()) {
                h = word(h, edgeNo.get(e));
            }
        }
        h = word(h, edges.size());
        for (NEdge e : edges) {
            Integer s = nodeNo.get(e.source);
            Integer t = nodeNo.get(e.target);
            h = word(h, s == null ? -1 : s);
            h = word(h, t == null ? -1 : t);
            h = word(h, e.delta);
            h = wordBits(h, Double.doubleToRawLongBits(e.weight));
        }
        return h;
    }

    private static long word(final long h, final int v) {
        return wordBits(h, v & 0xffffffffL);
    }

    private static long wordBits(final long h, final long w) {
        return (h ^ w) * 0x100000001b3L;
    }

    private static Map<NNode, Integer> index(final List<NNode> nodes) {
        Map<NNode, Integer> m = new IdentityHashMap<>();
        for (int i = 0; i < nodes.size(); i++) {
            m.put(nodes.get(i), i);
        }
        return m;
    }

    private static List<NEdge> edgesOf(final List<NNode> nodes) {
        Map<NEdge, Boolean> seen = new IdentityHashMap<>();
        List<NEdge> edges = new ArrayList<>();
        for (NNode n : nodes) {
            for (NEdge e : n.getOutgoingEdges()) {
                if (seen.put(e, Boolean.TRUE) == null) {
                    edges.add(e);
                }
            }
        }
        return edges;
    }

    /** The canonical form; throws when the lists do not describe the edges consistently. */
    private static String form(final List<NNode> nodes, final List<NEdge> edges) {
        Map<NNode, Integer> nodeNo = index(nodes);
        Map<NEdge, Integer> edgeNo = new IdentityHashMap<>();
        for (int i = 0; i < edges.size(); i++) {
            edgeNo.put(edges.get(i), i);
        }
        StringBuilder sb = new StringBuilder();
        int[] inCount = new int[nodes.size()];
        int[] outCount = new int[nodes.size()];
        StringBuilder t = new StringBuilder();
        StringBuilder w = new StringBuilder();
        StringBuilder d = new StringBuilder();
        for (int i = 0; i < edges.size(); i++) {
            NEdge e = edges.get(i);
            Integer s = nodeNo.get(e.source);
            Integer tg = nodeNo.get(e.target);
            if (s == null || tg == null) {
                throw new IllegalStateException("edge with an end outside graph.nodes");
            }
            if (Double.isNaN(e.weight) || Double.isInfinite(e.weight)) {
                throw new IllegalStateException("weight " + e.weight);
            }
            outCount[s]++;
            inCount[tg]++;
            String sep = i == 0 ? "" : ",";
            t.append(sep).append(tg - s);
            w.append(sep).append(number(e.weight));
            d.append(sep).append(e.delta);
        }
        sb.append("{\"n\":").append(nodes.size()).append(",\"deg\":");
        ints(sb, outCount);
        sb.append(",\"t\":[").append(t).append("],\"w\":[").append(w).append("],\"d\":[").append(d)
                .append(']');
        StringBuilder in = new StringBuilder();
        for (int i = 0; i < nodes.size(); i++) {
            NNode n = nodes.get(i);
            for (NEdge e : n.getOutgoingEdges()) {
                if (e.source != n) {
                    throw new IllegalStateException("outgoing list holds a foreign edge");
                }
            }
            if (n.getOutgoingEdges().size() != outCount[i]) {
                throw new IllegalStateException("outgoing list holds an edge twice");
            }
            List<NEdge> incoming = n.getIncomingEdges();
            if (incoming.size() != inCount[i]) {
                throw new IllegalStateException("incoming list does not match the edges");
            }
            boolean ascending = true;
            int last = -1;
            for (NEdge e : incoming) {
                Integer no = edgeNo.get(e);
                if (no == null || e.target != n) {
                    throw new IllegalStateException("incoming list holds a foreign edge");
                }
                ascending &= no > last;
                last = no;
            }
            if (!ascending) {
                in.append(in.length() == 0 ? "" : ",").append('"').append(i).append("\":[");
                boolean first = true;
                for (NEdge e : incoming) {
                    in.append(first ? "" : ",").append(edgeNo.get(e));
                    first = false;
                }
                in.append(']');
            }
        }
        if (in.length() > 0) {
            sb.append(",\"in\":{").append(in).append('}');
        }
        sb.append('}');
        return sb.toString();
    }

    /** A double as JSON: integers without a fraction, others in Java's shortest form. */
    private static String number(final double d) {
        if (d == Math.rint(d) && Math.abs(d) < 1e15) {
            return d == 0 && 1 / d < 0 ? "-0.0" : Long.toString((long) d);
        }
        return Double.toString(d);
    }

    private static void ints(final StringBuilder sb, final int[] values) {
        sb.append('[');
        for (int i = 0; i < values.length; i++) {
            sb.append(i == 0 ? "" : ",").append(values[i]);
        }
        sb.append(']');
    }
}
