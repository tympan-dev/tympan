# Releasing Tympan

A release needs the owner's word. Nothing here runs on its own. `scripts/release.py` takes the
version from `Cargo.toml` and the commit from `HEAD`, so run it in the tree to be released.

## Before

1. On `main`: the version in `Cargo.toml` is the new one; `CHANGELOG.md` has its section and
   nothing left under `[Unreleased]`; `docs/releases/VERSION.md` says in plain words what this
   version does and does not do.
2. Take a clean clone of the commit to release and run the gate and the dry run there:

   ```sh
   git clone https://github.com/tympan-dev/tympan tympan-release-clone
   cd tympan-release-clone
   scripts/gate
   scripts/release.py
   ```

   Check: the gate ends `GATE OK`; the dry run ends `DRY RUN PASSED`, names the version and the
   commit you expect, says "identical" for the two builds, lists every distribution, and lists
   three assets. It needs Docker, curl and the pinned Rust toolchain. Images it pulled are
   removed again.

The dry run can be repeated at any commit: it starts from an empty `target/release-dist/` each
time. To check a later commit in the same clone, `git pull --ff-only` and run the two commands
again. Under other work on a shared machine, it takes a few minutes once the crates and images
are there.

## Release

3. In the same clone, with `HEAD` equal to `origin/main` and `gh` logged in:

   ```sh
   scripts/release.py --publish
   ```

   It refuses an existing tag, runs the gate and every check again, creates the tag `vVERSION`
   and the release with the archive, its `.sha256` and `install.sh`, then downloads the three
   and compares them.
   Check: `gh release view vVERSION -R tympan-dev/tympan` shows three assets and the notes, and
   the picture in the notes loads.

4. Put the installer on the website. In a checkout of `tympan-dev/tympan-dev.github.io`, commit
   `target/release-dist/dist/install.sh` of the release clone as `website/install.sh`. The first
   time, also make `website/build.py` copy it to the root of `public/` (beside `.nojekyll`:
   `shutil.copy(SRC / "install.sh", out / "install.sh")`). Then:

   ```sh
   python3 website/build.py
   python3 website/publish.py
   ```

   Check: `curl -fsSL https://tympan-dev.github.io/install.sh | cmp - website/install.sh` says
   nothing (Pages can take a few minutes).

5. One real install from the public address, somewhere with nothing installed:

   ```sh
   docker run --rm debian:trixie-slim sh -ec 'apt-get update -qq; apt-get install -qq -y curl ca-certificates >/dev/null
     curl -fsSL https://tympan-dev.github.io/install.sh | sh
     /root/.local/bin/tympan --version'
   ```

   Check: it says `tympan VERSION (COMMIT)` with the released commit.

## Withdrawing a bad release

A tag is never moved and a version number is never used twice. Do what the harm calls for:

1. Stop new installs, keeping the files for whoever pinned them:

   ```sh
   gh release edit vVERSION -R tympan-dev/tympan --prerelease --latest=false
   ```

   The installer then takes the newest earlier release. With no earlier one (0.1.0) it says it
   found none. Check: `curl -fsSL https://tympan-dev.github.io/install.sh | TYMPAN_BIN=/tmp/try sh`.
2. If the files themselves must not be fetched, delete the release and keep the tag:
   `gh release delete vVERSION -R tympan-dev/tympan --yes`.
3. If the installer is at fault, revert its commit on the website, then build and publish the
   site again. Check that the address answers as expected.
4. Say what was wrong at the top of the release notes (if the release still exists) and in the
   CHANGELOG, and release the fix as the next patch version.
