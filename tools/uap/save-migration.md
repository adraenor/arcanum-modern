# Offline save migration

`uap-migrate` converts copies of Arcanum 1.0.7.4 campaign saves for the
Renaissance UAP 2.0.2 Base + Race Mod overlay with hotfixes 1.2.0. It is an
experimental, local command line tool. It does not install the overlay,
change the launcher or put files in the game's save directory.

**Keep the original campaign.** A converted game can load successfully and
still encounter a blocked quest or a different ending later. Starting a new
campaign remains the safest option. Use only a separate copy for playtesting.

## Run

The packaged command is `ArcanumModern/uap/uap-migrate` on Linux and
macOS or `ArcanumModern\uap\uap-migrate.exe` on Windows. **Install and
convert** in the launcher runs it against a staged patch before activation.
The installer publishes successful copies in free slots marked **UAP**.
For manual exports, omit `--validator` unless you also have
a separate development build of `check-campaign`.

To build from source, run from the repository root with Rust 1.85 or later.

```sh
cargo build --locked --release -p uap-helper --bin uap-migrate
target/release/uap-migrate --game game-en \
  --overlay game-en/modern-ui/uap-en/active \
  --saves build/uap-migration/en --slot SlotMIG1 \
  --output build/migrated-en --validator build/check-campaign
```

On Windows use the corresponding `.exe` files. The optional validator is the
engine's `check-campaign` CMake target. Use a trusted build from this checkout,
with its runtime libraries. Allow about 3 GB of temporary space for isolated
validation in the output folder, plus the saves. Close the game first.

- `--game` supplies original archives. The supported sets are the French
  edition and the English Steam edition. A managed overlay can already be
  present. The tool reads the original module DAT and PATCH0 directly.
- `--overlay` points to a complete, prepared overlay of the same language,
  including its ready markers. Use `modern-ui/uap-fr/active` for French.
- `--saves` points to the directory containing the slot files. It defaults to
  `modules/Arcanum/Save`. With an external save location, specify the
  corresponding `Arcanum` directory explicitly.
- `--slot` selects one eight-character slot ID. Use `--all-vanilla` only for
  a directory known to contain exclusively original-game saves. The archive
  format does not reliably identify the patches active when a game was saved.
  The converter refuses the launcher's reserved `SlotUxxx` IDs (three hex
  digits). Keep other patched saves out of the input directory.
- `--output` must be a new directory with an existing parent. Keep it outside
  game resources and save directories.

## Results

Each `original/<slot>/` contains the input files copied with SHA-256
verification. A successful export publishes all four files together under
`converted/<slot>/`. Their names and slot ID stay unchanged. For playtesting,
copy the four files into an empty save directory in a separate patched test
installation. Use a fresh mobile cache for that installation.

The tool emits one JSON object per slot and writes `report.json`. Exit code
0 means the batch finished without refusals, 1 indicates a setup or I/O
failure, and 2 means at least one slot was refused. Inspect each status.

| Status | Meaning |
| --- | --- |
| `structural_only` | Archive and supported differences parsed. No engine validation was requested. |
| `roundtrip_passed` | The original loaded without UAP. The converted copy loaded, saved and reloaded with UAP. Checked campaign values matched. |
| `review` | An override overlaps a patch change or a story branch lacks clear evidence. Check the report before continuing. |
| `refused` | No converted slot was published. See the reason in the report. |

The `roundtrip` boolean records engine validation independently of review
warnings. Validation compares location, gold, XP, inventory and follower
prototypes, skills, known rumors, reputations, story progress, quest states
and script globals. The only allowed differences in these values are the
reported changes with matching starting values. The patched resave must
match the first patched load. The temporary resave is discarded. The export
retains the original thumbnail, description and unknown archive members.
The snapshot cannot verify every NPC on unloaded maps.

## Coverage

The converter maps static object differences onto patched sector order,
adopts new GUIDs for matching objects, merges independent flag bits and checks
mobile differences against the patched object class. It refuses ambiguous or
removed objects, moved positional references, unsupported combined lighting
changes and incompatible item fields. Unvisited areas use the installed data.

## Story repairs

`narrative` lists the rule, field type, numeric ID and old and new values.
For `dialog_flags` the ID is the dialogue script and the values are bitmasks.
`narrative_review` lists unresolved branches. A review can coexist with
successful repairs elsewhere in the same game.

| Branch | Evidence and scope |
| --- | --- |
| Theodore, Schuyler and Raven | Restore missing journal acceptance from the corresponding conversation, quest and story markers. Thorvald's departure alone never activates Raven's quest. |
| Edwin Wallows | Record quest 1151 as completed by someone else when the alternate resolution of 1055 is present. Update the global outcome and flag together. |
| Magnus, Molochean agent, Fenwick, Randver, Alexander, Kerghan, Nasrudin and Master of Water | Restore dialogue and ending flags from saved local flags, quest states, rumors or branch markers. Flag a shared Fenwick and Randver marker for review when its origin is uncertain. |
| Owens, Ristezze, Cedric, Swyft and Madam | Update only an existing, unique saved dialogue script. Preserve unrelated flags and negotiated payment tiers. |
| Victor Wright and nine skill masters | Restore missing reputations. Mastery requires both the training level and a completed associated quest. |

Existing journal dates are retained. New entries use a related quest date
when available, otherwise the date of the save. Added reputations use the
save date. The tool never replays dialogue, distributes XP, money or items,
resets a completed or failed quest, or advances the main story counter.
Some branches, including Arronax and Richard Leeks, can only be flagged for
review. Dialogue history is incomplete and some decisions leave no trace.
Additional mods, manual UAP installs and other campaigns are outside the
tested scope.

## Reproduce the engine test

Use the isolated game directories described in
[campaign compatibility](../../docs/campaign-compatibility.md). Each needs
its own test marker and save folder. Never mark a player's installation.

1. Run `check-campaign BASE --create` and
   `check-campaign BASE SlotBASE --migration-create` without UAP.
2. Run `check-campaign BASE SlotMIG1 --arachnid` to create a second
   checkpoint in the Tarant sewers (`SlotSPDR`).
3. Run `check-campaign BASE SlotMIG1 --migration-story` to create
   `SlotNARR`. This synthetic fixture combines evidence from multiple
   branches and uses the installed NPC records.
4. Convert the slots with `--validator`. Use a fresh output directory.
5. Put the converted `SlotMIG1` files in the patched test installation and run
   `check-campaign PATCHED SlotMIG1 --migration-check` to verify the door,
   scenery, patched NPC and player progress.
6. Put the converted `SlotNARR` files there and run
   `check-campaign PATCHED SlotNARR --migration-story-check`. This checks
   the journal, reputations, seven saved NPC scripts and selected reply
   destinations for Theodore, Ristezze and Arronax. The test simulates a
   low-intelligence speaker for Ristezze and uses a stand-in for Arronax.

Run `cargo test --locked -p uap-helper` for the portable tests.
