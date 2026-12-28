#!/usr/bin/env python3
"""Build and test a release of this tree, and publish it only when told to.

    scripts/release.py              dry run: build, check, package, test, print what would go out
    scripts/release.py --publish    the same, then create the GitHub release (the owner's word)
    scripts/release.py compare A B  every figure with two tympan binaries, byte for byte

The version is the one in Cargo.toml and the commit is HEAD, so the script releases whatever
tree it is run in. That tree must be clean: the build is of `git archive HEAD`, unpacked under
target/release-dist/. The static binary is built with musl in a pinned rust:alpine container and
compared with an ordinary build of the same source over every figure in the repository. The
archive is then run in containers of old and new distributions, and the installer is run
against a local server. Images the script had to pull are removed again.

Needs Docker, curl, git, the Rust toolchain of rust-toolchain.toml and Python 3.11+;
--publish also needs gh. docs/releasing.md says what to do before and after.
"""
from __future__ import annotations

import argparse
import contextlib
import functools
import gzip
import hashlib
import http.server
import io
import json
import os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import threading
import tomllib

ROOT = Path(__file__).resolve().parent.parent
REPOSITORY = "tympan-dev/tympan"
TARGET = "x86_64-unknown-linux-musl"
# The image the sibling projects build their static binaries in (rustc 1.98.0).
BUILDER = "rust@sha256:a10e64dd139b7387337c7fbe8aca31b959b57b2fd4c8ae20a02cf1d6ea424dce"
# Old and new, with glibc and without.
DISTRIBUTIONS = (
    "centos:7",
    "ubuntu:16.04",
    "debian:trixie-slim",
    "ubuntu:26.04",
    "fedora:latest",
    "alpine:3.12",
    "alpine:latest",
    "busybox:latest",
)


class ReleaseError(Exception):
    pass


def require(condition, message):
    if not condition:
        raise ReleaseError(message)


def say(text: str):
    print(f"release: {text}", flush=True)


def run(*argv, **kwargs) -> subprocess.CompletedProcess:
    argv = [str(a) for a in argv]
    done = subprocess.run(argv, cwd=kwargs.pop("cwd", ROOT), text=True, check=False,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, **kwargs)
    require(done.returncode == 0,
            f"{' '.join(argv)} exited {done.returncode}\n{done.stdout[-4000:]}{done.stderr[-4000:]}")
    return done


def output(*argv, **kwargs) -> str:
    return run(*argv, **kwargs).stdout.strip()


def sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def version_of(root: Path) -> str:
    return tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]


def archive_name(version: str) -> str:
    return f"tympan-{version}-{TARGET}"


# --- the comparison of two builds ---------------------------------------------

def figures(root: Path, scratch: Path) -> list[Path]:
    """Every figure in the repository (fixtures that are refused included: what a build says
    about them must agree too) and the TOML examples of the guides."""
    found = sorted(
        path for top in ("gallery", "examples", "crates", "tests")
        for path in (root / top).rglob("*.toml")
        if path.name not in ("Cargo.toml", "kit.toml") and "target" not in path.relative_to(root).parts
    )
    scratch.mkdir(parents=True, exist_ok=True)
    for page in (root / "docs/guide.md", *sorted((root / "docs/guide").glob("*.md"))):
        blocks = re.findall(r"^```toml[^\n]*\n(.*?)^```", page.read_text(), re.M | re.S)
        for n, block in enumerate(blocks):
            path = scratch / f"{page.stem}-{n}.toml"
            path.write_text(block)
            found.append(path)
    return found


# Colours by value, whose arithmetic the built-in kit's figures barely reach.
OWN_COLORS = """[figure]
title = "Colours of our own"
alt = "Six boxes in colours given by value, joined in a row."
areas = "a b c d e f"
[colors]
rust = "#B4530F"
ink = "#0A0A12"
pale = "#FDF6B2"
sea = "oklch(0.62 0.11 214)"
plum = "oklch(45% 0.19 330)"
loud = "oklch(0.7 0.37 150)"
[box.a]
label = "Rust"
color = "rust"
[box.b]
label = "Ink"
color = "ink"
[box.c]
label = "Pale"
color = "pale"
[box.d]
label = "Sea"
color = "sea"
[box.e]
label = "Plum"
color = "plum"
[box.f]
label = "Loud"
color = "loud"
[[edge]]
from = "a"
to = "b"
[[edge]]
from = "c"
to = "d"
[[edge]]
from = "e"
to = "f"
"""


