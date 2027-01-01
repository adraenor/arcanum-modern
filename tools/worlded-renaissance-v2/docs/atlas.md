# Find a campaign landmark

Use the [WorldEd](../README.md) atlas to move the editor view to a location
on Arcanum’s outdoor map. Browsing the atlas leaves the campaign unchanged.

## In the editor

1. Open **Arcanum campaign** and choose **View → World map…** (**Ctrl + M**).
2. Search by place name, landmark ID or sector. For example, to find **Tarant**
   in the base campaign, enter `#21` or `972, 1026` (west then south).
3. Check the name in the results. The search also matches descriptions, so
   you may see **Vooriden** because its description mentions Tarant.
4. Click the destination or use **↑** and **↓** to select it and press **Enter**.
   Press **Esc** to close the atlas without moving the editor view.

Scroll to zoom and drag to pan. **Fit** shows the whole map. When the outdoor
map is open, **Current view** centers the atlas on the blue marker that shows
your position in the editor.

Click a landmark on the map to visit its arrival tile. If the landmark only
specifies a sector, WorldEd takes you to the center of that sector. To visit
a sector without a landmark, double-click an empty spot in the sector.

## For agents

From the repository root, start a JSONL session with the compiled executable.
Adjust the game path as needed. On Linux and macOS, omit `.exe`.

```powershell
./target/release/worlded-renaissance-v2.exe --game ./game --campaign --jsonl
```

Send one request per line. Wait for the search response before choosing a destination.

```json
{"op":"list_landmarks","query":"#21"}
```

Check that `ok` is true and find the entry with `id` equal to `21` in
`result.results`. You can also use a place name as the search query.
If `result.next` is a number, pass it as `offset` with the same query to fetch
the next page. If several names match, compare their `west` and `south` sector
coordinates before choosing an ID.

Tarant has ID `21` in the base campaign. Use the ID returned by your search
and send the navigation request in the same session.

```json
{"op":"go_landmark","id":21}
```

Check `ok`, `result.landmark.id` and `result.center`. For Tarant, expect
**tile coordinates** `[62243, 65664]` (`x`, `y`) in `result.center`. The
**sector coordinates** are `[972, 1026]` (`west`, `south`). The landmark’s
`source` is `area` for an arrival tile or `worlded` for a sector center.

A standalone session moves its own view. A session connected with `--attach`
cannot switch maps, so open the outdoor map in the editor before attaching.
If a JSONL response contains `"ok": false`, check `error` before continuing.

In `--mcp` mode, call the `list_landmarks` and `go_landmark` tools with the
same arguments, omitting `op`. Check for errors before reading
`result.structuredContent`.
