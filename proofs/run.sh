#!/bin/sh
# The proof gate, from the host: checks that the toolchain is there, then
# runs proofs/gate.py in the pinned image (proofs/compose.yaml). This is
# the `[gate] command` of proofs/claims.toml, which `cargo tauten proofs`
# runs. A missing tool is reported as a `tools: missing` result line (and
# exit 3), never as a pass.
#
#   sh proofs/run.sh                         # the gate
#   sh proofs/run.sh python3 proofs/gate.py --refresh   # print a fresh extraction (refresh.sh)
set -u
cd "$(dirname "$0")/.."
image="${PROOFS_IMAGE:-ghcr.io/tauten-dev/proofs-toolchain:lean-4.35.0-aeneas-c5eb4a2-charon-8cae8fd}"
missing() {
    printf 'TAUTEN-PROOFS {"stage":"tools","status":"missing","detail":"%s"}\n' "$1"
    echo "proofs: $1" >&2
    exit 3
}
command -v docker >/dev/null 2>&1 || missing "docker is not installed"
docker info >/dev/null 2>&1 || missing "the docker daemon is not reachable"
docker compose version >/dev/null 2>&1 || missing "docker compose is not available"
docker image inspect "$image" >/dev/null 2>&1 \
    || missing "the proofs image $image is not present; pull it first (about 20 GB)"
# The locked base, not the release-specific layers above it (#153).
# An unlabeled standalone image identifies only itself. Never reuse an
# inherited value if inspection fails.
TAUTEN_PROOFS_TOOLCHAIN_ID=$(docker image inspect --format \
    '{''{with index .Config.Labels "dev.tauten.proofs-toolchain"}}{''{.}}{''{else}}{''{.Id}}{''{end}}' \
    "$image") || missing "cannot identify the proof toolchain"
printf '%s\n' "$TAUTEN_PROOFS_TOOLCHAIN_ID" | grep -Eq '^sha256:[0-9a-f]{64}$' \
    || missing "invalid proof toolchain identity"
export TAUTEN_PROOFS_TOOLCHAIN_ID
# The container's CPU allowance (compose `cpus`). Docker refuses one above
# the daemon's CPU count, so the default of 8 is cut down to it.
if [ -z "${TAUTEN_PROOFS_CPUS:-}" ]; then
    host_cpus="$(docker info --format '{''{.NCPU}}' 2>/dev/null)"
    case "$host_cpus" in '' | *[!0-9]* | 0*) host_cpus=1 ;; esac
    TAUTEN_PROOFS_CPUS=$(( host_cpus < 8 ? host_cpus : 8 ))
    export TAUTEN_PROOFS_CPUS
fi
PROOFS_IMAGE="$image" exec docker compose -f proofs/compose.yaml run --rm -T proofs \
    sh /repo/proofs/container.sh "$@"
