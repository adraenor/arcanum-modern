"""Launch the native Rust windows with a synthetic empty DAT on each host."""
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile


def main(binaries):
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        game = root / "Arcanum test"
        (game / "modules" / "Fixture").mkdir(parents=True)
        (game / "arcanum1.dat").write_bytes(struct.pack("<II4sII", 4, 0, b" TAD", 0, 16))
        for program, key, scenario, options in [
            ("worlded-renaissance-v2", "WORLDED", "start", ["--portable"]),
            ("worlded-renaissance-v2", "WORLDED", "module", ["--portable", "--module", "Fixture"]),
            ("screditor-renaissance", "SCREDITOR", "scripts", []),
        ]:
            exe = binaries / (program + (".exe" if os.name == "nt" else ""))
            capture = root / (scenario + ".bmp")
            env = dict(os.environ, **{key + "_SCREENSHOT": str(capture)})
            env.pop("WORLDED_SCREEN", None)
            subprocess.run([exe, "--game", game, *options], env=env, cwd=root,
                           timeout=55, check=True)
            data = capture.read_bytes()
            assert data[:2] == b"BM" and len(data) >= 54
            width, height = struct.unpack_from("<ii", data, 18)
            assert width >= 480 and abs(height) >= 320
            assert len(set(data[4096::17])) > 8, "Unexpected blank window"
            print(program, scenario, width, abs(height))
        assert (root / "start.bmp").read_bytes() != (root / "module.bmp").read_bytes()


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
