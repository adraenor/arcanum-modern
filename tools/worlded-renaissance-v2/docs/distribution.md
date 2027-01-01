# Share a WorldEd project

Choose the format according to what the player will open.

| Project | Deliverable | How it reaches the player |
| --- | --- | --- |
| Standalone adventure | A custom module DAT | Install under `modules/` and start the module |
| Campaign change | A Renaissance world update | Install a verified package or contribute its sources for review |
| Property sold by Edwin Harrow | Catalog entry and scene directory | Rebuild the shared housing pack with the new property |

Use a clean test installation and disposable saves. Keep a project copy and
the versions of all packages used during testing. The commands below run
from the repository root with Python 3. Replace example paths with your
own. WorldEd and the package tool leave publication to the author.

## Custom module

Save the module and register its start map. Choose an existing output
directory outside game data. For a module called `WillowTrail`, run

```sh
worlded-renaissance-v2 --game GAME --module WillowTrail --output-root OUT export module
```

Copy `OUT/WillowTrail.dat` to the test installation's `modules/` directory.
Check the starting position, scripts, transitions and inventory without a
loose module directory that could mask missing files. Keep source scripts,
build files and private notes outside the module. The packer includes
loose resources as well as entries from any previously installed DAT.

## Campaign change

In campaign mode, review **Changes**, select the intended edits and export
to a new folder. Use a unique lowercase ID such as `tarant.docks`. See the
[agent example](agents.md#campaign-housing-and-playtests) for the equivalent
commands. The export contains revision 1. Use a new destination for each
build. The source and runtime must describe the same operations.

```sh
python tools/world-updates/package.py check OUT/tarant.docks
python tools/world-updates/package.py prepare OUT/tarant.docks OUT/ready
```

The second command requires a new destination. It copies declared resources,
recompiles the manifest and compares the resulting runtime bytes with the
original. It creates two outputs.

### Standalone Renaissance mod

Share `OUT/ready/tarant.docks-r1.zip` with its dependencies and a description
of the affected areas. Extract it under `MODS/`. The directory containing
`manifest.json` and `runtime.rwp` is the package root.

```sh
python tools/world-updates/package.py check MODS/tarant.docks
python tools/world-updates/package.py install MODS/tarant.docks TEST_GAME
```

Install trusted packages only. The installer checks the registry, revisions,
dependencies and overlapping changes. It adds a package under
`ArcanumModern/world-updates/` and publishes `index.mes`. Restart Renaissance.
A manual installation takes precedence over a bundled revision with the same ID.

Try both a new character and an existing test save. Visit the sector, interact
with the change, save, reload and return. A conditional operation preserves
conflicting player state. Check `Save/WorldUpdates/updates.log` for conflicts.
Unvisited sectors can remain pending.

**A save may require an installed package.** Keep published operations and
resources immutable. Add new operations at a higher revision and retain
earlier history. Removing files alone cannot undo a saved change. See
[world update recovery](../../../docs/world-updates.md#what-happens-to-a-saved-game)
before changing installed versions.

### Pull request

Copy the directory `OUT/ready/contribution/resources/world-updates/tarant.docks/`
to `resources/world-updates/tarant.docks/` in a working branch. Review the
manifest, operation IDs, preconditions and each resource. Keep the ZIP,
generated runtime, registries, saves and game archives out of the commit.
Include only assets you can distribute. Keep editable script sources in
a separate project directory and document their build commands.

```sh
python tools/world-updates/package.py compile resources/world-updates/tarant.docks/manifest.json OUT/rebuilt
python tools/world-updates/package.py check OUT/rebuilt
python tests/test_world_updates.py
```

Describe the location, expected player experience, dependencies and the
results with a new character and an existing save. The WorldED workflow
checks the source tree against its declared resources and compiles it for
the native reader. Merging a contribution stores the reviewed source.
Including it by default in a release also requires packaging the compiled
update and registering its revision in `bundled.mes`.

## Edwin Harrow property

Follow the [house scenario](scenarios.md#build-a-house-for-sale). Start
from the current shared catalog. Export the property and review the new
scene directory and the change to `resources/house/catalog.json`. Merge
the new entry into the latest catalog, keeping every existing slot, key
and package identity. Check the combined tree in a working branch.

```sh
python tools/house/build-content.py --output OUT/housing
python tests/test_house_catalog.py
```

Test the offer, price, key, doors, storage and guards, then reload after
purchase. Include the catalog and scene in the pull request. The shared
builder generates seller dialogue, descriptions and property updates as a
set. A `housing.*` world update by itself cannot add an offer to the seller.
Independent house packs would need catalog merging and validation of slot,
sector and resource conflicts before the game loads the seller.

See the [housing guide](../../../docs/housing.md) and
[package ABI](../../world-updates/FORMAT.md) for runtime details.
