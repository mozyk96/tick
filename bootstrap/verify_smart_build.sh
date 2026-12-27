#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
c=$(realpath "$1")
export TICK_STDLIB=$PWD/stdlib
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
"$c" build bootstrap/smart_build.tk --release -o "$d/smart"
cd "$d"
export TICK_CACHE_DIR=$d/cache
cat > graph.tkc <<'TKC'
a: {path: "a.tk"}
b: {path: "b.tk"}
c: {path: "c.tk", after: ["a", "b"]}
TKC
echo 'public fn value(): i32 { return 0 }' > dep.tk
echo 'use project.dep
fn main(): i32 { return dep.value() }' > a.tk
cp a.tk b.tk
echo 'fn main(): i32 { return 0 }' > c.tk
"$d/smart" "$c" graph.tkc 2 > first
test "$(grep '^building' first | tail -1)" = "building c"
"$d/smart" "$c" graph.tkc 2 > second
test "$(grep -c 'cache hit' second)" = 3
echo 'public fn value(): i32 { return 1 }' > dep.tk
"$d/smart" "$c" graph.tkc 2 > third
test "$(grep -c 'cache hit' third)" = 1
for file in cache/*.tick-object; do printf 'broken' > "$file"; done
"$c" run c.tk --release > output
if grep 'cache hit' output; then exit 1; fi
echo 'a: {path: "a.tk", after: ["b"]}
b: {path: "b.tk", after: ["a"]}' > graph.tkc
if "$d/smart" "$c" graph.tkc 2 > cycle; then exit 1; fi
if grep '^building' cycle; then exit 1; fi
python3 -c 'print(" " * 110000 + "a: 1")' > long.tkc
timeout 15 "$c" fmt long.tkc | grep '"a": 1'
