#!/usr/bin/env bash
# The fast checks of .github/workflows/ci.yml: formatting, clippy, the generated-file checks
# (codegen, egg, parity goldens) and the quick tier of the parity scenarios (#257; the full tier
# runs in ci.yml). Keep in sync with ci.yml. Not here: the binary size check (`cargo xtask
# size`, an optimised build of the server; ci.yml's size job).
set -uo pipefail
cd "$(dirname "$0")/.."

# On a shared build machine, set QUICK_CHECK_SLOTS to a directory: the checks of the committed
# HEAD then run in one of QUICK_CHECK_SLOT_COUNT (default 4) persistent worktrees below it, each
# with its own target directory (#519). Checks from different checkouts never wait for each
# other's cargo lock, and since a slot only rewrites the files that differ from its last run,
# its build stays warm: a fresh worktree or a target directory shared across checkouts rebuilds
# every workspace crate.
run_in_slot() {
    local root=$QUICK_CHECK_SLOTS count=${QUICK_CHECK_SLOT_COUNT:-4}
    local sha src start n i='' slot
    sha=$(git rev-parse HEAD) || return 97
    src=$(pwd -P)
    mkdir -p "$root" || return 97
    (
        flock 8
        [ -d "$root/repo.git" ] || git init -q --bare "$root/repo.git"
    ) 8>"$root/init.lock" || return 97
    # The same checkout usually gets the same slot again: the least to rebuild.
    start=$(($(printf %s "$src" | cksum | cut -d' ' -f1) % count))
    for ((n = 0; n < count; n++)); do
        exec 9>"$root/slot$(((start + n) % count)).lock" || return 97
        if flock -n 9; then
            i=$(((start + n) % count))
            break
        fi
    done
    if [ -z "$i" ]; then
        i=$start
        echo "(all $count quick-check slots busy: waiting for slot $i)"
        exec 9>"$root/slot$i.lock" && flock 9 || return 97
    fi
    slot=$root/slot$i
    git -C "$root/repo.git" fetch -q --no-tags "$src" "+HEAD:refs/slots/$i" || return 97
    # A slot whose worktree entry in repo.git is gone (pruned, cleaned up) is made anew.
    if git -C "$slot" rev-parse --git-dir >/dev/null 2>&1; then
        git -C "$slot" checkout -q -f --detach "$sha" && git -C "$slot" clean -q -fd || return 97
    else
        rm -rf "$slot"
        git -C "$root/repo.git" worktree prune
        git -C "$root/repo.git" worktree add -q --detach "$slot" "$sha" || return 97
    fi
    echo "(quick-check slot $i: $slot)"
    cd "$slot" || return 97
    # The lock on fd 9 stays held by the checks until they end.
    QUICK_CHECK_SLOTS='' CARGO_TARGET_DIR="$root/target$i" exec bash scripts/quick-check.sh
}
if [ -n "${QUICK_CHECK_SLOTS:-}" ]; then
    run_in_slot
    exit $?
fi

# Fewer parallel jobs when memory is short, and a compile killed by the OOM killer is repeated
# once instead of failing the check (#519).
. scripts/mem-guard.sh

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
