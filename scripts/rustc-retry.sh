#!/usr/bin/env bash
# RUSTC_WRAPPER set by scripts/mem-guard.sh: runs rustc (through the caller's own wrapper, e.g.
# sccache) and repeats the compile once when it was killed by signal 9, which on a shared machine
# is the OOM killer, never a fault of the code. Every other failure is passed on unchanged.
set -u
if [ "${MEM_GUARD_BUILD_JOBS:-unset}" = unset ]; then
    unset CARGO_BUILD_JOBS
else
    export CARGO_BUILD_JOBS=$MEM_GUARD_BUILD_JOBS
fi
cmd=("$@")
[ -n "${MEM_GUARD_INNER_WRAPPER:-}" ] && cmd=("$MEM_GUARD_INNER_WRAPPER" "$@")
tmp=$(mktemp -d) || exec "${cmd[@]}"
trap 'rm -rf "$tmp"' EXIT
# stderr streams live (cargo starts dependent crates on rustc's metadata notice); stdout is only
# printed once rustc is done, since sccache reports the kill there.
exec 3> >(tee "$tmp/err" >&2)
filter=$!
"${cmd[@]}" >"$tmp/out" 2>&3
status=$?
exec 3>&-
wait "$filter"
if [ "$status" -eq 137 ] || grep -q '^sccache: Compile terminated by signal 9' "$tmp/out"; then
    echo "rustc-retry: compile killed by signal 9 (out of memory?), repeating it once" >&2
    sleep 10
    # Artifact notices the killed run already sent must not reach cargo a second time.
    artifact='"$message_type":"artifact"'
    grep -qF "$artifact" "$tmp/err" || artifact='"$message_type":"none"'
    exec 3> >(grep --line-buffered -vF "$artifact" >&2)
    filter=$!
    "${cmd[@]}" 2>&3
    status=$?
    exec 3>&-
    wait "$filter"
    exit "$status"
fi
cat "$tmp/out"
exit "$status"
