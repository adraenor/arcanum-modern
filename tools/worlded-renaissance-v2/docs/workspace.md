# WorldEd workspace guide

Open a map and keep the **Library** on one side and the **Inspector** on
the other. The library chooses what you place. The inspector shows the
active tool, tile and selection. **Activity** below the map shows what
changed and what needs attention.

- [Navigate and search](#navigate-and-search)
- [Choose a tool](#choose-a-tool)
- [Edit groups and inventories](#edit-groups-and-inventories)
- [Paint a shoreline](#paint-a-shoreline)
- [Build and reuse a room](#build-and-reuse-a-room)
- [Set up a guard](#set-up-a-guard)
- [Edit scripts and sector settings](#edit-scripts-and-sector-settings)
- [Check and recover work](#check-and-recover-work)

See [project setup](../README.md), [complete scenarios](scenarios.md),
[command signatures](reference.md) and [the classic interface](../README.md#classic-interface).

## Navigate and search

**Ctrl+N** starts a map. **Ctrl+O** opens the map picker. Use **+ Open map**
to bring another map into the workspace. Each tab has its own camera,
history and pending changes. Check the tab before using **Ctrl+S**.
In a module it saves a map. In the campaign it opens the change review.

**View → Workspace** controls the library, inspector, activity panel,
side-panel positions, UI scale, keyboard layout, pan speed and edge speed.
Set edge speed to zero to disable edge scrolling. On a small display,
switch between **Library** and **Inspector** in the footer. Press **Tab**
to hide or restore the panels. The **Overview** can expand into a larger
map. Use **View** to select a theme.

| Goal | Control |
| --- | --- |
| Pan without changing tools | Middle drag or **Space** and left drag |
| Pan with keys | Numeric keypad, **WASD** or **ZQSD**. Hold **Shift** to speed up or **Alt** to slow down. |
| Inspect detail | Scroll over the target to zoom. **Ctrl+0** resets zoom. |
| Locate a tile | **Ctrl+G**, enter X and Y, then **Enter**. **F** centers on the selection or current location. |
| Visit a settlement | In the campaign use **Ctrl+M** and the [atlas](atlas.md). |
| Keep a viewpoint | **Ctrl+1** through **Ctrl+9** stores a bookmark. Tap the digit to return. Manage slots under **View → Bookmarks**. |
| Revisit views | **Alt+Left** or **Alt+Right** with no object selected. With a selection the same keys nudge the objects. |
| Find content | **Ctrl+P** searches the project. Try a map name, prototype, script number, coordinates or `global(41)`. |
| Find an action | **Ctrl+Shift+P** opens commands. Try **Switch projection**, **Toggle grid**, **Toggle roofs** or a tool name. |

Finish typing in a field before using map shortcuts. Holding a number can
pan the view even when tapping the same key recalls a bookmark. Map tiles
use absolute X and Y. Sector coordinates are the integer parts of X/64 and
Y/64. A pixel offset affects drawing within a tile. It does not identify a
different tile.

For agents, use `list_maps` and `open_map`, then `status` to verify the map
and size. `search_project` includes maps, loaded objects, resources and script
operands. To search populated sectors use `search_objects`. For paged results,
send `next` back as `offset` until it is null. A standard page holds 100
entries, with a configurable limit of 1–1000.

## Choose a tool

The **Tools** menu groups tools by task. **Select** and **Erase** are
available in every group. To inspect overlapping sprites, use **Alt+click**.
Hover over a row to highlight its object. Depending on the tile, you can
also reach its script, light, jump point or ground from the list.

| Group | Tool | What to do |
| --- | --- | --- |
| Edit | Script | Click a tile to edit the ground script. Use an object’s event list for object scripts. |
| Edit | Jump | Choose a destination map and arrival tile. Verify the return trip. |
| Edit | Block | Mark tiles that movement must avoid. Confirm the result with collision display and an access check. |
| Build | Structure | Choose a style and drag a room or draw one wall. |
| Build | Door, Window, Arch | Aim at a straight wall. Inspect the opening preview before placing it. |
| Build | Damage | Target a wall, opening or object. Check the resulting breach and any dropped contents. |
| Environment | Ground | Choose a material and brush shape. The preview includes neighboring transitions. |
| Environment | Scenery | Place individual props or use **Scatter** to distribute scenery along a path. |
| Environment | Container | Place a chest or other storage object, then inspect its inventory and lock. |
| Environment | Trap | Place the trap on its tile and test the trigger in game. |
| Environment | Facade | Choose a facade by its available art and check how it covers the underlying scene. |
| Environment | Light | Choose a light shape and color. Review it at night and check its position. |
| Items | Generic, Weapon, Armor, Food, Written, Scroll, Ammo, Gold, Key | Choose a prototype and variant. For gold set the amount before placing. Check equipment, text or key properties as appropriate. |
| Critters | NPC | Place a character and edit its instance, equipment, events and route. |

**Find a prototype.** Filter by category, name or ID. Enable **All types**
if a category hides a match. Try unassigned groups when browsing. The **…**
menu can load additional names from another game folder. **Use this edition
only** clears the extra names. The current module supplies the art. Use
**Variants** to review available appearances.

**Keep a palette.** Right-click a thumbnail to toggle a favorite. Under
**Collections**, create or choose a group. **Shift+click** thumbnails to
change membership. Leave the collection with **×**. Remove an empty
collection from its menu.

**Place and sample.** Select a thumbnail, point at the map, then click once
per copy. **R** rotates the preview, **Shift+R** reverses the direction.
Hold **I** and click to sample an object with its instance settings or a
ground material. Check the sample before placing copies. **Esc** returns to
selection and cancels an active stroke. If placement warns that the tile is
blocked, inspect the cause. **Alt** overrides that warning for intentional
placement. Check access afterward.

For agents, `list_materials` returns terrain templates, ground brushes,
structures, lights and facades. `search_prototypes` finds object definitions.
Use `get_sprite` with the object's graphics identifier. If
`display_art` is present, the editor substituted a preview image. Keep the
original art ID when preserving the resource.

If a thumbnail shows **?**, hover over it to read the resource error.
Check the selected module, its archives and the requested art ID. A missing
graphic does not mean the underlying object is absent. Inspect the tile
before placing another copy.

## Edit groups and inventories

1. **Select** an object, **Shift+click** to extend the selection or drag a
   rectangle. Double-click an object for its full sheet. Right-click for
   contextual actions. Inspect the object ID when two copies look alike.
2. Drag to move or hold **Ctrl** while dragging to copy. Disable **Snap to
   tile centre** for free positioning in isometric view. Use arrow keys for
   single-tile movement and **Alt+Arrow** for one-pixel offsets.
3. Use **R** or **Shift+R** to rotate, **Ctrl+D** to duplicate and **Delete**
   to remove. **Ctrl+C**, **Ctrl+X** and **Ctrl+V** copy, cut and paste.
   Point at the destination before pasting.
4. In **Properties**, filter for a common field. **≠** means the selection
   contains different values. The last selected value is shown. Editing a
   common field affects the whole group. **Reset** restores each object’s
   inherited value. **Last object's properties…** opens just that instance.

**Prototype changes have wider effects.** Choose **Edit prototype** only
when changing defaults across the module. Review inherited fields and the
affected maps and inventories. Explicit instance overrides survive. Writing
a prototype takes effect immediately and sits outside map undo. In the
campaign, use **View prototype** to inspect defaults.

To stock a chest, drag one item onto the container. To equip an NPC, hold
**Shift** when dropping a compatible item on the character. Check the
inventory and any displaced equipment. Confirm both the inventory window
and its parent sheet. A destroyed container may leave items or a pile on
the ground. Inspect the tile before clearing it.

### Target an instance from an agent

Use `inspect_region` to read up to 4096 tiles at a time. Each tile has an
ordered `objects` array. Use the zero-based position within that tile, or
the `index` returned by `search_objects`, along with `x`, `y` and `proto`.
Reinspect after a move, deletion or inventory transfer.

- `inspect_object` reveals instance fields, attachments and identity.
  `set_properties` takes field IDs with integer values. Use an explicit
  `null` value to restore inheritance.
- `set_inventory` replaces the full list. Include every item you want to
  keep. Use `{"existing":0}` to keep the first item, or supply `proto` to
  create a new item. Each row accepts one of those sources and an optional
  `slot`. An empty array empties the inventory.
- `place_object` accepts appearance, quantity and pixel offsets.
  `move_object` takes a destination tile and can copy with `copy: true`.
  `rotate_object` accepts signed steps. Inspect the area after
  `damage_object` or `delete_object`.
- For `edit_prototype`, first inspect the prototype, then supply fields
  and review `impact`. Only a standalone writable session can apply the
  same fields with the matching confirmation. See [agent permissions](agents.md).

## Paint a shoreline

Start on an editable test map with a grassy sector. Choose **Ground** and
select deep water. Drag a small brush through the grass. Check the preview
on both banks and leave room for automatic transitions. Use **Ctrl+wheel**
to change the width from 1 to 64 tiles.

| Shape or setting | Use |
| --- | --- |
| Brush | Paint a continuous stroke. |
| Line, Rectangle, Circle | Drag between the defining points and review the outline. |
| Polygon | Click successive corners, double-click to finish or press **Esc** to cancel. |
| Flood fill | Fill connected tiles of the starting material. Check the boundary first. |
| Replace in rectangle | Change matching material from the first tile within the dragged rectangle. |
| Capture stamp, Place stamp | Drag over a pattern to copy its ground, then switch to placement. |
| Manual edges | Limit the stroke to the target cells. Hold **Ctrl** to skip neighboring transitions for a stroke. |
| Repair edges | Drag over an area to rebuild transitions. Compare the result before saving. |

Press **F7** after crossing a sector boundary. For a flagged seam, choose
**Preview repair** in **Problems**. Each proposed corner must agree with the
three neighboring tiles. Choose **Apply repair** for the single tile or
**Cancel** to preserve an intentional edge. Review both sides of the border.

### Automate a practice pond

Open a saved test map at least 128 × 128 tiles across, such as the
[Landing map](scenarios.md#create-a-standalone-adventure). The difference
renderer needs a saved baseline. Start a session with
`worlded-renaissance-v2 --game GAME --module WillowTrail --map Landing --jsonl`.
This example crosses the sector boundary at X = 64. Look at the PNG before
sending the last line.

```jsonl
{"op":"begin_transaction","label":"Practice pond"}
{"op":"paint_ground","type":"deep_water","shape":"circle","x":64,"y":32,"radius":4}
{"op":"render_difference","center":[64,32],"width":800,"height":480,"grid":true}
{"op":"validate_map","edited":true}
{"op":"rollback"}
```

`paint_ground` takes a brush from `list_materials` or the aliases `grass`,
`dirt` and `deep_water`. Use either `radius` or `diameter`. Lines and rectangles
need `to`. A polygon starts at `x,y` with 2–255 additional vertices in
`points`. A fill starts at `x,y`. Split large operations into smaller strokes
if the footprint exceeds 65,536 cells. `set_tile` applies exact art without
updating neighbors. To fix a seam, call `repair_ground` for the tile, then
return the exact `apply` pair to confirm. If the tile changed, preview again.

Base terrain is a separate sector setting. `inspect_terrain` takes sector
indexes `sx,sy`. If `explicit` is true, the sector already contains authored
data. `paint_terrain` only changes unauthored module sectors. Pick a valid
template index below 32. For a campaign site, paint individual ground tiles.

### Scatter scenery

Choose a scenery collection, enable **Scatter**, then adjust radius,
density, spacing and rotation. **Shuffle** changes the seed. Compare the
result, especially near entrances. A stable path, seed, prototype list and
starting scene let an agent repeat the layout with `scatter_scenery`.

Supply 1–512 path points, a radius of 0–16 tiles, density of 1–100 percent
and spacing of 1–16 tiles. Occupied tiles, blockers, jumps and scripted
ground are skipped. A stroke can travel up to 2048 tiles and cover up to
16,384 tiles. Use shorter strokes near paths and check access afterward.

## Build and reuse a room

1. Select **Structure** and a building style. Drag diagonally across the
   intended room. Hold **Shift** or choose **Single wall** for a wall.
2. Inspect the snapped bounds. Adjust **Width** and **Depth** and use
   **Hide roofs temporarily** to see inside. Keep **Clear contents** off
   to preserve furnishings and characters. Press **Enter** to build or
   choose **Cancel**.
3. Select **Door**, **Window** or **Arch** and point at a straight wall.
   Click to insert the opening. Click again to cycle supported variants.
   Check the wall joints and walkable space on both sides.
4. Furnish the room. To reuse the objects, select them and press **Ctrl+C**.
   To include terrain, draw a rectangle and choose **Edit → Clipboard and
   prefabs → Copy area including terrain**.
5. Choose **Save prefab…** and pick a new `.weprefab` file. In another
   location choose **Load prefab…**, point at the destination and press
   **Ctrl+V**. Verify doors, lights, inventories, scripts and access on
   the pasted copy. Prefab files must be at most 32 MiB to load.

Agents can use `build_room` with a structure art ID. Inspect the snapped
walls before calling `place_opening`. `place_facade` takes a facade art ID.
For a reusable area, send opposite tile corners to `capture_prefab` and
keep the returned `prefab` string intact. Pass it to `paste_prefab` with the
new origin. Internal object IDs and links are remapped. Verify external
references and any resources that differ between modules.

## Set up a guard

Choose **NPC**, place the guard, then open the instance sheet.
Configure the level scheme before manual adjustments. Confirming **Level…**
can recalculate statistics, skills, spells and damage even at the same level.
Use **Cancel** when only inspecting it.

| Sheet | Check |
| --- | --- |
| Basic Stats, Derived Stats, Hit Points | Review base values, effective values and existing damage. |
| Skills, Spells | Check attributes and training requirements. Changing a spell may change earlier or later spells in its school. |
| Inventory | Check equipment slots, ammunition and carried weight. |
| Generator | Set activity period, frequency, simultaneous count and optional lifetime limit. |
| Scripts | Select an event for each behavior. A dialogue and a use interaction are distinct events. |

For a patrol, place waypoints on walkable tiles and check each segment.
Agents use `set_waypoints` with an ordered `points` list. Specify `night`
for the night route. Send an empty list to clear that route. Playtest both
schedules. To make this NPC a property guard, also select it in the
[Edwin Harrow listing](scenarios.md#build-a-house-for-sale).

## Edit scripts and sector settings

- **Tile.** Inspect the tile and choose **Attach script…** or its existing
  script number. Select by name or ID. Check the description and preview.
- **Object.** Open the object sheet, choose **Scripts** and an event.
  **Open in ScrEditor** opens that script. **Create in ScrEditor** starts
  a resource for an unused number. **Dialogue…** opens its matching dialogue.
- **Sector.** Right-click a free tile to inspect the sector script, ambience,
  music, lighting, aptitude, town map and world travel settings. Confirm the
  parent sheet after editing nested controls.

**Reset locals** copies initial flags and counters from the SCR header.
**Detach** removes the attachment. Check **Find uses** in ScrEditor before
replacing shared behavior. See [scripts and dialogues](../../screditor-renaissance/docs/language.md).

With `set_script`, omit `event` for a tile. For an object supply the
[event index](../../screditor-renaissance/docs/operations.md#events) and
target the instance. ID 0 detaches. Set `reset: true` to load header defaults
before explicit flags or counters. To edit a sector, copy its full entry
from `inspect_region` under `sectors["sx,sy"]`, change only intended values
and pass the complete `properties` to `set_sector` with a tile in that sector.

Use `set_light` with light art and an integer RGB color. For warm orange,
`16752640` corresponds to `0xFFA000`. Use `remove_light` to remove the source.
`set_blocked` changes tile collision. `set_jump` sets or clears travel.
Reinspect after each change and render the site at several hours.

## Check and recover work

**Inspector → Layers** separates visibility, focus and protection. **Show**
controls drawing. **Focus** isolates a layer and **Dim others** keeps visual
context. **Lock** protects a layer during editing. **Unlock all** removes
locks. Agents use `lock_layers` to replace the entire protected set.
If a composite edit touches a locked layer it fails as a unit.

| Activity tab | When to use it |
| --- | --- |
| History | Review the operations on this tab. **Ctrl+Z** undoes a gesture. **Ctrl+Y** or **Ctrl+Shift+Z** redoes it. |
| Changes | Click **Compare** and switch between **Original**, **Edited** and **Highlight differences**. Click coordinates to visit a change. **Esc** leaves the read-only preview. |
| Scripts | Open ScrEditor and inspect script connections. |
| Problems | Run **F7**, advance with **F8** and inspect the reported tile or script. |
| Access | Select a tile, choose **Set start**, select a destination and click **Find path to tile**. Repeat with **Closed doors**. **Clear** removes the overlay. |
| Script trace | Inspect conditions, counters and variables while testing. Resume the trace after pausing. |
| Agents | Review local proposals and accept or decline each one. |

For a campaign export, select entries under **Changes**. Use **All** or
**None** to start a selection, then **Preview selection** to see only the
checked changes over the original. **Export selected…** writes a new package.
**Revert selected** removes the checked edits from the working map and can
be undone. Follow the [campaign scenario](scenarios.md#create-a-campaign-mod)
before distribution.

### Test a change in game

Choose a character and hour under **Project → Test settings**. Save a newly
created map once so it has a registered ID. Press **F5** to start at the
view center or **Ctrl+F5** to start under the pointer. The test uses a
temporary installation and separate saves with the active map’s current
edits. Sector deletions represented by `.sec.del` cannot be tested this way.
Stop with **Shift+F5** and use the reported player position to revisit a site.

For agents, launch a standalone session with `--allow-playtest`. Call
`start_playtest` with an optional tile, character 1–8 and hour 0–23. Poll
`playtest_status` before interacting. Use `script_trace` for recent branches
and `reload_script` for a script change. Stop with `stop_playtest`.
`check_accessibility` is a static path test. A successful route still needs
a playtest for keys, scripts and other runtime conditions.

### Recover a draft

After an interruption, reopen the same module. **Restore** opens the draft
as unsaved work. Review it before saving. **Later** keeps the draft for a
future session, which is useful when another editor is running. **Discard
copy** deletes the recovery copy. If the original map changed, the editor
keeps the recovery copy and refuses to apply it over a different baseline.
