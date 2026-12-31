#!/bin/sh
# Regenerate proofs/Extracted/ inside ghcr.io/tauten-dev/tauten-lean:v2.10.0 and
# copy it out as host-owned files. Run `cargo fmt` first (the translation
# records source line numbers), then commit the result: proofs/gate.sh refuses
# any drift.
set -eu
cd "$(dirname "$0")/.."
IMAGE="${PROOFS_IMAGE:-ghcr.io/tauten-dev/tauten-lean:v2.10.0}"
fresh="$(mktemp)"
trap 'rm -f "$fresh"' EXIT
docker run --rm -i \
    --cpus="${TAUTEN_PROOFS_CPUS:-4}" \
    --memory="${TAUTEN_PROOFS_MEMORY:-8g}" \
    --memory-swap="${TAUTEN_PROOFS_MEMORY:-8g}" \
    --cpu-shares="${TAUTEN_PROOFS_CPU_SHARES:-256}" \
    -v "$PWD:/workspace:ro" \
    -w /workspace \
    "$IMAGE" \
    sh -c '
        set -eu
        sh proofs/extract.sh crates/tympan-kernel /tmp/fresh/Extracted -- -abort-on-error >&2
        tar -C /tmp/fresh -cf - Extracted
    ' > "$fresh"
rm -rf proofs/Extracted
tar -C proofs -xf "$fresh"
echo "refreshed: proofs/Extracted ($(ls proofs/Extracted | tr '\n' ' '))"
