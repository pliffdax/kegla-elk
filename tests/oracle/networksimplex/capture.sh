#!/bin/sh
# Writes the fixtures of tests/networksimplex.rs from the Java oracle:
#   tests/fixtures/networksimplex/corpus.jsonl.zst  every NetworkSimplex.execute and
#                                                   NGraph.makeConnected call on the corpus
#   tests/fixtures/networksimplex/random.json       digests of random NGraphs (RandomGraphs.java)
# The oracle is the corpus's (docs/evidence/flow/elk-corpus/build-oracle.sh: ELK 0.11.0 with GWT's
# float, hash-container and sort behaviour) without the trace hook, plus capture.patch and
# NsCapture.java.
# usage: capture.sh <elk source root at v0.11.0> <jars dir from fetch-jars.sh> <work dir>
#   (elk-port/tools/fetch-elk.sh and fetch-jars.sh download both; see the crate's README)
set -eu
elk=$1
jars=$2
work=$3
here=$(cd "$(dirname "$0")" && pwd)
crate=$(cd "$here/../../.." && pwd)
repo=$(cd "$crate/../.." && pwd)
out=$crate/tests/fixtures/networksimplex
pkg=org/eclipse/elk/alg/common/networksimplex
cp_=$work/oracle/classes:$jars/lib-unsigned/*

sh "$repo/docs/evidence/flow/elk-corpus/build-oracle.sh" "$elk" "$jars" "$work/oracle" "float hash sort"
(cd "$work/oracle/src" && patch -s -p1 < "$here/capture.patch")
cp "$here/NsCapture.java" "$work/oracle/src/$pkg/"
javac -nowarn -proc:none -cp "$cp_" -d "$work/oracle/classes" \
  "$work/oracle/src/$pkg/NsCapture.java" "$work/oracle/src/$pkg/NGraph.java" \
  "$work/oracle/src/$pkg/NetworkSimplex.java" 2>&1 | grep -v '^Note:' || true

rm -rf "$work/corpus"
for set in protocol stategraph class er fallback; do
  mkdir -p "$work/corpus/$set"
  zstd -dc --long=27 "$repo/crates/arkush-flow/tests/golden/elk/$set.tar.zst" | tar -x -C "$work/corpus/$set"
done

mkdir -p "$out"
# The placer's auxiliary graphs reach about 5,800 nodes; the algorithm recurses once per node.
java -Xss64m -cp "$cp_" "$here/CaptureCorpus.java" "$work/corpus" "$work/corpus.jsonl"
zstd -19 -q -f "$work/corpus.jsonl" -o "$out/corpus.jsonl.zst"
java -Xss64m -cp "$cp_" "$here/RandomGraphs.java" 20261130 5000 > "$out/random.json"
ls -l "$out"
