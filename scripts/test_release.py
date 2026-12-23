#!/usr/bin/env python3
"""install.sh against a release host on a local port. Needs no network; scripts/gate runs it."""
from __future__ import annotations

import hashlib
import http.server
import io
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import threading
import unittest

INSTALLER = Path(__file__).resolve().parent.parent / "install.sh"


def program(version: str) -> bytes:
    """A stand-in for the binary: what the installer asks of it is `--version`."""
    return f"#!/bin/sh\necho 'tympan {version} (0123456789ab)'\n".encode()


def name_of(version: str) -> str:
    return f"tympan-{version}-x86_64-unknown-linux-musl"


def archive(version: str, content: bytes) -> bytes:
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w:gz") as tar:
        info = tarfile.TarInfo(f"{name_of(version)}/tympan")
        info.size, info.mode = len(content), 0o755
        tar.addfile(info, io.BytesIO(content))
    return out.getvalue()


class Host:
    """The paths of github.com that the installer asks for, served from memory."""

    def __init__(self):
        self.files: dict[str, bytes] = {}
        self.latest = ""
        self.requests: list[str] = []
        host = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                host.requests.append(self.path)
                if self.path == "/releases/latest":
                    self.send_response(302)
                    self.send_header("Location", f"/releases/tag/v{host.latest}" if host.latest else "/releases")
                    self.end_headers()
                    return
                body = host.files.get(self.path)
                if body is None and (self.path == "/releases" or self.path.startswith("/releases/tag/")):
                    body = b"a page"
                self.send_response(404 if body is None else 200)
                self.end_headers()
                self.wfile.write(body or b"")

            def log_message(self, *args):
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}"

    def publish(self, version: str, data: bytes | None = None, digest: str | None = None):
        data = archive(version, program(version)) if data is None else data
        path = f"/releases/download/v{version}/{name_of(version)}.tar.gz"
        self.files[path] = data
        digest = digest or hashlib.sha256(data).hexdigest()
        self.files[f"{path}.sha256"] = f"{digest}  {name_of(version)}.tar.gz\n".encode()
        self.latest = version

    def close(self):
        self.server.shutdown()
        self.server.server_close()


class Installer(unittest.TestCase):
    def setUp(self):
        self.host = Host()
        self.addCleanup(self.host.close)
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.scratch = Path(scratch.name)
        self.bin = self.scratch / "bin"

    def install(self, *arguments, **environment):
        base = {k: v for k, v in os.environ.items() if not k.startswith("TYMPAN_") and "proxy" not in k.lower()}
        env = base | {"TYMPAN_BASE_URL": self.host.url, "TYMPAN_BIN": str(self.bin)} | environment
        return subprocess.run(["sh", str(INSTALLER), *arguments], env=env, capture_output=True, text=True,
                              timeout=60, check=False)

    def assert_installed(self, done, version):
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual((self.bin / "tympan").read_bytes(), program(version))
        self.assertTrue(os.access(self.bin / "tympan", os.X_OK))
        self.assertEqual([p.name for p in self.bin.iterdir()], ["tympan"])

    def assert_refused(self, done, words):
        """It fails, says why, and leaves what was installed before as it was."""
        self.assertNotEqual(done.returncode, 0)
        self.assertIn(words, done.stderr)
        self.assertEqual([p.name for p in self.bin.iterdir()], ["tympan"])
        self.assertEqual((self.bin / "tympan").read_bytes(), b"old")

    def old(self):
        self.bin.mkdir()
        (self.bin / "tympan").write_bytes(b"old")

    def test_installs_the_latest_release_and_says_how_to_remove_it(self):
        self.host.publish("9.8.7")
        done = self.install()
        self.assert_installed(done, "9.8.7")
        self.assertIn(f"rm {self.bin}/tympan", done.stdout)
        self.assertIn("is not on PATH", done.stdout)

    def test_installs_a_stated_version(self):
        self.host.publish("9.8.7")
        self.host.publish("9.9.0")
        for arguments, environment in ((("--version", "9.8.7"), {}), ((), {"TYMPAN_VERSION": "v9.8.7"})):
            self.assert_installed(self.install(*arguments, **environment), "9.8.7")
        self.assertNotIn("/releases/latest", self.host.requests)

    def test_a_wrong_checksum_installs_nothing(self):
        self.old()
        self.host.publish("9.8.7", digest="0" * 64)
        self.assert_refused(self.install(), "checksum mismatch")

    def test_a_corrupted_archive_installs_nothing(self):
        self.old()
        good = archive("9.8.7", program("9.8.7"))
        self.host.publish("9.8.7", data=good[: len(good) // 2], digest=hashlib.sha256(good).hexdigest())
        self.assert_refused(self.install(), "checksum mismatch")
        # A broken file that its checksum describes truthfully.
        self.host.publish("9.8.7", data=good[: len(good) // 2])
        self.assert_refused(self.install(), "cannot be unpacked")

    def test_an_archive_of_another_version_installs_nothing(self):
        self.old()
        self.host.publish("9.8.7", data=archive("9.8.7", program("1.0.0")))
        self.assert_refused(self.install(), "holds 'tympan 1.0.0")

    def test_no_release_and_no_network_are_said(self):
        self.old()
        self.assert_refused(self.install(), "found no release")
        self.assert_refused(self.install("--version", "1.2.3"), "no release 1.2.3")
        unreachable = {"TYMPAN_BASE_URL": "http://127.0.0.1:1"}
        self.assert_refused(self.install(**unreachable), "no network")
        self.assert_refused(self.install("--version", "1.2.3", **unreachable), "no network")

    def test_another_system_is_named(self):
        self.old()
        tools = self.scratch / "tools"
        tools.mkdir()
        (tools / "uname").write_text('#!/bin/sh\ncase $1 in -s) echo Darwin ;; *) echo arm64 ;; esac\n')
        (tools / "uname").chmod(0o755)
        done = self.install(PATH=f"{tools}:{os.environ['PATH']}")
        self.assert_refused(done, "this is Darwin arm64")
        self.assertEqual(self.host.requests, [])

    def test_a_version_that_is_none_is_refused(self):
        self.old()
        for version in ("../../x", "latest", "1..2"):
            self.assert_refused(self.install("--version", version), "not a version")
        self.assert_refused(self.install("--frobnicate"), "unknown argument")


if __name__ == "__main__":
    unittest.main()
