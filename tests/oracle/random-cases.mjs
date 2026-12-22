// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0

// The Random cases, shared by gwt-random.mjs; RandomOracle.java and tests/random.rs list the same.

export const SEEDS = [
  '1', // ELK's elk.randomSeed in every FlowCraft call
  '0',
  '-1',
  '42',
  '20261130',
  '-9223372036854775808',
  '25214903917', // 0x5DEECE66D: the scrambled state starts at 0
  '9223372036854775807',
];

export const METHODS = [
  'next:1', 'next:13', 'next:24', 'next:26', 'next:27', 'next:31', 'next:32',
  'nextInt',
  'nextInt:1', 'nextInt:2', 'nextInt:3', 'nextInt:5', 'nextInt:7', 'nextInt:10', 'nextInt:100',
  'nextInt:1000', 'nextInt:65536', 'nextInt:1073741824', 'nextInt:1073741825', 'nextInt:1500000000',
  'nextInt:2147483647',
  'nextLong', 'nextBoolean', 'nextFloat', 'nextDouble',
  'mixed',
];

// Words of the first draws kept in the fixture, for a readable failure.
export const FIRST = 4;
