// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// The java.lang helpers slice S1 uses, as elkjs 0.11.1 computes them: Math.max and Math.min (GWT
// calls JavaScript's), Double.compare (compare_3), Double.parseDouble
// (__parseAndValidateDouble) and Integer.parseInt (__parseAndValidateInt), on special values.
// Numbers are written as the hex of their IEEE bits, so -0 and NaN survive JSON.
//
// usage: node gwt-lang.mjs path/to/elkjs/lib/elk-worker.js > ../fixtures/lang-gwt.json

import { loadWorker } from './elk-worker.mjs';

const ctx = loadWorker(process.argv[2]);

const bits = (x) => {
  const b = new DataView(new ArrayBuffer(8));
  b.setFloat64(0, x);
  return b.getBigUint64(0).toString(16).padStart(16, '0');
};

const values = [
  0, -0, 1, -1, 0.5, -0.5, 1.5, 2, 1e-300, -1e-300, 5e-324, -5e-324, 1.7976931348623157e308,
  -1.7976931348623157e308, Infinity, -Infinity, NaN, 84.80000000000001, 1.600000023841858, 3, 20,
];

const pairs = [];
for (const a of values) {
  for (const b of values) {
    pairs.push({
      a: bits(a),
      b: bits(b),
      max: bits(Math.max(a, b)),
      min: bits(Math.min(a, b)),
      compare: ctx.compare_3(a, b),
    });
  }
}

const strings = [
  '48', '84.80000000000001', ' 1.5f ', '-.5e1', '1.', '.5', 'NaN', '-Infinity', 'Infinity', '+3',
  '', '.', '1e', '0x10', '1,5', 'inf', '1.5ff', 'e5', '1e400', '-0', '2147483647', '-2147483648',
  '2147483648', '1.0', ' 1', '-', '+', '007', '1e3', ' 12　', '12​', '٣',
];
const parse = (fn, s) => {
  try {
    const v = fn(s);
    return { value: typeof v === 'number' ? bits(v) : String(v) };
  } catch (e) {
    const msg = e && e.__java$exception ? e.message : String(e);
    return { error: msg };
  }
};
const parsed = strings.map((s) => ({
  s,
  double: parse((x) => ctx.__parseAndValidateDouble(x), s),
  int: parse((x) => ctx.__parseAndValidateInt(x, -2147483648, 2147483647), s),
}));

console.log(JSON.stringify({ pairs, parsed }, null, 1));
