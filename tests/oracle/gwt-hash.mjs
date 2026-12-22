// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// GWT's HashMap, HashSet, LinkedHashMap and LinkedHashSet as elkjs 0.11.1 runs them: random
// sequences of put/add, remove, get/contains, removal through the iterator, and iteration, on the
// classes compiled into elk-worker.js, with keys of every kind that reaches a GWT hash container:
// strings, Integers, Doubles, ELK Pairs of Integers (whose hash codes collide with Integers and
// Doubles by design) and plain objects hashed by GWT's identity counter ($H). Written as
// tests/fixtures/hash-gwt.json; tests/hash_containers.rs replays every sequence.
//
// usage: node gwt-hash.mjs <elkjs>/lib/elk-worker.js > ../fixtures/hash-gwt.json
//
// Key encoding: "s:<text>", "i:<int>", "d:<number>" (NaN as "d:NaN", -0 as "d:-0"),
// "p:<int>,<int>", "o:<k>" (the k-th object; its $H is in the sequence's "identity" list).
// Recorded per operation: [op, key, value] and, after it, the result: the old value or null for
// put and remove on maps, true/false for add, remove and contains on sets, the value or null for
// get. "iter" records the keys (and values) in iteration order. "retain" removes, through the
// entry-set iterator, every entry whose key's text has an odd sum of character codes plus the
// entry's position in the iteration, and records [remove() calls, size() after].

import { loadWorker } from './elk-worker.mjs';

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

const KEYS = [
  's:a', 's:b', 's:Aa', 's:BB', 's:', 's:node', 's:edge', 's:1',
  'i:0', 'i:1', 'i:2', 'i:3', 'i:5', 'i:-1', 'i:65536', 'i:1231', 'i:2147483647',
  'd:0', 'd:-0', 'd:0.5', 'd:1.25', 'd:1.75', 'd:2', 'd:-1.5', 'd:NaN', 'd:10000000000', 'd:-10000000000',
  'p:1,0', 'p:0,65536', 'p:0,1', 'p:2,0', 'p:65536,0', 'p:3,3',
  'o:0', 'o:1', 'o:2', 'o:3', 'o:4', 'o:5',
];

function makeKeys() {
  const objects = [];
  const keyOf = new Map();
  for (const text of KEYS) {
    const [kind, rest] = [text.slice(0, 1), text.slice(2)];
    let key;
    if (kind === 's') key = rest;
    else if (kind === 'i') key = ctx.valueOf_3(Number(rest));
    else if (kind === 'd') key = rest === '-0' ? -0 : Number(rest);
    else if (kind === 'p') {
      const [a, b] = rest.split(',').map(Number);
      key = new ctx.Pair(ctx.valueOf_3(a), ctx.valueOf_3(b));
    } else {
      key = new ctx.Object_0();
      objects[Number(rest)] = key;
    }
    keyOf.set(text, key);
  }
  return { keyOf, objects };
}

function textOf(key, keyOf) {
  // Object.is tells -0 from 0 and finds NaN: the iterator returns the key object that was stored.
  for (const [text, k] of keyOf) if (Object.is(k, key)) return text;
  throw new Error('unknown key');
}

function charSum(text) {
  let s = 0;
  for (let i = 0; i < text.length; i++) s += text.charCodeAt(i);
  return s;
}

function iterate(c, isMap, keyOf) {
  const out = [];
  const it = isMap ? c.entrySet_0().iterator_0() : c.iterator_0();
  while (it.hasNext_0()) {
    const e = it.next_1();
    out.push(isMap ? [textOf(e.getKey(), keyOf), e.getValue()] : textOf(e, keyOf));
  }
  return out;
}

function retain(c, isMap, keyOf) {
  const it = isMap ? c.entrySet_0().iterator_0() : c.iterator_0();
  let position = 0;
  let removed = 0;
  while (it.hasNext_0()) {
    const e = it.next_1();
    const text = textOf(isMap ? e.getKey() : e, keyOf);
    if ((charSum(text) + position) % 2 === 1) {
      it.remove();
      removed++;
    }
    position++;
  }
  return removed;
}

function sequence(kind, seed, length) {
  const { keyOf, objects } = makeKeys();
  const isMap = kind.endsWith('Map');
  const c = new ctx[kind]();
  const rnd = xorshift(seed);
  const ops = [];
  for (let i = 0; i < length; i++) {
    const p = rnd() % 100;
    const text = KEYS[rnd() % KEYS.length];
    const key = keyOf.get(text);
    let op;
    let result;
    if (p < 48) {
      if (isMap) {
        op = ['put', text, i];
        result = c.put(key, i) ?? null;
      } else {
        op = ['add', text];
        result = c.add_2(key);
      }
    } else if (p < 73) {
      op = ['remove', text];
      result = isMap ? c.remove_0(key) ?? null : c.remove_1(key);
    } else if (p < 91) {
      op = [isMap ? 'get' : 'contains', text];
      result = isMap ? c.get_3(key) ?? null : c.contains(key);
    } else if (p < 95) {
      op = ['retain'];
      result = [retain(c, isMap, keyOf), c.size_1()];
    } else {
      op = ['iter'];
      result = iterate(c, isMap, keyOf);
    }
    ops.push([...op, result]);
  }
  ops.push(['iter', iterate(c, isMap, keyOf)]);
  // $H of each object that was hashed (0 if it never was).
  const identity = objects.map((o) => o.$H ?? 0);
  return { kind, seed, identity, ops };
}

const sequences = [];
for (const kind of ['HashMap', 'HashSet', 'LinkedHashMap', 'LinkedHashSet']) {
  for (const seed of [1, 2, 3, 4]) sequences.push(sequence(kind, seed * 7919 + kind.length, 250));
}

const oracle = 'elkjs 0.11.1 lib/elk-worker.js (GWT 2.11.0 java.util hash containers, ELK Pair), Node ' + process.version;
process.stdout.write(`{"oracle":${JSON.stringify(oracle)},"sequences":[\n`);
process.stdout.write(sequences.map((s) => JSON.stringify(s)).join(',\n') + '\n]}\n');
