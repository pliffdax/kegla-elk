// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// GWT's object sort as elkjs 0.11.1 runs it: the compiled mergeSort of elk-worker.js (which
// Collections.sort, List.sort, ArrayList.sort and Arrays.sort(Object[], ...) all reach) on inputs
// and comparators chosen so that the result depends on the exact sequence of comparator calls.
// Written as tests/fixtures/sort-gwt.json; tests/sort.rs replays every case.
//
// usage: node gwt-sort.mjs <elkjs>/lib/elk-worker.js > ../fixtures/sort-gwt.json
//
// Comparators (tests/sort.rs implements the same three):
//   keys   compares random keys with many ties: shows stability and the call sequence;
//   noise  answers -1, 0 or 1 from a generator advanced on every call: the result is a function
//          of the call sequence alone;
//   memo   decides each pair once from a non-transitive relation and caches the decision with
//          one step of transitivity, like ELK's ModelOrderPortComparator caches what it decided.

import { loadWorker, Fnv64, hex64 } from './elk-worker.mjs';

const ctx = loadWorker(process.argv[2]);

function xorshift(state) {
  let x = state >>> 0;
  return () => {
    x ^= x << 13;
    x >>>= 0;
    x ^= x >>> 17;
    x ^= x << 5;
    x >>>= 0;
    return x;
  };
}

// Elements 0..n-1 in an order shuffled by Fisher-Yates from xorshift(seed * 7 + n).
function input(n, seed) {
  const rnd = xorshift(seed * 7 + n + 1);
  const ids = Array.from({ length: n }, (_, i) => i);
  for (let i = n - 1; i > 0; i--) {
    const j = rnd() % (i + 1);
    [ids[i], ids[j]] = [ids[j], ids[i]];
  }
  const keyRange = Math.max(1, Math.floor(n / 3));
  return ids.map((id) => ({ id, key: rnd() % keyRange }));
}

function comparator(kind, n, seed, log) {
  if (kind === 'keys') {
    return (a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0);
  }
  if (kind === 'noise') {
    const rnd = xorshift(seed * 31 + n + 1);
    return () => (rnd() % 3) - 1;
  }
  // memo
  const memo = new Map();
  const above = new Map(); // id -> ids known to be greater, in the order learnt
  const base = (a, b) => {
    const lo = Math.min(a, b);
    const hi = Math.max(a, b);
    const m = (((lo * 7919 + hi * 104729) ^ seed) >>> 0) % 5;
    if (m === 4) return 0;
    const loSmaller = m < 2;
    return (a === lo) === loSmaller ? -1 : 1;
  };
  return (a, b) => {
    const k = a.id * 100000 + b.id;
    if (memo.has(k)) return memo.get(k);
    const r = base(a.id, b.id);
    memo.set(k, r);
    memo.set(b.id * 100000 + a.id, -r);
    if (r !== 0) {
      const [small, big] = r < 0 ? [a.id, b.id] : [b.id, a.id];
      const known = (above.get(big) ?? []).slice();
      for (const c of known) {
        if (!memo.has(small * 100000 + c)) {
          memo.set(small * 100000 + c, -1);
          memo.set(c * 100000 + small, 1);
        }
      }
      const list = above.get(small) ?? [];
      for (const c of [big, ...known]) if (!list.includes(c)) list.push(c);
      above.set(small, list);
    }
    return r;
  };
}

function run(n, kind, seed, from, to) {
  const array = input(n, seed);
  const log = new Fnv64();
  let calls = 0;
  const cmp = comparator(kind, n, seed);
  const comp = {
    compare_1(a, b) {
      calls++;
      log.word((BigInt(a.id) << 32n) | BigInt(b.id));
      return cmp(a, b);
    },
  };
  ctx.mergeSort(array, from, to, comp);
  const perm = array.map((e) => e.id);
  const permDigest = new Fnv64();
  for (const id of perm) permDigest.word(BigInt(id));
  const c = { n, kind, seed, from, to, calls, calls_digest: log.hex(), perm_digest: permDigest.hex() };
  if (n <= 64) c.perm = perm;
  return c;
}

const sizes = [];
for (let n = 0; n <= 40; n++) sizes.push(n);
sizes.push(50, 63, 64, 65, 100, 127, 128, 129, 255, 1000);

const cases = [];
for (const n of sizes) {
  for (const kind of ['keys', 'noise', 'memo']) {
    for (const seed of [1, 2]) cases.push(run(n, kind, seed, 0, n));
  }
}
// Arrays.sort(a, from, to, c): a range inside the array.
for (const [n, from, to] of [[30, 5, 25], [100, 13, 77], [20, 0, 7], [20, 13, 20], [9, 4, 4]]) {
  for (const kind of ['keys', 'noise', 'memo']) cases.push(run(n, kind, 3, from, to));
}

const oracle = 'elkjs 0.11.1 lib/elk-worker.js mergeSort (GWT 2.11.0 java.util.Arrays), Node ' + process.version;
process.stdout.write(`{"oracle":${JSON.stringify(oracle)},"digest":"FNV-1a over 64-bit words","cases":[\n`);
process.stdout.write(cases.map((c) => JSON.stringify(c)).join(',\n') + '\n]}\n');
