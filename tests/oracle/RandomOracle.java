// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// java.util.Random as the JDK implements it: digests of 10^6 draws per (seed, method), written as
// tests/fixtures/random-java.json. gwt-random.mjs writes the same cases from elkjs.
//
// usage: java RandomOracle.java [draws] > ../fixtures/random-java.json
//
// "rejections" counts the nextInt(bound) calls that drew next(31) more than once: the JDK's
// rejection of the incomplete last block, which GWT does not do.

import java.util.Random;

public final class RandomOracle {
    static final String[] SEEDS = {
        "1", "0", "-1", "42", "20261130", "-9223372036854775808", "25214903917", "9223372036854775807",
    };

    static final String[] METHODS = {
        "next:1", "next:13", "next:24", "next:26", "next:27", "next:31", "next:32",
        "nextInt",
        "nextInt:1", "nextInt:2", "nextInt:3", "nextInt:5", "nextInt:7", "nextInt:10", "nextInt:100",
        "nextInt:1000", "nextInt:65536", "nextInt:1073741824", "nextInt:1073741825", "nextInt:1500000000",
        "nextInt:2147483647",
        "nextLong", "nextBoolean", "nextFloat", "nextDouble",
        "mixed",
    };

    static final int FIRST = 4;

    /** Random with next(bits) exposed and its calls counted. */
    static final class Counting extends Random {
        long calls;

        Counting(long seed) {
            super(seed);
        }

        @Override
        protected int next(int bits) {
            calls++;
            return super.next(bits);
        }

        int bits(int n) {
            return next(n);
        }
    }

    static long rejections;

    static long intWord(int i) {
        return i & 0xffffffffL;
    }

    static long draw(Counting r, String method, int i) {
        String[] p = method.split(":");
        switch (p[0]) {
            case "next":
                return intWord(r.bits(Integer.parseInt(p[1])));
            case "nextInt":
                if (p.length == 1) {
                    return intWord(r.nextInt());
                }
                long before = r.calls;
                int v = r.nextInt(Integer.parseInt(p[1]));
                rejections += r.calls - before - 1;
                return intWord(v);
            case "nextLong":
                return r.nextLong();
            case "nextBoolean":
                return r.nextBoolean() ? 1 : 0;
            case "nextFloat":
                return Double.doubleToRawLongBits((double) r.nextFloat());
            case "nextDouble":
                return Double.doubleToRawLongBits(r.nextDouble());
            case "mixed":
                return draw(r, mixedMethod(i), i);
            default:
                throw new IllegalArgumentException(method);
        }
    }

    static String mixedMethod(int i) {
        switch (i % 10) {
            case 0: return "nextInt";
            case 1: return "nextInt:" + (i % 1000 + 1);
            case 2: return "nextLong";
            case 3: return "nextBoolean";
            case 4: return "nextFloat";
            case 5: return "nextDouble";
            case 6: return "nextInt:3";
            case 7: return "nextInt:" + (1 << (i % 31));
            case 8: return "next:" + (i % 32 + 1);
            default: return "nextInt:" + ((int) (((long) i * 7919L) % 2147483646L) + 1);
        }
    }

    static String hex(long w) {
        return String.format("%016x", w);
    }

    public static void main(String[] args) {
        int draws = args.length > 0 ? Integer.parseInt(args[0]) : 1_000_000;
        StringBuilder out = new StringBuilder();
        out.append("{\"oracle\":\"OpenJDK ").append(System.getProperty("java.version"))
            .append(" java.util.Random\",\"draws\":").append(draws)
            .append(",\"digest\":\"FNV-1a over 64-bit words\",\"cases\":[\n");
        boolean firstCase = true;
        for (String seed : SEEDS) {
            for (String method : METHODS) {
                Counting r = new Counting(Long.parseLong(seed));
                rejections = 0;
                long h = 0xcbf29ce484222325L;
                StringBuilder first = new StringBuilder();
                for (int i = 0; i < draws; i++) {
                    long w = draw(r, method, i);
                    h = (h ^ w) * 0x100000001b3L;
                    if (i < FIRST) {
                        first.append(i == 0 ? "" : ",").append('"').append(hex(w)).append('"');
                    }
                }
                out.append(firstCase ? "" : ",\n");
                firstCase = false;
                out.append("{\"seed\":\"").append(seed).append("\",\"method\":\"").append(method)
                    .append("\",\"digest\":\"").append(hex(h)).append("\",\"first\":[").append(first)
                    .append("],\"rejections\":").append(rejections).append('}');
            }
        }
        out.append("\n]}\n");
        System.out.print(out);
    }
}