def renders(binary: Path, figure: Path, directory: Path, kit: Path | None = None) -> dict[str, bytes]:
    """What a binary says and draws for one figure: the report, and SVG, PNG and GIF, light and
    dark, the PNG and SVG also snapped for a placed width."""
    directory.mkdir(parents=True)
    results = {}

    def one(label, *arguments):
        done = subprocess.run([binary, *arguments, *(("--kit", kit) if kit else ())], cwd=directory,
                              capture_output=True, check=False, timeout=300)
        results[label] = bytes([done.returncode & 255]) + done.stdout

    one("check", "check", figure, "--geometry")
    for theme in ("light", "dark"):
        for name, extra in ((f"{theme}.svg", ()), (f"{theme}.png", ()), (f"{theme}.gif", ()),
                            (f"{theme}.830.png", ("--width", "830", "--scale", "2")),
                            (f"{theme}.830.svg", ("--snap-width", "830"))):
            one(f"run {name}", "render", figure, "--theme", theme, "-o", name, *extra)
    for path in directory.iterdir():
        results[path.name] = path.read_bytes()
    shutil.rmtree(directory)
    return results


def compare(first: Path, second: Path, root: Path = ROOT):
    with tempfile.TemporaryDirectory(prefix="tympan-compare-") as scratch:
        scratch = Path(scratch)
        every = figures(root, scratch / "guide")
        require(len(every) > 40, f"found only {len(every)} figures")
        (scratch / "own-colors.toml").write_text(OWN_COLORS)
        every.append(scratch / "own-colors.toml")
        for theme in ("light", "dark"):
            done = subprocess.run([first.resolve(), "render", every[-1], "--theme", theme, "-o", scratch / "own.svg"],
                                  capture_output=True, check=False)
            require(done.returncode == 0, f"the figure of own colours is refused: {done.stdout.decode()[:2000]}")
        # The gallery again in the second kit: other colours, type and corners.
        drawings = [(figure, None) for figure in every]
        drawings += [(figure, root / "kits/drafting") for figure in every
                     if figure.parent.parent == root / "gallery" and figure.parent.name in ("tympan", "showcase")]

        def one(item):
            n, (figure, kit) = item
            a = renders(first.resolve(), figure, scratch / f"{n}a", kit)
            b = renders(second.resolve(), figure, scratch / f"{n}b", kit)
            differ = sorted(k for k in a.keys() | b.keys() if a.get(k) != b.get(k))
            images = sum(k.endswith((".svg", ".png", ".gif")) and not k.startswith("run ") for k in a)
            return figure.name + (f" (kit {kit.name})" if kit else ""), differ, images

        with ThreadPoolExecutor(max_workers=min(16, os.cpu_count() or 1)) as pool:
            results = list(pool.map(one, enumerate(drawings)))
    different = [f"{name}: {', '.join(differ)}" for name, differ, _ in results if differ]
    require(not different, "the two builds differ:\n  " + "\n  ".join(different))
    say(f"identical over {len(results)} drawings of {len(every)} figures: "
        f"{sum(r[2] for r in results)} images and every report")


# --- the static binary -----------------------------------------------------------

def is_static(data: bytes) -> bool:
    """A 64-bit x86 ELF with no interpreter and no shared library it needs."""
    if data[:6] != b"\x7fELF\x02\x01" or data[18:20] != b"\x3e\x00":
        return False
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    size, count = struct.unpack_from("<HH", data, 0x36)
    for n in range(count):
        kind, _, offset, _, _, length = struct.unpack_from("<IIQQQQ", data, phoff + n * size)
        if kind == 3:  # PT_INTERP
            return False
        if kind == 2:  # PT_DYNAMIC, which a static PIE keeps to relocate itself
            for at in range(offset, offset + length, 16):
                tag = struct.unpack_from("<q", data, at)[0]
                if tag == 0:
                    break
                if tag == 1:  # DT_NEEDED
                    return False
    return True


def export(dist: Path) -> tuple[Path, str]:
    """A clean checkout of HEAD under `dist`, and the commit."""
    status = output("git", "status", "--porcelain")
    require(not status, f"the tree is not clean; commit first:\n{status}")
    commit = output("git", "rev-parse", "HEAD")
    source = dist / "src"
    source.mkdir(parents=True)
    archive = subprocess.run(["git", "archive", "--format=tar", commit], cwd=ROOT, capture_output=True, check=True)
    with tarfile.open(fileobj=io.BytesIO(archive.stdout)) as tar:
        tar.extractall(source, filter="data")
    return source, commit


