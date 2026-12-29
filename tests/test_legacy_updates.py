"""Install the candidate in disposable fixtures using the released Rust launchers."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

# 2.5.2 introduced support for new modern-ui paths, including subtitles.
LAUNCHERS = {
    "2.5.2": "422f7aa7739fc74f0d3c13a80cdbe278211782b3",
    "2.6.0": "9f1b64f5e0dee24227ef8acd2f78c274124bc355",
    "2.7.3": "cddce54b5e3ae2d632e9ce1a4a4a78131270d3a2",
}


def check(dist, tag, work, version, revision):
    print(f"Testing launcher {version}", flush=True)
    subprocess.run(["git", "archive", "--format=tar", "-o", str(work / "launcher.tar"),
                    revision, "Cargo.toml", "Cargo.lock", "source/Cargo.toml",
                    "source/src/ui",
                    "shared", "tools/launcher", "tools/uap"], check=True)
    subprocess.run(["tar", "xf", "launcher.tar"], cwd=work, check=True)
    # Append only a test. Keep the published unpacking and installation code intact.
    with (work / "tools/launcher/src/install_tests.rs").open("ab") as tests:
        tests.write(b"\n" + Path("tests/legacy_update_test.rs").read_bytes())
    # Historical launchers share a Cargo package version. Isolate their build outputs.
    env = dict(os.environ, CARGO_TARGET_DIR=str(work / "target"), RELEASE_TAG=tag,
               OLD_VERSION=version, RENAISSANCE_LAUNCHER_PACKAGE=str(dist / "ArcanumModern-linux-x64.zip"))
    subprocess.run(["cargo", "test", "--locked", "--release", "-p", "renaissance-launcher",
                    "distributed_package"], cwd=work, env=env, check=True)


if __name__ == "__main__":
    if sys.argv[1] == "--revisions":
        print(*LAUNCHERS.values())
    else:
        for version, revision in LAUNCHERS.items():
            with tempfile.TemporaryDirectory() as tmp:
                check(Path(sys.argv[1]).resolve(), sys.argv[2], Path(tmp), version, revision)
