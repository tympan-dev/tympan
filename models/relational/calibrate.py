#!/usr/bin/env python3
"""Soundness & single-clause mutant calibration runner for TympanPercept.als.

Verifies the Two Non-Negotiable Alloy Soundness Laws live with Alloy 6.2.0:
  1. Base model passes (`HappyPathFullFigure` SAT, all 6 `check` assertions A0..A5 UNSAT).
  2. Non-Tautology probe (`k10_no_domain_axioms`): deleting `fact HostScalingPhysics`,
     `fact TympanCheckerAndHostMechanism`, and `fact CanonicalFmtMechanism` makes EVERY
     assertion (`A0`..`A5`) flip from UNSAT to SAT.
  3. True Single-Clause Perturbation Mutants (`m01`..`m22`, covering all Fable `k01`..`k09`,
     `s01`..`s13`, and `P1`..`P4` audit probes): every single-clause mechanism mutation flips
     its exact target assertion from UNSAT to SAT.
"""
from __future__ import annotations

import concurrent.futures as cf
import json
import os
import pathlib
import subprocess
import sys
import tempfile

ALLOY = pathlib.Path(os.environ.get("ALLOY_BIN", "/home/tarek/.local/bin/alloy"))
MODEL = pathlib.Path(__file__).resolve().parent / "TympanPercept.als"

ASSERTIONS = [
    "AdmissibleLiveness_A0",
    "ZeroUncheckedInk_A1",
    "AstBlindDepiction_A2",
    "KitMultiChannelAndVoronoi_A3",
    "BilateralHostOffer_A4",
    "CanonicalFmtEquivalence_A5",
]

