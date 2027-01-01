# WorldEd projects from start to finish

Choose the result you want before opening a project. The same building can
belong to a new adventure, a campaign update or a property sold by Edwin Harrow.
Each has a different delivery format.

| Goal | Start in | Deliver |
| --- | --- | --- |
| [Create a standalone adventure](#create-a-standalone-adventure) | **+ New module** | A module with a registered start map |
| [Create a campaign mod](#create-a-campaign-mod) | **Arcanum campaign** | A checked world update package |
| [Build a house for sale](#build-a-house-for-sale) | **Edwin Harrow** | A house scene and a catalog change |
| [Give a reward once](#give-a-reward-once) | An editable module and ScrEditor | A compiled script and an attachment |
| [Connect two maps](#connect-two-maps) | An editable module | Two saved maps with reciprocal travel |
| [Submit a change for review](#submit-a-change-for-review) | An open shared map | A private proposal the author can inspect |

For editor controls, see the [workspace guide](workspace.md). The agent
examples use [JSONL sessions](agents.md) and the [command reference](reference.md).
Run shell examples from the repository root with the release binaries on your
path. Replace `GAME` with your game directory and `OUT` with an existing
output directory outside the game. Use a disposable installation for lessons
that write a module or install content. Each example starts in a fresh session.

Send one JSON object per line. Wait for `ok: true` at each step. If a command
fails, read `error` and call `status`. Use `rollback` if a transaction is
open. A transaction covers edits in memory. It cannot remove a module you
created or undo a file you already exported.

## Create a standalone adventure

Start a new character on a small map with a trail leading to a chest.

1. Choose **+ New module** in **Open project**. Enter an unused name such as
   `WillowTrail`, leave multiplayer off and choose **Create module**. The game
   installation must include its module template.
2. Choose **File → New map…**. Make a 128 × 128 tile map with grass as its
   base terrain. This gives you four 64 × 64 sectors.
3. Go to tile `24, 24` with **Ctrl+G**. Set it as the start location. In
   **Terrain**, select dirt and draw a line from there to `38, 24`. In the
   library search for `3044`, check the chest preview and place it at `39, 24`.
4. Save the map as `Landing`. Reopen it from **File → Open map…**. Check
   that the start is walkable and the chest is beside the end of the trail.
5. Press **F7** and review **Activity → Problems**. Start a test with **F5**
   near the trail. Walk to the chest, open it and stop the test with **Shift+F5**.
   Also start a new character in the module to check the actual spawn point.
6. After saving in WorldEd, close or switch modules to package eligible
   modules. Check the resulting `modules/WillowTrail.dat` in a clean test
   installation. Loose files take precedence and can hide missing content.
   Keep the source project separately. Exclude saves, players and caches.

### Create the module from an agent

Check `list_modules` before choosing a name. Start a writable session without a map.

```sh
worlded-renaissance-v2 --game GAME --module WillowTrail --write --jsonl
```

```jsonl
{"op":"create_module","multiplayer":false}
{"op":"list_materials"}
{"op":"new_map","width":128,"height":128,"terrain":0}
{"op":"begin_transaction","label":"Trail and treasure"}
{"op":"set_start","x":24,"y":24}
{"op":"paint_ground","type":"dirt","shape":"line","x":24,"y":24,"to":[38,24],"diameter":3}
{"op":"place_object","proto":3044,"x":39,"y":24}
{"op":"check_accessibility","from":[24,24],"to":[38,24]}
{"op":"validate_map","edited":true}
```

Confirm the material and prototype are available in the module. Inspect
`result.reachable` and the validation report. If the result is satisfactory,
finish the transaction, register the map and verify its entry.

```jsonl
{"op":"commit_transaction"}
{"op":"save_map_as","name":"Landing"}
{"op":"list_maps"}
{"op":"status"}
```

Use `save_map` for subsequent saves. The session writes the working files.
To create a DAT, open the module in WorldEd, save the map there and close
the module. Check the archive separately from the loose project.

## Create a campaign mod

Add a cache to the existing campaign and distribute it as a Renaissance
world update. This example and the house lesson use the same site. Try them
separately. For publication, choose a site, name and ID unique to your project.

1. Open **Arcanum campaign**. Use the [atlas](atlas.md) to find a landmark,
   or press **Ctrl+G** and enter `62808, 64024` for this example.
2. Inspect the tile and its surroundings. Choose a free tile away from doors,
   jump points, paths and scripted ground. Place a single chest (`3044`).
3. Press **Ctrl+S** to review **Activity → Changes**. Compare the saved and
   edited views. Expect one added object at the chosen tile. If you see a
   terrain change or the removal of an existing object, investigate before export.
4. Select only the intended change. Choose **Export selected…** and name a
   new directory `willow.cache`. Keep `manifest.json`, `runtime.rwp` and
   `objects/` together. Export leaves the editing session open.
5. Run the package checker below. Read the operation list and resolve errors
   before sharing the folder. To test it, close the game and use the installer
   with a separate Renaissance installation.

```sh
python tools/world-updates/package.py check OUT/willow.cache
python tools/world-updates/package.py install OUT/willow.cache TEST_GAME
```

Verify the site with a new character and an existing test save. Visit the
sector, take an item from the chest if you stocked it, save, reload and return.
Look for duplicates and check that the chest retains its inventory. Review
`Save/WorldUpdates/updates.log` for conflicts. An unvisited sector can stay
pending until the player reaches it.

A save can depend on an installed package. Removing its files will not undo
changes already recorded in the save. Keep the original test save and package
versions available. See the [runtime and recovery guide](../../../docs/world-updates.md)
before publishing a revision. The editor exports a first revision. Keep a
published package immutable.

### Prepare a world update from an agent

```sh
worlded-renaissance-v2 --game GAME --campaign --output-root OUT --jsonl
```

```jsonl
{"op":"inspect_region","x":62808,"y":64024}
{"op":"begin_transaction","label":"Willow cache"}
{"op":"place_object","x":62808,"y":64024,"proto":3044}
{"op":"render_difference","center":[62808,64024],"width":640,"height":480}
{"op":"validate_patch","id":"willow.cache"}
```

Pause after inspection if the tile is occupied or blocked. Decode the PNG
in `result.data` and compare it with `result.rows` from validation. For this
example, expect one row with prototype `3044`. Commit and validate again
before exporting from the same session.

```jsonl
{"op":"commit_transaction"}
{"op":"validate_patch","id":"willow.cache"}
{"op":"export_patch","id":"willow.cache"}
```

For a partial export, build `selection` with the latest `result.revision`
and a `keys` array of the chosen row keys. Pass it to both `validate_patch`
and `export_patch`. Recalculate the selection after any edit. Object IDs
can change when replaying commands in a new process. `revert_patch` removes
selected changes from the working map and can be undone.

## Build a house for sale

Build Willow Lodge, a one-room property with a front door and
a storage chest. Test the purchase and prepare the files for a contributor review.

1. Open **Edwin Harrow**. Go to tile `62810, 64024` with **Ctrl+G**.
   Under **Choose a plot**, select **Use 981, 1000** and click **Fit plot**. Its tile
   bounds are `62784–62847` and `64000–64063`. Inspect the ground first.
2. In **Build**, select a village style. Drag from `62804, 64020` to
   `62816, 64032`. Corners snap outward. Check all four walls, the roof and
   the terrain around the foundation against the gold plot boundary. Press
   **Enter** to build. **Release** lifts the plot restriction and keeps the edits.
3. Put a door in the straight wall at `62810, 64018` and a chest at
   `62808, 64024`. Leave a path to the tile beside the chest. Add furniture
   and, optionally, a new NPC to serve as a guard.
4. In **Activity → Access**, test from `62810, 64016` to `62808, 64023`.
   Check the floor plan with the roof hidden. A path through an open door
   does not verify that the buyer receives the correct key.
5. Open **Price, keys and guards…** and select
   [the housing catalog](../../../resources/house/catalog.json) if prompted.
   Use `willow_lodge` for the scene ID and set a positive price. Check the
   suggested slot, key and both global variables against other projects.
   Complete every text field in each catalog column. Select only NPCs
   you added as guards. Doors and chests use the property key.
6. Choose **Test purchase**. This requires Python 3 and a playable Renaissance
   installation. Check the price, buy the property, inspect the key and try
   both the door and chest. Confirm the guard behavior and test a return visit.
7. Choose **Export for review…** and select a fresh folder. Inspect the new
   `resources/house/willow_lodge/` scene and the added entry in
   `resources/house/catalog.json`. Merge the entry into the current catalog
   in a development checkout. Preserve other contributors’ entries.

For a proposed pull request, include the scene, catalog change, location,
price, access checks and purchase results. Run the following in the checkout
containing the proposed files. See [housing validation](../../../docs/housing.md#test-before-distribution)
for the remaining in-game checks. Export does not submit a pull request.

```sh
python tools/house/build-content.py --output build/house-content
python tests/test_house_catalog.py
```

### Prepare a property from an agent

Start a fresh session. The housing catalog path is relative to the repository root.

```sh
worlded-renaissance-v2 --game GAME --house --catalog resources/house/catalog.json --output-root OUT --allow-playtest --jsonl
```

```jsonl
{"op":"list_materials"}
{"op":"inspect_region","x":62800,"y":64016,"width":20,"height":21}
{"op":"set_house_plot","sector":[981,1000]}
{"op":"begin_transaction","label":"Willow Lodge"}
{"op":"build_room","from":[62804,64020],"to":[62816,64032],"style":268435456}
{"op":"place_opening","kind":"door","x":62810,"y":64018}
{"op":"place_object","x":62808,"y":64024,"proto":3044}
{"op":"check_accessibility","from":[62810,64016],"to":[62808,64023]}
{"op":"suggest_house"}
```

Verify the style in `result.structures` and inspect the site before building.
Expect `reachable: true` and a suggested listing for sector `[981,1000]`.
Use `rollback` to end a practice run. To finish a real listing, keep the same
session and complete the following steps.

1. Copy `result.listing` from `suggest_house`. Keep the proposed identity
   fields after checking for collisions. Set `id` and `price`. Each row of
   `text` has five strings in order — name, standing, description, disclosure
   and key name. Follow the catalog’s column order. Supply all ten strings.
   Use single-line text encodable in Windows-1252 without braces.
2. Each candidate in `result.guards` is an array of GUID, prototype, X and Y.
   Put only the selected GUID strings in `listing.guards`. Leave it empty
   for an unguarded home.
3. Send `validate_house` with that complete `listing`. Resolve any errors,
   then send `commit_transaction`. Use `test_purchase` with the same listing
   and `automatic: true` for a receipt check. Poll `playtest_status` and
   call `stop_playtest` when finished.
4. Send `export_house` with the validated listing. Inspect the returned
   `path` under `OUT`. If the catalog changes before submission, check the
   identities again and regenerate the export.

**Common failures.** A property needs at least one new object. Changes may
include new objects, ground, roofs and blocking. Keep original objects intact.
If a stroke crosses a sector edge, undo it and move the footprint inward.
If a guard disappears from the candidate list, refresh the suggestions and
check the NPC’s current GUID.

## Give a reward once

Use the [ScrEditor walkthrough](../../screditor-renaissance/docs/language.md)
to compile the example chest. Copy the compiled SCR into the test module’s
`scr/` folder after checking that ID `49000` is free. Reopen the module.
Attach it to **Use** on a new unlocked chest and initialize counter 0 to zero.

For an agent editing the standalone adventure above, inspect the chest first.
If the tile contains several objects, include the current `index` as well.

```jsonl
{"op":"inspect_object","x":39,"y":24,"proto":3044}
{"op":"set_script","x":39,"y":24,"proto":3044,"event":1,"id":49000,"reset":true}
{"op":"script_references","id":49000,"all":false}
```

Playtest the chest twice. The first use should grant 50 coins and open the
chest. The second should only open it. Check the script trace and the counter
before saving the map. Resetting locals during a test can grant the reward again.

## Connect two maps

Create and save a second module map named `Cellar`. Record both map IDs
from `list_maps`. Choose walkable arrival tiles away from the return jumps
to avoid sending the player straight back.

1. In `Landing`, place a jump near the end of the trail. Choose `Cellar` as
   the destination and an empty tile beside its stairs. Save the map.
2. In `Cellar`, add a separate jump back to a walkable tile in `Landing`.
   Save and check both maps with **F7**.
3. Walk both ways in a test. Confirm the player can step off each arrival
   tile and reach the return jump.

Agents can use `open_map`, `inspect_region` and `set_jump`. Supply the source
tile as `x` and `y` and the destination as an object with `map` (numeric ID),
`x`, `y` and `flags`. Inspect existing jump flags before replacing them.
Omitting `destination` clears the jump. Save each map before switching.

## Submit a change for review

1. The author opens **Project → Agent proposals… → Share this map** and
   gives the session ID to a local agent. Keep that map open.
2. The agent starts WorldEd with the same installation, module and
   `--attach SESSION --jsonl`. Inspect `status`, the target tile and layer
   locks. Work on the private copy and inspect `render_difference`.
3. Finish the transaction, then send
   `{"op":"propose_changes","title":"Add a chest beside the trail"}`.
4. The author compares the changes under **Activity → Agents** and selects
   **Apply** or **Decline**. An accepted proposal becomes one undo step.
   The author controls saving or export.

If the shared map changes, review the private work before using
`refresh_attachment` with `discard: true`. That replaces the private copy.
Recheck the target and submit a fresh proposal.

### Connect an MCP client

Configure the client to launch the WorldEd binary as a local stdio server.
For the standalone lesson use the arguments `--game GAME --module WillowTrail
--attach SESSION --mcp`, replacing both placeholders. Omit `--map` when
attaching. A standalone client can use `--map Landing` in place of
`--attach SESSION` to try the read-only example below.

Most clients handle initialization and discovery automatically. For a raw
stdio client, send each JSON object on one line. Wait for the initialization
reply before sending the notification. Notifications have no reply.

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"map-review","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"status","arguments":{}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"inspect_region","arguments":{"x":39,"y":24}}}
```

Confirm the module and map in the status reply. Read the inspected tile
from `result.structuredContent.tiles[0]`. For the trail example, the object
list should contain prototype `3044`. Image tools return a PNG in
`result.content` and metadata in `result.structuredContent`. Check for a
top-level `error` and for `result.isError` on each tool call. Use the same
connection for subsequent edits and proposals.
