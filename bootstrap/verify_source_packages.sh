#!/bin/bash
set -euo pipefail
c=$(realpath "$1")
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cd "$d"
echo 'pub fn identity<T>(x: T): T { return x }' > base.tk
cat > top.tk <<'TK'
use lib(base) as helper
pub fn answer(): i32 {
    return helper.identity<i32>(42)
}
TK
"$c" pack base 1.0.0 base.tk base.tkl --source
"$c" pack top 1.0.0 top.tk top.tkl --source
"$c" pack base 1.0.0 base.tk copy.tkl --source
cmp base.tkl copy.tkl
zstd -tq base.tkl
cat base.tkl top.tkl > extra.tkl
"$c" new app
cd app
echo 'use lib(top)
fn main(): i32 { return if top.answer() == 42 { 0 } else { 1 } }' > src/main.tk
if "$c" add ../extra.tkl; then exit 1; fi
"$c" add ../top.tkl
if "$c" check > ../missing; then exit 1; fi
grep E_PACKAGE ../missing
"$c" add ../base.tkl
sha=$(sha256sum .tick-deps/base.tkl | cut -d' ' -f1)
grep -F "$sha" tick.lock
cp tick.lock ../expected
"$c" add ../base.tkl
cmp tick.lock ../expected
"$c" run --release
cp project.tkc ../project-without-limits.tkc
set_limits() {
    awk -v limits="$1" '/^}$/ { print "  \"limits\": {" limits "}," } { print }' \
        ../project-without-limits.tkc > project.tkc
}
set_limits 'modules: 2'
if "$c" check > ../module-limit; then exit 1; fi
grep -F 'limits.modules permits 2, observed at least 3' ../module-limit
source_bytes=$(wc -c < src/main.tk)
source_bytes=$((source_bytes + $(wc -c < ../top.tk) + $(wc -c < ../base.tk)))
set_limits "source-bytes: $source_bytes"
"$c" check
set_limits "source-bytes: $((source_bytes - 1))"
if "$c" check > ../source-limit; then exit 1; fi
grep -F "limits.source-bytes permits $((source_bytes - 1)), observed at least $source_bytes" ../source-limit
mv ../project-without-limits.tkc project.tkc
"$c" emit-object src/main.tk ../main.obj --target x86_64-pc-windows-gnu
echo '!' >> .tick-deps/base.tkl
if "$c" check > ../tamper; then exit 1; fi
grep E_PACKAGE_HASH ../tamper
cd ..
"$c" new other
cd other
"$c" add ../base.tkl
"$c" add ../top.tkl
cmp tick.lock ../expected
# Canonical package imports use the lockfile namespace directly.
cd ..
cat > canonical.tk <<'TK'
use base as helper
public type Value = i32
public fn answer(): Value {
    return helper.identity<i32>(42)
}
TK
"$c" pack canonical 1.0.0 canonical.tk canonical.tkl --source
"$c" new canonical-app
cd canonical-app
"$c" add ../base.tkl
"$c" add ../canonical.tkl
cat > src/main.tk <<'TK'
use canonical
fn main(): i32 {
    let value: canonical.Value = canonical.answer()
    return if value == 42 { 0 } else { 1 }
}
TK
"$c" run --release
cd ..
printf 'use project.local\npublic fn f() {}\n' > invalid-project-import.tk
if "$c" pack invalid 1.0.0 invalid-project-import.tk invalid.tkl --source; then exit 1; fi
