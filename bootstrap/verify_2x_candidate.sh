#!/bin/bash
# Local development-candidate gate. No tags, releases or seed replacement.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
    ""|--package) ;;
    *) echo "usage: $0 [--package]" >&2; exit 2 ;;
esac
sh bootstrap/bootstrap.sh --dev -o build/tick
export TICK="$PWD/build/tick" TICK_STDLIB="$PWD/stdlib"
"$TICK" check bootstrap/compiler.tk
python3 -B tests/run_tests.py
bash bootstrap/verify_1x_sdk.sh "$TICK"
python3 -B docs/render.py --check
example_dir=$(mktemp -d)
trap 'rm -rf "$example_dir"' EXIT
"$TICK" build examples/glide-session --release -o "$example_dir/glide-session"
if [[ "${1:-}" == --package ]]; then
    sh packaging/package_linux.sh build/candidate-linux
    (cd build/candidate-linux && sha256sum -c SHA256SUMS)
fi
echo "Tick development candidate passed local gates. Native Windows, hardware Vulkan, cross-host seeds and strict release gates remain separate."
