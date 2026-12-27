#!/usr/bin/env python3
"""Check that every `promoted` line in diagnostics.toml has its matching row in docs/spec/reading.md."""

from __future__ import annotations

import pathlib
import re
import sys

SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+$")


def parse_catalogue(text: str) -> tuple[dict[str, str], list[str]]:
    """Return ({code: promoted_version}, errors) from diagnostics.toml text."""
    promoted: dict[str, str] = {}
    errors: list[str] = []
    current: str | None = None
    for lineno, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("[") and line.endswith("]"):
            current = line[1:-1]
            continue
        if line.startswith("promoted = "):
            if current is None:
                errors.append(f"diagnostics.toml:{lineno}: promoted outside a code table")
                continue
            if not current.startswith("W"):
                errors.append(
                    f"diagnostics.toml:{lineno}: only W codes may be promoted, not {current}"
                )
                continue
            value = line.removeprefix("promoted = ")
            if not (value.startswith('"') and value.endswith('"')):
                errors.append(f"diagnostics.toml:{lineno}: promoted must be a quoted string")
                continue
            version = value[1:-1]
            if not SEMVER_RE.match(version):
                errors.append(
                    f"diagnostics.toml:{lineno}: promoted version {version!r} must be x.y.z"
                )
                continue
            promoted[current] = version
    return promoted, errors


def parse_record(text: str) -> tuple[dict[str, str], list[str]]:
    """Return ({code: promoted_column}, errors) from the Rules table in docs/spec/reading.md."""
    rows: dict[str, str] = {}
    errors: list[str] = []
    in_table = False
    for lineno, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if line.startswith("| Code | Rule | Limit |"):
            in_table = True
            continue
        if not in_table:
            continue
        if not line.startswith("|"):
            break
        if line.startswith("|---"):
            continue
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        if len(cells) != 7:
            errors.append(
                f"docs/spec/reading.md:{lineno}: expected 7 columns, found {len(cells)}"
            )
            continue
        code = cells[0]
        promoted = cells[6]
        if code in rows:
            errors.append(f"docs/spec/reading.md:{lineno}: duplicate row for {code}")
            continue
        rows[code] = promoted
    if not in_table:
        errors.append("docs/spec/reading.md: missing Rules table")
    return rows, errors


def check_texts(catalogue_text: str, record_text: str) -> list[str]:
    promoted, errors = parse_catalogue(catalogue_text)
    rows, record_errors = parse_record(record_text)
    errors.extend(record_errors)
    for code, version in sorted(promoted.items()):
        if code not in rows:
            errors.append(
                f"{code} has promoted = \"{version}\" in diagnostics.toml "
                "but no row in docs/spec/reading.md"
            )
        elif rows[code] != version:
            errors.append(
                f"{code} has promoted = \"{version}\" in diagnostics.toml "
                f"but docs/spec/reading.md says {rows[code]!r}"
            )
    for code, cell in sorted(rows.items()):
        if SEMVER_RE.match(cell) and promoted.get(code) != cell:
            errors.append(
                f"{code} says promoted {cell!r} in docs/spec/reading.md "
                "but diagnostics.toml has no matching promoted line"
            )
    return errors


def self_test() -> None:
    good_cat = (
        '[W022]\nslug = "duplicate-edge"\nseverity = "warning"\n'
        'description = "Dup."\npromoted = "0.6.0"\n'
    )
    good_rec = (
        "## Rules\n\n"
        "| Code | Rule | Limit | Cure rate | False rate | Reader agreement | Promoted |\n"
        "|---|---|---|---|---|---|---|\n"
        "| W022 | Same edge twice | 1 | n/a | n/a | n/a | 0.6.0 |\n"
        "| W025 | Crowded side | 3 | — | — | — | — |\n"
    )
    assert check_texts(good_cat, good_rec) == [], check_texts(good_cat, good_rec)

    missing_row = good_rec.replace("| W022 | Same edge twice | 1 | n/a | n/a | n/a | 0.6.0 |\n", "")
    assert any("no row" in e for e in check_texts(good_cat, missing_row))

    mismatch = good_rec.replace("0.6.0", "0.7.0")
    assert any("0.7.0" in e for e in check_texts(good_cat, mismatch))

    unpromoted_in_cat = good_cat.replace('promoted = "0.6.0"\n', "")
    assert any("no matching promoted line" in e for e in check_texts(unpromoted_in_cat, good_rec))

    non_w = '[G001]\nslug = "x"\nseverity = "error"\ndescription = "x."\npromoted = "0.6.0"\n'
    assert any("only W codes" in e for e in check_texts(non_w, good_rec))


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return 0
    root = pathlib.Path(__file__).resolve().parent.parent
    catalogue = (root / "diagnostics.toml").read_text(encoding="utf-8")
    record = (root / "docs/spec/reading.md").read_text(encoding="utf-8")
    errors = check_texts(catalogue, record)
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