def in_builder(source: Path, cache: Path, commit: str, command: str, network: bool) -> str:
    for name in ("cargo-home", "static"):
        (cache / name).mkdir(parents=True, exist_ok=True)
    return output(
        "docker", "run", "--rm", *([] if network else ["--network", "none"]),
        "--user", f"{os.getuid()}:{os.getgid()}",
        "-v", f"{source}:/src:ro", "-v", f"{cache / 'cargo-home'}:/cargo", "-v", f"{cache / 'static'}:/target",
        "-w", "/src", "-e", "HOME=/tmp", "-e", "CARGO_HOME=/cargo", "-e", "CARGO_TARGET_DIR=/target",
        "-e", f"CARGO_BUILD_JOBS={os.environ.get('CARGO_BUILD_JOBS', '8')}",
        "-e", f"RUSTUP_TOOLCHAIN=1.98.0-{TARGET}", "-e", f"TYMPAN_COMMIT={commit}",
        BUILDER, "sh", "-ec", command)


def build(source: Path, cache: Path, commit: str) -> tuple[Path, Path, dict]:
    say(f"static musl build ({BUILDER.split('@')[0]}@{BUILDER[-12:]}) and ordinary build in parallel")

    def build_static() -> tuple[Path, dict]:
        in_builder(source, cache, commit, "cargo fetch --locked", network=True)
        metadata = json.loads(in_builder(
            source, cache, commit,
            f"cargo build --release --locked --offline -p tympan --target {TARGET} >&2; "
            "cp \"$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html\" /target/; "
            f"cargo metadata --format-version 1 --locked --offline --filter-platform {TARGET}", network=False))
        return cache / "static" / TARGET / "release/tympan", metadata

    def build_ordinary() -> Path:
        ordinary = cache / "ordinary"
        ordinary.mkdir(parents=True, exist_ok=True)
        run("cargo", "build", "--release", "--locked", "-p", "tympan", cwd=source,
            env=os.environ | {"CARGO_TARGET_DIR": str(ordinary), "TYMPAN_COMMIT": commit})
        return ordinary / "release/tympan"

    with ThreadPoolExecutor(max_workers=2) as pool:
        f_static = pool.submit(build_static)
        f_ordinary = pool.submit(build_ordinary)
        static, metadata = f_static.result()
        ordinary = f_ordinary.result()
    return static, ordinary, metadata


# --- licences and the archive --------------------------------------------------------

def linked_packages(metadata: dict) -> list[dict]:
    """The third-party crates linked into `tympan`: normal dependencies, proc macros left out."""
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    todo = [p["id"] for p in metadata["packages"] if p["name"] == "tympan"]
    seen = set()
    while todo:
        package = todo.pop()
        if package in seen:
            continue
        seen.add(package)
        for dependency in nodes[package]["deps"]:
            macro = any("proc-macro" in t["kind"] for t in packages[dependency["pkg"]]["targets"])
            if not macro and any(k["kind"] is None for k in dependency["dep_kinds"]):
                todo.append(dependency["pkg"])
    return sorted((packages[i] for i in seen if packages[i]["source"]), key=lambda p: (p["name"], p["version"]))


def third_party(metadata: dict, cargo_home: Path) -> str:
    """The licence files of every linked crate, from the sources it was built from."""
    out = ["Third-party Rust crates linked into tympan, with the licence files they ship.\n"]
    for package in linked_packages(metadata):
        directory = cargo_home / Path(package["manifest_path"]).parent.relative_to("/cargo")
        files = []
        probe = directory
        while probe != cargo_home and probe.is_dir():
            files = sorted(f for f in probe.iterdir()
                           if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|copyright|notice|unlicense)", f.name))
            if files:
                break
            probe = probe.parent
        require(files, f"{package['name']} {package['version']} ships no licence file: add its text by hand")
        out.append(f"\n{'=' * 78}\n{package['name']} {package['version']}  ({package['license']})\n{'=' * 78}\n")
        for file in files:
            out.append(f"\n--- {file.name}\n\n{file.read_text(errors='replace')}")
    return "".join(out)


