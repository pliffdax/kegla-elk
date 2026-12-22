// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// java.util.Random as elkjs 0.11.1 runs it: digests of 10^6 draws per (seed, method), written as
// tests/fixtures/random-gwt.json. RandomOracle.java writes the same cases from the JDK.
//
// usage: node gwt-random.mjs <elkjs>/lib/elk-worker.js [draws] > ../fixtures/random-gwt.json
//
// The constructor, nextInt(bound), nextLong, nextDouble and the generator step are the functions
// compiled into elk-worker.js (Random_0, $nextInt, $nextLong, $nextDouble, $nextInternal);
// nextFloat and nextBoolean are the expressions GWT inlines at ELK's call sites
// ($nextInternal(r, 24) * 2^-24 and $nextInternal(r, 1) != 0). GWT pruned nextInt() and
// next(bits) from the bundle, so they are written here from GWT 2.11.0's Random.java on top of the
// compiled $nextInternal. nextGaussian is pruned as well and has no case: no ELK code calls it,
// and GWT's version would depend on V8's Math.log (see the crate README).

import { loadWorker, Fnv64, hex64 } from './elk-worker.mjs';
import { SEEDS, METHODS, FIRST } from './random-cases.mjs';

const ctx = loadWorker(process.argv[2]);
const draws = Number(process.argv[3] ?? 1000000);

function gwtLong(b) {
  const u = BigInt.asUintN(64, b);
  return ctx.createLongEmul({
    l: Number(u & 0x3fffffn),
    m: Number((u >> 22n) & 0x3fffffn),
    h: Number((u >> 44n) & 0xfffffn),
  });
}

function bigFromGwtLong(x) {
  if (typeof x === 'number') return BigInt(x);
  return BigInt.asIntN(64, BigInt(x.l) | (BigInt(x.m) << 22n) | (BigInt(x.h) << 44n));
}

const TWO_TO_THE_MINUS_24 = 5.9604644775390625e-8; // $intern_81

class GwtRandom {
  constructor(seed) {
    this.r = new ctx.Random_0(gwtLong(seed));
  }
  next(bits) {
    return ctx.$nextInternal(this.r, bits) | 0;
  }
  nextInt() {
    return ctx.$nextInternal(this.r, 32) | 0;
  }
  nextIntBounded(n) {
    return ctx.$nextInt(this.r, n);
  }
  nextLong() {
    return bigFromGwtLong(ctx.$nextLong(this.r));
  }
  nextBoolean() {
    return ctx.$nextInternal(this.r, 1) != 0;
  }
  nextFloat() {
    return ctx.$nextInternal(this.r, 24) * TWO_TO_THE_MINUS_24;
  }
  nextDouble() {
    return ctx.$nextDouble(this.r);
  }
}

const f64 = new Float64Array(1);
const u64 = new BigUint64Array(f64.buffer);
const doubleWord = (d) => {
  f64[0] = d;
  return u64[0];
};
const intWord = (i) => BigInt(i >>> 0);

// One draw of `method` (see random-cases.mjs) at step i, as a 64-bit word.
function draw(r, method, i) {
  const [name, arg] = method.split(':');
  switch (name) {
    case 'next': return intWord(r.next(Number(arg)));
    case 'nextInt': return arg === undefined ? intWord(r.nextInt()) : intWord(r.nextIntBounded(Number(arg)));
    case 'nextLong': return BigInt.asUintN(64, r.nextLong());
    case 'nextBoolean': return r.nextBoolean() ? 1n : 0n;
    case 'nextFloat': return doubleWord(r.nextFloat());
    case 'nextDouble': return doubleWord(r.nextDouble());
    case 'mixed': return draw(r, mixedMethod(i), i);
  }
  throw new Error(`unknown method ${method}`);
}

// The mixed sequence: method of step i.
export function mixedMethod(i) {
  switch (i % 10) {
    case 0: return 'nextInt';
    case 1: return `nextInt:${(i % 1000) + 1}`;
    case 2: return 'nextLong';
    case 3: return 'nextBoolean';
    case 4: return 'nextFloat';
    case 5: return 'nextDouble';
    case 6: return 'nextInt:3';
    case 7: return `nextInt:${2 ** (i % 31)}`;
    case 8: return `next:${(i % 32) + 1}`;
    default: return `nextInt:${Number((BigInt(i) * 7919n) % 2147483646n) + 1}`;
  }
}

const cases = [];
for (const seed of SEEDS) {
  for (const method of METHODS) {
    const r = new GwtRandom(BigInt(seed));
    const fnv = new Fnv64();
    const first = [];
    for (let i = 0; i < draws; i++) {
      const w = draw(r, method, i);
      fnv.word(w);
      if (i < FIRST) first.push(hex64(w));
    }
    cases.push({ seed, method, digest: fnv.hex(), first });
  }
  process.stderr.write(`seed ${seed} done\n`);
}

const oracle = 'elkjs 0.11.1 lib/elk-worker.js (GWT 2.11.0 java.util.Random), Node ' + process.version;
process.stdout.write(`{"oracle":${JSON.stringify(oracle)},"draws":${draws},"digest":"FNV-1a over 64-bit words","cases":[\n`);
process.stdout.write(cases.map((c) => JSON.stringify(c)).join(',\n') + '\n]}\n');
