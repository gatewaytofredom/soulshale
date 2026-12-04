#!/usr/bin/env bash
# The fast checks of .github/workflows/ci.yml: formatting, clippy, the generated-file checks
# (codegen, egg, parity goldens) and the quick tier of the parity scenarios (#257; the full tier
# runs in ci.yml). Keep in sync with ci.yml.
set -uo pipefail
cd "$(dirname "$0")/.."
status=0
# Prune this checkout's stale build data first (#391); cheap when nothing is due.
cargo xtask clean-stale --auto || true
step() {
    local start=$SECONDS
    echo "== $*"
    "$@" || status=1
    echo "   ($((SECONDS - start)) s)"
}
# Formatting needs no build: it runs beside the other checks, its output comes last (#400).
fmt_log=$(mktemp)
{
    step cargo fmt --all --check
    step cargo fmt --check --manifest-path fuzz/Cargo.toml
    exit $status
} >"$fmt_log" 2>&1 &
fmt=$!
step python3 scripts/provenance.py headers
step cargo xtask codegen --check
step cargo xtask egg --check
step cargo xtask golden check
# Clippy with the clean-code ratchet (#502) runs beside the parity tests once their build is
# done (#400).
step cargo xtask parity quick -- cargo xtask lints
wait "$fmt" || status=1
cat "$fmt_log"
rm -f "$fmt_log"
exit $status
