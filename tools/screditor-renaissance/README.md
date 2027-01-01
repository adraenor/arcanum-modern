# ScrEditor Renaissance

ScrEditor is a native Rust editor for Arcanum scripts and dialogues on
Windows, Linux and macOS. Open a native `.scr` or `.dlg` file, a `.wscript`
or `.wdlg` source file, or a project directory.

- [Language guide](docs/language.md) covers writing scripts and dialogues.
- [Operation reference](docs/operations.md) lists conditions and actions.
- [Example project](../../examples/scripts) pairs a script with a dialogue.
- [WorldEd](../worlded-renaissance-v2/README.md) connects scripts to a map.
- [Agent guide](../worlded-renaissance-v2/docs/agents.md) covers headless
  inspection, compilation, references and playtesting.

## Build and launch

From the repository root, build both editors and keep the executables in
the same directory. Replace `GAME_DIR` with your game directory. On Windows,
append `.exe` to executable names.

```sh
cargo build --locked --release -p screditor-renaissance -p worlded-renaissance-v2
./target/release/screditor-renaissance --game GAME_DIR --module Arcanum examples/scripts
```

With `--game`, the library includes the selected module's resources. Use
**Save As** to make an editable project copy of an archived resource.
Keep project sources and compiled output in separate directories.

## Edit and validate

Use **Ctrl+Space** to insert an operation. Open properties to edit script
settings. Use dialogue preview to follow a conversation. **F7** validates
the current document. Save source files before building the project with
**Ctrl+F7**. On macOS, use **Command** in place of **Ctrl**.

For a first project, open [examples/scripts](../../examples/scripts).
Find the `reward` label in the script and the `@reward` target in the
dialogue. Compile the project together so the compiler can resolve the
target to a native instruction number. Validate the output before using
it in a module.

## Work with WorldEd

Choose **Open in ScrEditor** beside a tile, sector or object script in
WorldEd. To open a numbered resource directly, use one of these commands.

```sh
./target/release/screditor-renaissance --game GAME_DIR --module Arcanum --script 1248
./target/release/screditor-renaissance --game GAME_DIR --module Arcanum --dialogue 1248
```

A request for the same project reuses the running editor. ScrEditor looks
for the matching project source first, then the game resource. If the ID
is unused, it opens a new document for you to save in the project.

**Find uses** searches maps open in WorldEd first, including unsaved edits,
then scans the remaining saved maps. Click a result to center WorldEd on
the tile or object. With WorldEd closed, the search uses saved maps.

During a WorldEd playtest, saving a compiled script can reload its code in
the temporary game. In WorldEd, check **Activity → Script trace** for the
loaded revision, conditions and variables.

## Command line

These commands build the example and validate a compiled resource.

```sh
./target/release/screditor-renaissance --compile-project examples/scripts --output build/scripts
./target/release/screditor-renaissance --validate build/scripts/scr/49000_reward_chest.scr
```

For one script, use `--compile source.wscript --output destination.scr`.
If the destination exists, the compiler reads its native header before
replacing the file. Use `--help` for the supported options and `--version`
to identify the executable. Run `cargo test --locked -p screditor-renaissance`
from the repository root to verify the editor.