MUTANTS: list[tuple[str, str, str, str]] = [
    # --- A0 Liveness mutants (k04, s12, s13) ---
    (
        "m01_k04_safety_only_allows_refuse_all",
        "AdmissibleLiveness_A0",
        "  (ToolVerdict.accepted = TrueBool) <=> (",
        "  (ToolVerdict.accepted = TrueBool) => (",
    ),
    (
        "m02_s12_voronoi_forgets_endpoint_exclusion",
        "AdmissibleLiveness_A0",
        "    implies (TargetItem - f.boundTo - (f.boundTo :> Connector).src - (f.boundTo :> Connector).dst)",
        "    implies (TargetItem - f.boundTo)",
    ),
    (
        "m03_s13_reject_monochrome_secondary_channel",
        "AdmissibleLiveness_A0",
        "      ((c1.boundHue -> v -> c2.boundHue) in hueDistinctIn)\n      or (c2 in c1.secondaryChannelWith)",
        "      ((c1.boundHue -> v -> c2.boundHue) in hueDistinctIn)",
    ),
    # --- A1 Zero Unchecked Ink mutants (#502, k09, s08, s09) ---
    (
        "m04_502_k09_draw_free_bypasses_checked_scene",
        "ZeroUncheckedInk_A1",
        "  all op: InkOp | op.emitted = TrueBool => op.inCheckedScene = TrueBool",
        "  all op: (BoxInk + LabelInk) | op.emitted = TrueBool => op.inCheckedScene = TrueBool",
    ),
    (
        "m05_s08_drop_snapped_pixel_clear_in_scene_gate",
        "ZeroUncheckedInk_A1",
        "pred checkerSceneGate {\n  // Single kernel choke point: every item admitted to `CheckedScene` is verified clear\n  all op: InkOp | op.inCheckedScene = TrueBool => (\n    op.withinCheckedHull = TrueBool and\n    op.continuousClear = TrueBool and\n    op.snappedPixelClear = TrueBool and\n    op.apcaRoleContrastOk = TrueBool\n  )",
        "pred checkerSceneGate {\n  all op: InkOp | op.inCheckedScene = TrueBool => (\n    op.withinCheckedHull = TrueBool and\n    op.continuousClear = TrueBool and\n    op.apcaRoleContrastOk = TrueBool\n  )",
    ),
    (
        "m06_s09_drop_continuous_clear_in_scene_gate",
        "ZeroUncheckedInk_A1",
        "pred checkerSceneGate {\n  // Single kernel choke point: every item admitted to `CheckedScene` is verified clear\n  all op: InkOp | op.inCheckedScene = TrueBool => (\n    op.withinCheckedHull = TrueBool and\n    op.continuousClear = TrueBool and\n    op.snappedPixelClear = TrueBool and\n    op.apcaRoleContrastOk = TrueBool\n  )",
        "pred checkerSceneGate {\n  all op: InkOp | op.inCheckedScene = TrueBool => (\n    op.withinCheckedHull = TrueBool and\n    op.snappedPixelClear = TrueBool and\n    op.apcaRoleContrastOk = TrueBool\n  )",
    ),
    # --- A2 Claim-Erased Depiction & Curve Tangent mutants (s01, #503, #523, #506, s05, s07, G015, k02) ---
    (
        "m07_s01_drop_occlusion_clause_G04",
        "AstBlindDepiction_A2",
        "    no other: ZoneContourInk | other.emitted = TrueBool and other in z.contourInk.occludedBy",
        "",
    ),
    (
        "m08_drop_transverse_overlap_clause_G04",
        "AstBlindDepiction_A2",
        "    all other: z.contourInk.overlappingContours |\n      other.emitted = TrueBool => other in z.contourInk.transverseCrossings",
        "",
    ),
    (
        "m09_503_drop_zone_stranger_exclusion_G05",
        "AstBlindDepiction_A2",
        "    no (z.contourInk.insideContour & ((BoxInk - z.members.boxInk) & { b: BoxInk | b.emitted = TrueBool }))",
        "",
    ),
    (
        "m10_k02_allow_unowned_emitted_box_in_zone",
        "AstBlindDepiction_A2",
        "  all b: BoxInk | (b.emitted = TrueBool) <=> (some boxInk.b)",
        "",
    ),
    (
        "m11_523_chord_only_curve_crossing",
        "AstBlindDepiction_A2",
        "      q.emitted = TrueBool => q in p.localTangentAngleAtLeast30",
        "      q.emitted = TrueBool => q in p.chordAngleAtLeast30",
    ),
    (
        "m12_506_unbound_chromatic_hue_on_ungrouped",
        "AstBlindDepiction_A2",
        "  all e: Entity | (no e.semGroup) => (e.boxInk.inkHue = SlateHue)",
        "",
    ),
    (
        "m13_s05_drop_arrowhead_joins_route_end",
        "AstBlindDepiction_A2",
        "    c.headInk.joinsRouteEnd = TrueBool",
        "",
    ),
    (
        "m14_s07_allow_connector_self_loops",
        "AstBlindDepiction_A2",
        "    c.src != c.dst",
        "",
    ),
    (
        "m15_drop_ratio_zero_anchor_G015",
        "AstBlindDepiction_A2",
        "  all e: Entity |\n    (e.scaleKind = QuantRatio and e.encoding = LengthEncoding)\n      => e.boxInk.zeroAnchored = TrueBool",
        "",
    ),
    # --- A3 Kit Multi-Channel & Voronoi Attribution mutants (s03, P2, P3, s04, s06, s10, #504) ---
    (
        "m16_s03_drop_slate_distinct_normal_cvd",
        "KitMultiChannelAndVoronoi_A3",
        "    all v: (NormalVision + DichromacyCVD) | (SlateHue -> v -> c.boundHue) in hueDistinctIn",
        "",
    ),
    (
        "m17_P2_drop_slate_vs_grouped_monochrome",
        "KitMultiChannelAndVoronoi_A3",
        "    ((SlateHue -> MonochromeGrey -> c.boundHue) in hueDistinctIn) or (c.secondaryVsUngrouped = TrueBool)",
        "",
    ),
    (
        "m18_P3_drop_normal_vision_hue_distinct",
        "KitMultiChannelAndVoronoi_A3",
        "    (c1.boundHue -> NormalVision -> c2.boundHue) in hueDistinctIn",
        "",
    ),
    (
        "m19_s04_drop_voronoi_max_attach_dist_leq3",
        "KitMultiChannelAndVoronoi_A3",
        "    f.labelInk.inkDist[f.boundTo] <= 3",
        "",
    ),
    (
        "m20_s06_drop_label_min_clearance_geq1",
        "KitMultiChannelAndVoronoi_A3",
        "    all item: TargetItem | f.labelInk.inkDist[item] >= 1",
        "",
    ),
    (
        "m21_s10_voronoi_ignores_connectors",
        "KitMultiChannelAndVoronoi_A3",
        "    else (TargetItem - f.boundTo)",
        "    else (Entity - f.boundTo)",
    ),
    (
        "m22_504_drop_voronoi_margin_check",
        "KitMultiChannelAndVoronoi_A3",
        "    f.hasLeaderToTarget = TrueBool or\n      (all other: checkerVoronoiCompetitors[f] |\n        plus[f.labelInk.inkDist[f.boundTo], HostOffer.deltaAttr] <= f.labelInk.inkDist[other])",
        "",
    ),
    # --- A4 Bilateral Host Offer mutants (s11, k05/k06 #507) ---
    (
        "m23_s11_drop_retypeset_and_extent",
        "BilateralHostOffer_A4",
        "  EmbedPlacement.retypesetForOffer = TrueBool\n  EmbedPlacement.sceneW <= HostOffer.wMax\n  EmbedPlacement.sceneH <= HostOffer.hMax",
        "",
    ),
    (
        "m24_507_k05_host_post_raster_shrink",
        "BilateralHostOffer_A4",
        "  EmbedPlacement.hostPlacedAtScale1to1 = TrueBool",
        "",
    ),
    # --- A5 Canonical fmt mutants (k01 no-op fmt, P4 meaning-collapsing constant fmt) ---
    (
        "m25_k01_noop_fmt_order_sensitive",
        "CanonicalFmtEquivalence_A5",
        "  all s1, s2: SourceDoc | (s1.fmtBytes = s2.fmtBytes) <=> (s1.docMeaning = s2.docMeaning)",
        "  all s: SourceDoc | s.fmtBytes = s.rawDocBytes",
    ),
    (
        "m26_P4_constant_fmt_collapses_distinct_meaning",
        "CanonicalFmtEquivalence_A5",
        "  all s1, s2: SourceDoc | (s1.fmtBytes = s2.fmtBytes) <=> (s1.docMeaning = s2.docMeaning)",
        "  all s1, s2: SourceDoc | (s1.docMeaning = s2.docMeaning) => (s1.fmtBytes = s2.fmtBytes)",
    ),
]


