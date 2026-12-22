// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// The `$H` values elkjs 0.11.1 (lib/elk.bundled.js) leaves on the JSON objects of a laid-out
// graph: GWT's identity hash counter, drawn when the importer's maps first hash an object. Only
// the node objects carry one (nodeJsonMap is a BiMap, which hashes its values). Each graph is
// laid out twice in one process and the second run is kept, so that the process-wide objects
// hashed on first use are already counted.
//
// usage: node elkjs-hash.mjs path/to/elkjs/lib/elk.bundled.js > ../fixtures/elkjs-hash.json

import { createRequire } from 'node:module';

const ELK = createRequire(import.meta.url)(process.argv[2]);

const graphs = [
  {
    id: 'r',
    children: [
      { id: 'a', width: 10, height: 10, labels: [{ text: 'x' }] },
      { id: 'b', width: 10, height: 10 },
      { id: 'c' },
    ],
    edges: [
      { id: 'e1', sources: ['a'], targets: ['b'], labels: [{ text: 'l1', width: 3, height: 2 }] },
      { id: 'e2', sources: ['b'], targets: ['c'] },
    ],
  },
  {
    id: 'protocol:root',
    layoutOptions: { 'elk.direction': 'DOWN', 'elk.partitioning.activate': 'true' },
    children: [
      { id: 'P0', width: 184, height: 72, labels: [{ text: 'P0' }, { text: '' }], layoutOptions: { 'elk.partitioning.partition': '1' } },
      { id: 'P1', width: 184, height: 56, layoutOptions: { 'elk.partitioning.partition': '0' } },
      { id: 'P2', width: 100, height: 56 },
    ],
    edges: [
      { id: 'm0', sources: ['P1'], targets: ['P0'], labels: [{ id: 'label:m0', text: 'a', width: 20, height: 10 }, { text: 'b' }] },
      { id: 'm1', sources: ['P0'], targets: ['P0'] },
      { id: 'm2', sources: ['P2'], targets: ['P1'], labels: [{ text: 'c', width: 5, height: 5 }] },
    ],
  },
];

const hashes = (o, path, out) => {
  if (o && typeof o === 'object') {
    if ('$H' in o) out[path] = o.$H;
    for (const [k, v] of Object.entries(o)) if (k !== '$H') hashes(v, path + '/' + k, out);
  }
  return out;
};

const cases = [];
for (const g of graphs) {
  let r;
  for (let run = 0; run < 2; run++) r = await new ELK().layout(JSON.parse(JSON.stringify(g)));
  cases.push({ input: g, hashes: hashes(r, '', {}) });
}
console.log(JSON.stringify(cases, null, 1));
