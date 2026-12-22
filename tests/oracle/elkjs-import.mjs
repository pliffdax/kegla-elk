// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// What elkjs 0.11.1 (lib/elk.bundled.js, the build FlowCraft imports) returns for inputs the
// JSON importer and the layout engine reject, and for a graph without nodes: the error message
// FlowCraft would show, or the returned graph without `$H` keys.
//
// usage: node elkjs-import.mjs path/to/elkjs/lib/elk.bundled.js > ../fixtures/elkjs-import.json

import fs from 'node:fs';
import crypto from 'node:crypto';
import { createRequire } from 'node:module';

const path = process.argv[2];
const sha = crypto.createHash('sha256').update(fs.readFileSync(path)).digest('hex');
const ELK = createRequire(import.meta.url)(path);

const cases = {
  noId: { id: 'root', children: [{ width: 10, height: 10 }] },
  rootNoId: { children: [{ id: 'a', width: 10, height: 10 }] },
  badRef: { id: 'root', children: [{ id: 'a', width: 10, height: 10 }], edges: [{ id: 'e', sources: ['a'], targets: ['b'] }] },
  noTarget: { id: 'root', children: [{ id: 'a', width: 10, height: 10 }], edges: [{ id: 'e', sources: ['a'], targets: [] }] },
  edgeNoId: { id: 'root', children: [{ id: 'a' }, { id: 'b' }], edges: [{ sources: ['a'], targets: ['b'] }] },
  hyper: { id: 'root', children: [{ id: 'a' }, { id: 'b' }, { id: 'c' }], edges: [{ id: 'e', sources: ['a'], targets: ['b', 'c'] }] },
  floatId: { id: 'root', children: [{ id: 1.5 }] },
  objectRef: { id: 'root', children: [{ id: 'a' }], edges: [{ id: 'e', sources: [{ x: 1 }], targets: ['a'] }] },
  badAlgo: { id: 'r', layoutOptions: { 'elk.algorithm': 'nonexistent' }, children: [{ id: 'a', width: 10, height: 20 }] },
  badAlgoChild: { id: 'r', layoutOptions: { 'elk.algorithm': 'nonexistent' }, children: [{ id: 'a', labels: [{ text: 'A' }] }] },
  emptyRoot: { id: 'r' },
  emptyRootWithSize: { id: 'r', x: 5, width: 30, height: 40, layoutOptions: { 'elk.padding': '[top=1]' }, logging: true },
};
const out = {};
for (const [name, g] of Object.entries(cases)) {
  try {
    const r = await new ELK().layout(g);
    out[name] = { ok: JSON.parse(JSON.stringify(r, (k, v) => (k === '$H' ? undefined : v))) };
  } catch (e) {
    out[name] = { error: String(e && e.message) };
  }
}
console.log(JSON.stringify({ elk_bundled_js_sha256: sha, input: cases, output: out }, null, 1));