def replace_once(src: str, old: str, new: str, label: str) -> str:
    # Restrict single-clause mutations strictly to Section 5 (System Mechanisms)
    sec5_start = src.index("// 5. System Mechanisms")
    sec6_start = src.index("// 6. Non-Vacuity")
    mech = src[sec5_start:sec6_start]
    cnt = mech.count(old)
    if cnt != 1:
        raise RuntimeError(f"[{label}] expected snippet once in Section 5, found {cnt}:\n{old}")
    return src[:sec5_start] + mech.replace(old, new, 1) + src[sec6_start:]


def run_alloy(als_path: pathlib.Path, out_dir: pathlib.Path, cmd_name: str | None = None) -> dict:
    env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY")}
    args = [str(ALLOY), "exec", "-f", "-s", "minisat", "-o", str(out_dir)]
    if cmd_name is not None:
        args.extend(["-c", cmd_name])
    args.append(str(als_path))
    proc = subprocess.run(args, env=env, capture_output=True, text=True)
    receipt = out_dir / "receipt.json"
    if not receipt.exists():
        raise RuntimeError(
            f"Alloy failed without receipt (rc={proc.returncode}):\nSTDOUT:\n{proc.stdout}\nSTDERR:\n{proc.stderr}"
        )
    data = json.loads(receipt.read_text())
    data["_rc"] = proc.returncode
    return data


def is_sat(cmd_entry: dict) -> bool:
    return bool(cmd_entry.get("solution"))


def make_k10_no_domain_axioms(src: str) -> str:
    start = src.index("// Physical scaling law of Host placement")
    end = src.index("// ============================================================================\n// 6. Non-Vacuity")
    return src[:start] + src[end:]


def main() -> int:
    src = MODEL.read_text()
    with tempfile.TemporaryDirectory(prefix="alloy-tympan-cal-") as tmp:
        tmp_path = pathlib.Path(tmp)

        print("=== 1. Base model (TympanPercept.als) ===", flush=True)
        base_data = run_alloy(MODEL, tmp_path / "base")
        for name, entry in base_data["commands"].items():
            print(f"  {name}: {'SAT' if is_sat(entry) else 'UNSAT'} (expects={entry.get('expects')})", flush=True)
        if base_data["_rc"] != 0:
            print("FAIL: base model did not match all expects!", file=sys.stderr)
            return 1

        print("\n=== 2. Non-tautology probe (k10_no_domain_axioms) ===", flush=True)
        probe_als = tmp_path / "k10_no_domain_axioms.als"
        probe_als.write_text(make_k10_no_domain_axioms(src))
        for inv in ASSERTIONS:
            res = run_alloy(probe_als, tmp_path / f"probe_{inv}", inv)
            sat = is_sat(res["commands"][inv])
            print(f"  k10_no_domain_axioms :: {inv}: {'SAT (non-tautological)' if sat else 'UNSAT (TAUTOLOGY!)'}", flush=True)
            if not sat:
                print(f"FAIL: {inv} is tautological!", file=sys.stderr)
                return 1

        print("\n=== 3. True single-clause perturbation mutants (m01..m26) ===", flush=True)
        jobs: list[tuple[str, str, pathlib.Path, pathlib.Path]] = []
        for mname, target, old, new in MUTANTS:
            mals = tmp_path / f"{mname}.als"
            mals.write_text(replace_once(src, old, new, mname))
            jobs.append((mname, target, mals, tmp_path / f"out_{mname}"))

        def exec_job(job: tuple[str, str, pathlib.Path, pathlib.Path]) -> tuple[str, str, bool]:
            mname, target, mals, out_dir = job
            res = run_alloy(mals, out_dir, target)
            return mname, target, is_sat(res["commands"][target])

        failed = False
        with cf.ThreadPoolExecutor(max_workers=6) as pool:
            for mname, target, sat in pool.map(exec_job, jobs):
                print(f"  {mname} -> {target}: {'SAT (killed)' if sat else 'UNSAT (SURVIVED!)'}", flush=True)
                if not sat:
                    failed = True
        if failed:
            print("FAIL: one or more mutants survived!", file=sys.stderr)
            return 1

    print("\nPASS: TympanPercept.als verified (base UNSAT, k10_no_domain_axioms all 6 SAT, all 26 mutants killed).", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
