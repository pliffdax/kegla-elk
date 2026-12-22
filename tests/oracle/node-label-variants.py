# Copyright (c) 2026 the Arkush authors.
# SPDX-License-Identifier: EPL-2.0

# Node-label variants of corpus inputs, for the opt-in test tests/node_label_variants.rs: every
# twelfth input of a directory of NNNNN.in.json files (the corpus's inputs in index order), with
# one or two labels on every node, placed and sized at random (seed 5) so that most reach outside
# the node. No graph of the corpus has node labels, and FlowCraft sets no node label placement,
# so these exercise InnermostNodeMarginCalculator with margins above 0.
#
# usage: python3 -I node-label-variants.py <dir of corpus inputs> <cases dir>
#        node docs/evidence/flow/elk-corpus/record.mjs <elkjs lib> <trace-patched elk-worker.js> \
#             <cases dir> <recorded dir>
import json
import os
import random
import sys

src, out = sys.argv[1], sys.argv[2]
os.makedirs(out, exist_ok=True)
names = sorted(f for f in os.listdir(src) if f.endswith('.in.json'))
rnd = random.Random(5)
k = 0
for i, f in enumerate(names):
    if i % 12 != 0:
        continue
    with open(os.path.join(src, f)) as fh:
        g = json.load(fh)
    for n in g.get('children', []):
        w, h = n.get('width', 0), n.get('height', 0)
        labels = []
        for j in range(rnd.choice([1, 1, 2])):
            lw = round(rnd.uniform(10, w + 60), 3)
            lh = round(rnd.uniform(5, 30), 3)
            x = round(rnd.uniform(-40, w + 10), 3)
            y = round(rnd.uniform(-35, h + 10), 3)
            labels.append({"text": "L%d" % j, "x": x, "y": y, "width": lw, "height": lh})
        n['labels'] = labels
    with open(os.path.join(out, '%05d.in.json' % k), 'w') as fh:
        json.dump(g, fh)
    k += 1
print(k)
