"""Exercise WorldEd's public agent transports against a disposable module."""
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def main(binaries):
    suffix = ".exe" if os.name == "nt" else ""
    world = binaries / ("worlded-renaissance-v2" + suffix)
    scripts = binaries / ("screditor-renaissance" + suffix)
    examples = Path(__file__).resolve().parents[1] / "examples/scripts"
    with tempfile.TemporaryDirectory(prefix="worlded-agent-") as directory:
        root = Path(directory)
        game = root / "Test game"
        terrain = game / "data/module template/terrain"
        terrain.mkdir(parents=True)
        (terrain / "terrain.mes").write_text("{0}{grass}\n{1}{dirt}", encoding="utf-8")

        def run(*args, requests=()):
            data = "".join(json.dumps(item) + "\n" for item in requests)
            result = subprocess.run(
                [world, "--game", game, "--module", "Harbor", *args],
                input=data, capture_output=True, encoding="utf-8", cwd=root, timeout=30,
            )
            assert result.returncode == 0, result.stderr
            if requests:
                return [json.loads(line) for line in result.stdout.splitlines()]
            return json.loads(result.stdout)

        create = {"op": "create_module"}
        assert not run("--jsonl", requests=[create])[0]["ok"]
        assert not (game / "modules/Harbor").exists()
        replies = run("--write", "--jsonl", requests=[
            create,
            {"op": "new_map", "width": 256, "height": 256},
            {"op": "set_start", "x": 96, "y": 96},
            {"op": "save_map_as", "name": "Landing"},
        ])
        assert len(replies) == 4 and all(r["ok"] for r in replies), replies
        state = run("--map", "Landing", "status")
        assert state["size"] == [256, 256] and state["map"]["x"] == 96
        schema = run("--schema")
        replies = run("--map", "Landing", "--mcp", requests=[
            {"jsonrpc": "2.0", "id": 1, "method": "initialize",
             "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                        "clientInfo": {"name": "test", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
            {"jsonrpc": "2.0", "id": 3, "method": "tools/call",
             "params": {"name": "inspect_terrain", "arguments": {"sx": 1, "sy": 1}}},
        ])
        assert [r["id"] for r in replies] == [1, 2, 3]
        assert replies[1]["result"]["tools"] == schema["tools"]
        assert replies[2]["result"]["structuredContent"]["primary"] == 0

        # Both editors must resolve symbolic dialogue targets identically.
        compiled = root / "compiled"
        subprocess.run([scripts, "--compile-project", examples, "--output", compiled],
                       cwd=root, timeout=30, check=True)
        stem = "49001_reward_keeper"
        script = (examples / (stem + ".wscript")).read_text(encoding="utf-8")
        dialogue = (examples / (stem + ".wdlg")).read_text(encoding="utf-8")
        result = run("--jsonl", requests=[{"op": "compile_script", "source": script}])
        labels = result[0]["result"]["labels"]
        assert labels["reward"] > 0
        request = {"op": "compile_dialogue", "source": dialogue, "labels": labels,
                   "id": 49001, "export": True}
        assert not run("--jsonl", requests=[request])[0]["ok"]
        output = root / "review"
        output.mkdir()
        results = run("--output-root", output, "--jsonl", requests=[request, request])
        assert results[0]["ok"] and not results[1]["ok"], results
        expected = (compiled / "dlg" / (stem + ".dlg")).read_bytes()
        assert base64.b64decode(results[0]["result"]["dlg"]) == expected
        assert (output / "49001.dlg").read_bytes() == expected
        print("WorldEd module, JSONL, MCP and ScrEditor dialogue checks passed")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