def package(source: Path, binary: Path, notices: dict[str, bytes], dist: Path, version: str, mtime: int) -> Path:
    """The archive and its .sha256. The same inputs give the same bytes."""
    name = archive_name(version)
    members = {"tympan": binary.read_bytes(), "LICENSE": (source / "LICENSE").read_bytes(),
               "NOTICE.md": (source / "NOTICE.md").read_bytes(),
               "licenses/musl-COPYRIGHT": (source / "licenses/musl-COPYRIGHT").read_bytes()}
    for font in sorted((source / "kits/tympan/fonts").glob("*-OFL.txt")):
        members[f"licenses/{font.name}"] = font.read_bytes()
    members |= {f"licenses/{n}": data for n, data in notices.items()}
    out = dist / f"{name}.tar.gz"
    with out.open("wb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0) as zipped, \
            tarfile.open(fileobj=zipped, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        for member, data in sorted(members.items()):
            info = tarfile.TarInfo(f"{name}/{member}")
            info.size, info.mtime, info.mode = len(data), mtime, 0o755 if member == "tympan" else 0o644
            tar.addfile(info, io.BytesIO(data))
    (dist / f"{name}.tar.gz.sha256").write_text(f"{sha256(out)}  {name}.tar.gz\n")
    return out


# --- the tests of the archive ----------------------------------------------------------

@contextlib.contextmanager
def serving(directory: Path):
    """An HTTP server of `directory` on a local port; yields its address."""
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(directory)))
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_address[1]}"
    finally:
        server.shutdown()
        server.server_close()


# What runs in each distribution: unpack as an ordinary user, run, draw.
IN_CONTAINER = """
cd /tmp
tar -xzf /dist/$NAME.tar.gz
./$NAME/tympan --version
for theme in light dark; do
  for ext in svg png gif; do
    ./$NAME/tympan render /dist/figure.toml --theme $theme -o $theme.$ext >/dev/null
  done
done
sha256sum light.svg light.png light.gif dark.svg dark.png dark.gif
if command -v curl >/dev/null; then
  echo INSTALLER
  TYMPAN_BASE_URL=$SERVER TYMPAN_BIN=/tmp/bin sh /dist/install.sh --version $VERSION
  /tmp/bin/tympan --version
fi
"""


def in_distributions(dist: Path, work: Path, binary: Path, source: Path, version: str, expected: str):
    stage = work / "stage"
    stage.mkdir()
    name = archive_name(version)
    release = work / "served/releases/download" / f"v{version}"
    release.mkdir(parents=True)
    for file in (f"{name}.tar.gz", f"{name}.tar.gz.sha256"):
        shutil.copy(dist / file, stage)
        shutil.copy(dist / file, release)
    shutil.copy(dist / "install.sh", stage)
    shutil.copy(source / "examples/chart.toml", stage / "figure.toml")
    host = []
    for theme in ("light", "dark"):
        for ext in ("svg", "png", "gif"):
            run(binary, "render", stage / "figure.toml", "--theme", theme, "-o", work / f"{theme}.{ext}")
            host.append(f"{sha256(work / f'{theme}.{ext}')}  {theme}.{ext}")
    installed = 0
    with serving(work / "served") as server:
        def check_distro(image: str) -> tuple[str, bool]:
            present = subprocess.run(["docker", "image", "inspect", image], capture_output=True).returncode == 0
            try:
                if not present:
                    run("docker", "pull", "-q", image)
                # The host's network, for the installer's local server only.
                said = output("docker", "run", "--rm", "--network", "host", "--user", "65534:65534",
                              "-v", f"{stage}:/dist:ro", "-e", f"NAME={name}", "-e", f"VERSION={version}",
                              "-e", f"SERVER={server}", image, "sh", "-ec", IN_CONTAINER)
            finally:
                if not present:
                    subprocess.run(["docker", "image", "rm", image], capture_output=True, check=False)
            lines = said.splitlines()
            require(lines[0] == expected, f"{image}: --version says {lines[0]!r}")
            require(lines[1:7] == host, f"{image}: draws other bytes than this machine")
            installer = "INSTALLER" in lines
            if installer:
                require(lines[-1] == expected, f"{image}: the installed tympan says {lines[-1]!r}")
            return image, installer

        with ThreadPoolExecutor(max_workers=4) as pool:
            for image, installer in pool.map(check_distro, DISTRIBUTIONS):
                installed += int(installer)
                say(f"  {image}: runs, same bytes{', installer too' if installer else ''}")
    require(installed, "no distribution had curl: the installer ran in none")


# --- publishing ----------------------------------------------------------------------

