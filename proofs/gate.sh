#!/usr/bin/env bash
# End-to-end proof gate for Tympan (tauten 2.10 / v2.10.0):
# 1. Charon + Aeneas extraction of crates/tympan-kernel with -abort-on-error
#    and zero-drift check against proofs/Extracted/.
# 2. `lake build TautenMachine.Calibrate Extracted Proofs Audit` (full axiom
#    audit: only propext, Classical.choice, Quot.sound; prebuilt offline
#    TautenMachine at /opt/tauten-machine).
# 3. Single-session in-Lean kernel calibration (`proofs/Calibrate.lean`),
#    emitting `CALIBRATE_SUMMARY ... failures=0` checked by `cargo-tauten proofs`.
#
# Usage inside ghcr.io/tauten-dev/tauten-lean:v2.10.0:
#   cargo-tauten proofs --script /workspace/proofs/gate.sh
#   bash proofs/gate.sh [--extract-only]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
MODE="${1:-gate}"
STARTED="$(date +%s)"
stamp() { echo "[$(( $(date +%s) - STARTED ))s] $*"; }

TMP_DIR="$(mktemp -d /tmp/tympan-proof-gate.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT

# 1. Charon + Aeneas extraction and drift check for crates/tympan-kernel.
stamp "extract: charon $(charon version) / aeneas $(aeneas -version)"
EXTRACT_OUT="$TMP_DIR/kernel-extract"
sh "$ROOT/proofs/extract.sh" "$ROOT/crates/tympan-kernel" "$EXTRACT_OUT" -- -abort-on-error

if [[ "$MODE" == "--extract-only" ]]; then
  if grep -Eq '^[[:space:]]*axiom[[:space:]]' "$EXTRACT_OUT"/*.lean; then
    echo "FAIL: extracted Lean contains opaque axioms" >&2
    exit 1
  fi
  stamp "extract-only: OK (0 axioms)"
  exit 0
fi

stamp "drift check against proofs/Extracted"
if ! diff -ru "$ROOT/proofs/Extracted" "$EXTRACT_OUT"; then
  echo "FAIL: proofs/Extracted differs from fresh translation of crates/tympan-kernel; run 'scripts/proofs refresh'" >&2
  exit 1
fi

# 2. Prepare an isolated Lake working copy (reusing prebuilt image mathlib/aeneas
#    packages and optional persistent TAUTEN_LAKE_CACHE volume).
LAKE_CACHE="${TAUTEN_LAKE_CACHE:-${TYMPAN_LAKE_CACHE:-$TMP_DIR/lake-cache}}"
mkdir -p "$LAKE_CACHE/packages" "$LAKE_CACHE/build"
if [[ -d /work/proofs/.lake/packages ]]; then
  for pkg in /work/proofs/.lake/packages/*; do
    base="$(basename "$pkg")"
    if [[ ! -e "$LAKE_CACHE/packages/$base" ]]; then
      ln -s "$pkg" "$LAKE_CACHE/packages/$base"
    fi
  done
fi

PROOFS_WORK="$TMP_DIR/proofs"
cp -a "$ROOT/proofs" "$PROOFS_WORK"
rm -rf "$PROOFS_WORK/.lake"
ln -s "$LAKE_CACHE" "$PROOFS_WORK/.lake"

stamp "lake build (TautenMachine.Calibrate, Extracted, Proofs, Audit)"
(
  cd "$PROOFS_WORK"
  lake build TautenMachine.Calibrate Extracted Proofs Audit
)

# 3. Single-session in-Lean kernel calibration (all 46 claims).
stamp "in-Lean calibration (Calibrate.lean)"
(
  cd "$PROOFS_WORK"
  lake env lean Calibrate.lean
)

stamp "proofs gate: OK"
