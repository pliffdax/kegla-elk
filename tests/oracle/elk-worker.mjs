// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// Loads elkjs 0.11.1's lib/elk-worker.js (the readable GWT output) into a fresh V8 context, so that
// its compiled java.util classes can be called directly: top-level functions of the script become
// properties of the context.
//
// usage: import { loadWorker } from './elk-worker.mjs'; const ctx = loadWorker(path);

import fs from 'node:fs';
import crypto from 'node:crypto';
import vm from 'node:vm';

// sha256 of lib/elk-worker.js in elkjs 0.11.1, as recorded in the corpus manifest
// (crates/arkush-flow/tests/golden/elk/manifest.json, reference.elk_worker_js_sha256).
export const WORKER_SHA256 = 'c93ae799ceb15b94b19272307b5bfde46e7dde6f274a2fb78afeba2ac0393f77';

export function loadWorker(path) {
  const src = fs.readFileSync(path, 'utf8');
  const sha = crypto.createHash('sha256').update(src).digest('hex');
  if (sha !== WORKER_SHA256) {
    throw new Error(`${path}: sha256 ${sha}, expected elkjs 0.11.1's ${WORKER_SHA256}`);
  }
  const ctx = vm.createContext({ console, Date, Math });
  ctx.global = ctx;
  vm.runInContext(src, ctx, { filename: 'elk-worker.js' });
  ctx.__eval = (code) => vm.runInContext(code, ctx);
  return ctx;
}

// FNV-1a over 64-bit words: h = (h ^ w) * 0x100000001b3 mod 2^64. Each step is a bijection of h,
// so changing any single word always changes the digest.
export class Fnv64 {
  constructor() {
    this.h = 0xcbf29ce484222325n;
  }
  word(w) {
    this.h = BigInt.asUintN(64, (this.h ^ w) * 0x100000001b3n);
  }
  hex() {
    return this.h.toString(16).padStart(16, '0');
  }
}

export function hex64(w) {
  return BigInt.asUintN(64, w).toString(16).padStart(16, '0');
}