def publishable(version: str, commit: str):
    """Refusals that cost nothing, before the long build."""
    changes = (ROOT / "CHANGELOG.md").read_text()
    unreleased = re.search(r"^## \[Unreleased\]$(.*?)^## \[", changes, re.M | re.S)
    require(unreleased and not unreleased[1].strip(),
            f"CHANGELOG.md has entries under [Unreleased]: move them into [{version}]")
    remote = output("git", "ls-remote", "origin", "refs/heads/main").split()[0]
    require(commit == remote, f"HEAD {commit[:12]} is not origin/main {remote[:12]}")
    require(not output("git", "ls-remote", "--tags", "origin", f"refs/tags/v{version}"),
            f"v{version} already exists: a published tag is never moved")


def publish(dist: Path, work: Path, version: str, commit: str, notes: Path):
    name = archive_name(version)
    assets = [dist / f"{name}.tar.gz", dist / f"{name}.tar.gz.sha256", dist / "install.sh"]
    run("gh", "release", "create", f"v{version}", "--repo", REPOSITORY, "--target", commit,
        "--title", f"Tympan {version}", "--notes-file", notes, "--latest", *assets)
    back = work / "readback"
    run("gh", "release", "download", f"v{version}", "--repo", REPOSITORY, "--dir", back)
    require(sorted(p.name for p in back.iterdir()) == sorted(a.name for a in assets), "published assets differ")
    for asset in assets:
        require(sha256(back / asset.name) == sha256(asset), f"{asset.name}: published bytes differ")
    say(f"published v{version} and read its {len(assets)} assets back, byte for byte")


def release(args):
    version = version_of(ROOT)
    require(re.fullmatch(r"\d+\.\d+\.\d+", version) and version != "0.0.0", f"{version!r} is not a release version")
    notes = ROOT / f"docs/releases/{version}.md"
    require(notes.is_file(), f"no release notes at {notes.relative_to(ROOT)}")
    require(re.search(rf"^## \[{re.escape(version)}\]", (ROOT / "CHANGELOG.md").read_text(), re.M),
            f"CHANGELOG.md has no '## [{version}]' section")
    work = ROOT / "target/release-dist"
    cache = ROOT / "target/release-cache"
    shutil.rmtree(work, ignore_errors=True)
    source, commit = export(work)
    if args.publish:
        publishable(version, commit)
        say("scripts/gate")
        subprocess.run([ROOT / "scripts/gate"], cwd=ROOT, check=True)
    say(f"tympan {version} at {commit[:12]}")

    say("installer tests")
    run(sys.executable, "-I", source / "scripts/test_release.py", cwd=source)
    static, ordinary, metadata = build(source, cache, commit)
    data = static.read_bytes()
    require(is_static(data), "the binary is not statically linked")
    require(b"/home/" not in data, "the binary holds a path under /home")
    expected = f"tympan {version} ({commit[:12]})"
    for binary in (static, ordinary):
        said = output(binary, "--version")
        require(said == expected, f"--version says {said!r}, want {expected!r}")
    say(f"static, and both builds say {expected!r}")
    compare(static, ordinary, source)

    dist = work / "dist"
    dist.mkdir()
    shutil.copy(source / "install.sh", dist)
    notices = {"THIRD-PARTY.txt": third_party(metadata, cache / "cargo-home").encode(),
               "rust-std-COPYRIGHT.html": (cache / "static/COPYRIGHT-library.html").read_bytes()}
    mtime = int(output("git", "log", "-1", "--format=%ct", commit))
    archive = package(source, static, notices, dist, version, mtime)
    say(f"{archive.name}: {archive.stat().st_size} bytes (binary {len(data)}), sha256 {sha256(archive)}")

    say("the archive in other distributions")
    in_distributions(dist, work, static, source, version, expected)

    if args.publish:
        publish(dist, work, version, commit, notes)
        say("next: install.sh on the website and one install from the public address (docs/releasing.md)")
        return
    say("DRY RUN PASSED. Nothing was tagged or uploaded. --publish would release, from "
        f"{dist.relative_to(ROOT)}:")
    say(f"  tag v{version} at {commit} of {REPOSITORY}, title 'Tympan {version}', notes {notes.relative_to(ROOT)}")
    for path in sorted(dist.iterdir()):
        say(f"  asset {path.name}  {path.stat().st_size} bytes  {sha256(path)}")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--publish", action="store_true", help="create the GitHub release (the owner's word)")
    commands = parser.add_subparsers(dest="command")
    both = commands.add_parser("compare", help="render every figure with two binaries and compare")
    both.add_argument("first", type=Path)
    both.add_argument("second", type=Path)
    args = parser.parse_args(argv)
    try:
        if args.command == "compare":
            compare(args.first, args.second)
        else:
            release(args)
    except (ReleaseError, subprocess.SubprocessError, OSError) as error:
        print(f"release: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
