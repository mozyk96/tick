#!/bin/bash
# Run from the repository root. Only tokenizes source; never builds or runs it.
set -euo pipefail
out=${1:?usage: scan.sh OUTPUT_DIRECTORY [SOURCE_MANIFEST]}
manifest=${2:-build/tss-research/sources.json}
mkdir -p "$out"
exec 9>"$out/scan.lock"
flock -n 9
if [ -e "$out/sources.json" ]; then
    cmp "$manifest" "$out/sources.json"
else
    cp "$manifest" "$out/sources.json"
fi
script=experiments/safety-synthesis/real/extract.py
sha256sum "$script" "${script%/*}/ctok.py" >"$out/scanner.sha256.tmp"
if [ -e "$out/scanner.sha256" ]; then
    cmp "$out/scanner.sha256.tmp" "$out/scanner.sha256"
fi
mv "$out/scanner.sha256.tmp" "$out/scanner.sha256"
printf '%s\n' 'max_workers=2' 'timeout_seconds_per_project=180' \
    'virtual_memory_kib_per_worker=1572864' 'target_fragments_per_project=240' \
    'max_fragments_per_file=8' >"$out/scan.conf"
export out script
python3 -B - "$out/sources.json" <<'PY' | xargs -0 -r -n 3 -P 2 bash -c '
    set -eu
    project=$1 root=$2 revision=$3
    test -d "$root"
    if [ ! -f "$out/$project.jsonl" ]; then
        ulimit -v 1572864
        timeout -k 5s 180s python3 -B "$script" "$root" "$out/$project.jsonl.tmp" \
            --project "$project" --commit "$revision" --limit 240 --max-per-file 8 \
            >"$out/$project.log" 2>&1
        mv "$out/$project.jsonl.tmp" "$out/$project.jsonl"
    fi
' _
import json
import sys

for project, source in sorted(json.load(open(sys.argv[1])).items()):
    if source["c_family_files"]:
        for field in (project, source["path"], source["revision"]):
            sys.stdout.write(field + "\0")
    else:
        print(f"{project}: no C-family sources; extractor does not model Rust", file=sys.stderr)
PY
