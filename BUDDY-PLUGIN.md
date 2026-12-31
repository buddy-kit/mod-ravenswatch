# Ravenswatch plugin for Buddy

Buddy runs the Ravenswatch recorder and egui viewer as a separate executable. The combined installers and game manager use the same plugin API and recording format.

## Discovery

`cargo run --locked --features desktop -- --buddy-plugin-info` prints one JSON line (`id`, `version`, `api`) and exits without opening the game, changing settings, starting a recorder or opening a window. `plugin.json` is the source metadata; version tracks the Cargo package version. `desktop,buddy-plugin-ui` are the package build features because Windows must retain stdout for the discovery probe and embedded UI transport. During development, `desktop` alone still enables the original standalone viewer. To compile any feature combination, check out the Buddy SDK as sibling `../Buddy` (the release workflow pins its revision). The distributed executable needs no source checkout.

Original report support is available as the `report-index` feature (headless archive parser) and through `plugin::ReportViewer` (`desktop`, same renderer on native and WASM). These modules retain the existing report archive integration. The general Buddy host must implement the report transport and WASM composition contract; the standalone executable itself does not send reports merely by being discovered or launched.

## Embedded UI process

`ravenswatch-buddy --buddy-plugin-ui` uses the original Ravenswatch desktop view, fonts and theme in its own egui Context and serves Buddy SDK frame protocol v1 over stdin/stdout. An explicit `--library PATH` may follow to open an imported recording library. This is a frame-only UI adapter. Native secondary viewports, clipboard/output commands and the host report service are not yet carried by this transport. Launch the standalone viewer for its full native capabilities; the default CLI behavior remains unchanged. No Rust dynamic-library ABI is used.

## Release contract

The build hook is `scripts/build-plugin.py --target <Rust target triple> --stage <absolute directory>`. It copies the executable, documentation and required license notices. Ravenswatch's own game-derived textures are not redistributed. Its embedded Chronicle font and reference catalog travel with the binary.

Supported targets:

- `x86_64-pc-windows-msvc` — `ravenswatch-buddy.exe`
- `x86_64-unknown-linux-gnu` — `ravenswatch-buddy`
- `aarch64-apple-darwin` — `ravenswatch-buddy`
- `x86_64-apple-darwin` — `ravenswatch-buddy`

The shared Buddy release wrapper generates root `manifest.json`, a uniform `buddy-plugin-ravenswatch-<version>-<target>.zip` for every platform, checksums, and `plugin-release.json`. The host can install from those archives without depending on Ravenswatch-specific package formats. Use the exact immutable Buddy commit or tag; no source checkout is needed at runtime.

CI and installers use [packaging/buddy-ref](packaging/buddy-ref). Development accepts a full Buddy commit. Publication requires a stable Buddy tag matching the bundled host. Embedded Ravenswatch uses Buddy’s common social menu for friendship and private device management. Personal devices sync recordings and allow remote settings edits. Friends only receive the co-op feeds you enable. The co-op picker uses only currently confirmed Buddy profiles; their game endpoints are internal routing values. Older standalone contacts remain stored. For a contact missing from Buddy, open **Social → Friends → +** and exchange a friend code once. A finished run may be exported explicitly through Buddy as a bounded selected-run review (timeline, build and measured stats; private bookmarks, paths, neighboring logical runs and raw map-route samples excluded). Buddy controls recipient selection, chat preview and lazy download; the read-only viewer accepts only a verified inbox-local file and an optional recorded time. The game manager and footer use `buddy-theme.css`. The footer uses the regular body font at 16 points and expands to 18 in controller Social. The theme sets the Steam avatar radius and drawer colors. `buddy-heading.ttf` is reserved for headings.

`scripts/build-installer.py` consumes that target’s exact ZIP. Windows Setup and the Mac app include the archive and compile its release descriptor into the host. First installation checks the pinned digest and handshake. A completed install respects later version choices. SteamOS extracts the same files with a catalog receipt and uses a stable launcher. Only the ZIPs enter `plugin-release.json`. Installers and ZIPs both appear in `SHA256SUMS`.

## SteamOS installer

Check out the pinned Buddy revision in the sibling directory `../Buddy`. Run `bash package.sh` with the Linux x86-64 Rust target and linker configured. Copy the generated `.desktop` file from the `target/dist/<version>/` directory to the SteamOS desktop. Make it executable, open it in Desktop Mode and follow the prompts. Leave Steam running. Setup uses the existing local Steam UI when available and offers a copyable launch command otherwise. Decky is optional.

The installer puts the host in `~/Applications/buddy`. The stable `ravenswatch-buddy` launcher reads Buddy’s active version at every Steam launch and runs the matching plugin under `$XDG_DATA_HOME/buddy/platform-v1/plugins/ravenswatch` (defaults to `~/.local/share` for the data root). If the plugin is missing, Steam still launches Ravenswatch without the overlay or recording. For an older version-specific symlink, rerun the matching combined installer with the updated launcher before switching plugin versions. It leaves other games and recording libraries alone. Use the installed `uninstall.sh` to remove this bundle. Remove the non-Steam shortcut in Steam afterwards.

## Native window and game manager

The native package includes `buddy-window.json` and `buddy-icon.png`. Buddy uses the macOS-specific raven for the running Dock tile and the standard raven for other native windows. With the pinned SDK the last installed game opens directly. A single installed game needs no chooser. Use the game menu in the footer to switch games or open Plugin Manager. Returning from game management keeps the current viewer alive. Native window requests add clipboard output, repaint scheduling and close negotiation. The older Render protocol remains available.

In the updated Buddy app, the Ravenswatch card shows the installed and available versions. Choose **Versions** to activate a cached version offline or download another compatible version. The footer shows download, verification and installation progress. After switching versions, choose **Open** to start the selected version. Choose **Resume Ravenswatch** to return to the version that was already running.

The game manager ships with the Buddy app. Updating only the Ravenswatch plugin leaves the existing manager in place.

## Settings

Use the bumpers (L1/R1) or Tab and Shift+Tab to switch main pages. Settings opens directly to the game controls. Use up/down to select a row and left/right to adjust it.

- **Plugin Manager** controls preview builds and game installation. The footer shows both versions and the plugin API.
- **Social** in the footer manages personal devices and friends. Options, Menu or + opens Social. Bumpers switch between Social and Plugins. Triggers switch Friends and Devices. The west button opens Social settings from either list. Click the right stick for help. Use the top-row device menu in **Run History** or **Saved Games** to choose a library.
- **Settings** controls the selected gaming device’s overlay, backups, retention and Linux screenshot copies. Bridge reads these groups at launch. A red restart warning appears beside pending edits while the game is running.

## Recording and artwork sync

Open **Social → Devices** on both computers. Choose **Add**.

1. Read the five-minute code on the first device.
2. Enter it on the other computer and submit. Confirm the request on the first computer only if you recognize it.
3. In Run History or Saved Games, open the device menu with either trigger, Page Up, Page Down or a click on the active tab. Use the D-pad or arrows to move, confirm to select, or Back to cancel.

With the current Buddy host, your existing personal pairings share friends, sync recordings and allow remote settings edits automatically. **Forget** removes access as devices reconnect. Downloaded runs stay on disk. Older hosts retain separate permissions.

After both devices confirm sync, a viewer can fill missing UI artwork from a paired Ravenswatch installation. Update the plugin on both devices. An older peer can still share recordings. Friends and one-way recording shares have no artwork access. The network worker serves allowlisted UI textures from the installed game. For the three chapter backgrounds it generates 352 × 352 RGBA previews locally to fit the 512 KiB asset limit. Downloaded files are never forwarded.

The shared cache uses the same logical names and directory as earlier versions. An open viewer picks up new files on the next library scan. Forgetting a device leaves the shared artwork available. Test with an empty viewer cache and two gaming devices with overlapping artwork. Verify that a second sync leaves existing file timestamps unchanged and that a damaged icon is repaired.

The viewer and Bridge use the same per-user Buddy device registry. The first launch imports the existing Ravenswatch identity and grants once. A conflicting identity stops migration so neither key is overwritten. Portable installations and custom `RW_BUDDY_HOME` folders keep their own registry. Buddy supervises the active game’s private sync adapter. One adapter can use the shared identity at a time.

Choose **All Devices** to join chapters played on different machines. Choose one device to see only its runs and saved chapters. Paired libraries appear after the first recording or saved chapter arrives and remain available offline. Buddy remembers your selection across launches and renames. The Mac acts as a viewer and has no local game entry. **Manage devices…** opens Connections.

Use **Social** to manage your profile and device list.

**Pending** means the first verified sync has yet to complete. Keep both viewers open. If you have an older one-sided pairing, forget it and request a fresh code with both viewers updated. **Paired** records a successful exchange and can appear while a device is offline.

On each device, choose **Always available** to sync after sign-in with the viewer closed, or keep the desktop open with **While Buddy is open**. Bridge records locally in all modes. Friend sharing requires the viewer. Each pair exchanges its own recordings and saved chapter summaries. Pair each trusted device directly. Cached data stays available offline and is never forwarded. Save profiles stay on the gaming device. To restore a save, select its local library there.

Select a gaming device from the top-row device menu, then open **Settings**. Review the target and use **Apply** to change its overlay, retention or **Back up on Save & Quit**. A Mac can manage gaming devices and view recordings. Restore saves on the original device.

Codes accept eight letters or digits, with or without the middle hyphen. Creating a code publishes a temporary signed lookup record on the public Mainline DHT. Lookup requires internet access. Neither step grants access on its own. If lookup is unavailable, use the command line below.

Pairings survive code expiry and upgrades. **Forget** stops incoming and outgoing sync here. Downloaded copies remain available offline.

Run stars sync by recording owner. Applying a changed run limit remotely uses the same recording-device settings handler as a local edit. Cleanup waits for all paired plugins to exchange favorites and removes only verified matching copies from paired caches. Old plugins can delay cleanup. Saves, imported libraries and manual file removals stay outside run retention.

### Command line

Use the SDK checkout pinned in `.github/workflows/ci.yml` at `../Buddy`.
Build with `cargo build --locked --features buddy-plugin-ui`.
Run `ravenswatch-buddy peers id` on both machines and exchange public IDs
through a trusted channel. Keep the private keys in `recording-peers` local.

1. On the gaming device run `ravenswatch-buddy peers pair VIEWER_ID`.
2. On the viewer run `ravenswatch-buddy peers pair GAMING_ID`.
3. Start the plugin on both devices. The gaming device can use the existing
   Steam play command. Select **All Devices** on the viewer.
4. For a terminal-only check use `peers serve` on the source and `peers sync`
   on the viewer with its app closed. Use `peers forget ID` to revoke access
   and stop following a device. Previously downloaded files stay local.

Buddy shares a device identity across participating games. Each game needs separate consent. Legacy share and follow permissions stay one-way until upgraded. The gaming device shares original run-*.jsonl and
run-*.jsonl.zst recordings, including co-op data. It never forwards peer caches,
or full save profiles. Paired devices can exchange saved chapter summaries. Only paired personal devices can edit remote settings. Older unprefixed files and recovered runs with pause
metadata remain readable in existing caches. Fresh sync skips those formats.


Original recorder/viewer upstream: [pegasd/mod-ravenswatch-buddy](https://github.com/pegasd/mod-ravenswatch-buddy). The new plugin homepage is [buddy-kit/mod-ravenswatch](https://github.com/buddy-kit/mod-ravenswatch).

## Field checks

On 28 December 2026 a Chapter 1 Melusine recording on SteamOS contained five tracked markers. A Cursed Room marker appeared after a Vision Tower activation and switched off about 250 ms after the note count rose from one to four following combat. A Grimoire and Cauldron first appeared later in the sample. This is one observation. Marker activity alone cannot establish discovery, a visit or completion. Local hero position correlation still needs live calibration. Keep these probes out of recommendations.

In the 28 December Avalon recording, the combat room marker appeared with a Vision Tower and disappeared when the reward was claimed. Its hero presence flag stayed off even inside. The Harp icon change was visible to the player but absent from the sample. The first teleporter sample arrived about 31 minutes after Long John Silver completed. Both towers were first sampled at 45:18, long after the first activation. The old recording contains no tile lists, so it cannot validate the new placement reader.

## Marker diagnostics

Bridge scans the verified build during ordinary play. Opening a menu suspends map scans. Each probe tick is at least 100 ms apart. Within a 1 ms soft budget, Bridge revisits up to four of 64 watches, then examines up to six 256 KiB slices and 48 candidate entities. It rotates across up to 16 parts of the search area and resumes partially inspected slices on the next tick. Individual reads may take longer than the budget.

Once per pass, Bridge moves unread slices containing confirmed live tile entities earlier in the search. Placement and live coordinates must agree. These slices alternate with ordinary slices and count against the same budget. Components may live elsewhere, so the full sweep continues. Bridge checks each copied slice for menu hints even if it runs out of time and must resume next tick. The first watch remains in rotation. One later slot favors pending confirmations, then nearby watches within 32 units of a recent hero sample.

A candidate needs a typed entity, finite coordinates and matching component ownership. Unfamiliar resource names with map-related tokens need a named big or small minimap component. A second matching observation on a later tick confirms the state. For recognized resources with coordinates alone, Bridge then frees the watch and remembers up to 128 distinct resource and position pairs. A marker with activity at the same position still qualifies for its own watch. Chapter loads reset both lists.

- `marker_scan` reports cumulative bytes read, passes started, failed slices, inspected entities, accepted candidates, rejection counts and lost watches. Compare `tracked` with `capacity`. `locations` counts cached positions. A full watch list increments `rejected.watch_limit` on overflow and the scan continues. `passes_finished` advances after the final buffered slice is processed. Compare `pass_attempted` with `pass_bytes` for the current pass. `tile_slices` counts priority slices attempted this pass. Attempted bytes include failed reads and buffered data awaiting inspection. Even a full pass cannot prove a room is absent.
- `marker_generation` and `marker_probe.id` identify a watch within one recording generation. IDs are local counters. No process addresses are serialized.
- `marker_probe.sample` records the resource leaf, optional family in `kind`, rounded world coordinates and nullable activity flags. Missing flags are unknown. `change` distinguishes initial observations, display transitions and other activity.
- `marker_hero_xyz` gives the local hero’s rounded world coordinates at marker events, scan reports and first menu confirmations, plus movement samples at most once per second between events. Bridge checks local ownership before and after the read. Missing samples should remain gaps. These coordinates need calibration against the game map.
- On a verified party frame, `party_rows[1..].marker_hero_xyz` can accompany the local sample. Group tracks by recording, chapter, marker generation, roster epoch and slot. The local sample continues once per second during ordinary co-op play even at rest. Identity loss, invalid coordinates and roster changes can leave gaps. Never extend the previous track across an epoch change. Check `native_ally_position` in regression output. This is experimental and needs a live paired test.
- For a confirmed unknown dialogue, `scenario_observed` marks the first frame and requests a hero position. The regression signal `unmapped_corpse` flags a corpse identifier for review. The per-recording `unmapped_corpses` section retains the first observation per identifier (up to 32), elapsed and chapter time, position and discovery duration when available. Compare these with the actual offer before mapping the outcome. Unknown dialogues do not publish recommendations.
- `regression --summary` separates component activity from historical reveal events. `native_poi_location` counts initial observations without big or small flags. `native_first_seen_displayed` counts markers first sampled with all three display flags on. `native_display_cycle` requires all three flags to agree through hidden → displayed → hidden on one watch with the same asset and position. A recording gap breaks the sequence.
- Optional `marker_probe.sample.state_words` records 0 or 1 separately for typed display, presence and activation states. The corresponding active flags retain their previous meaning. The [Ravenswatcher camp experiment](https://github.com/Skigim/Ravenswatcher/blob/afb4519cdcd462d2dc7488069e30f1dc17a61152/app/reader/bench/camp-clearance-watch.js#L150-L175) reads this second field for a different state. Its meaning here remains unverified.

Bridge checks already-read gameplay pages for up to two selection menu addresses per slice, subject to the existing 12-address limit. Menu reads still validate ownership and require matching choices. The first confirmation includes `menu_search_blocks` alongside `menu_discovery_ms`. Zero blocks means no additional search was needed. Neither measure includes rendering latency.

### Replay routes

Analysis projects world coordinates onto the minimap axes (X − Z, X + Z). Each chapter has an approximate fixed scale and origin. The viewport groups adjacent occupied 64-unit cells around the latest local position. When the group falls outside the chapter artwork or the texture is unavailable, the route fits the panel without a background.

Trails fade over 180 seconds of replay time. Lines break at a recording gap, a change in owner or scope, a down, more than 2.5 seconds between samples or movement over 40 units. The local trail stays connected across a longer pause if the hero remains alive at the same point, the down and death counters are unchanged and the chapter clock advances by at most 2.5 seconds. These breaks alone cannot identify a teleport or prove a room visit.

A down marker requires a transition from positive to zero HP for the same player and an increase in `deathdoor_hero_count` or `hero_deaths` in the same interval. Ally health must be observed. Feather use alone cannot identify the player or the location. Sparse recordings may miss downs.

Initial, display-on and activity samples with a valid marker ID, coordinates, a scoped hero position and all three display flags on qualify for the route. For a known teleporter without a display component, both map flags and explicit activation are required. The nearest undimmed pin is measured in a straight line from the last recorded position. This does not imply a walkable path or a usable destination. The regression summary counts these samples under `native_route_named_samples` and `native_route_unknown_samples`. A repeated marker can count several times. The desktop uses exact resource matches and omits conflicting or unknown labels. A marker can remain in the replay after it disappears in the game. Location-only probes never publish a landmark.

### Chronicle revivals

The Chronicle matches health transitions or explicit revival counters within each continuous recording part. The event stays on the original down sample. Duration uses the replay clock, rounded to seconds. A gap over 2.5 seconds between recording samples, a chapter change or a roster change breaks the match. An expired down timer alone does not confirm a revival.

A single feather debit can belong to a confirmed recovery when only one hero was down. Explicit revival counters take precedence. Shared debits with several possible recipients stay separate. A hero name identifies who stood back up. Current recordings do not identify the rescuer.

### Matching interactions in recordings

Run `ravenswatch-buddy regression <recording>` for individual `map_observations`. Use `--summary` for counts in `marker_events`. New recordings use native probes exclusively. The offline reader still recognizes archived `map_signals`.

- For each display-off transition, compare up to ten seconds of recent chapter play time with the marker position. Match a menu or stat change to a position within 1.5 seconds on either side. Gaps, rewinds and run, chapter or generation changes reset the context. Nearby positions alone cannot prove completion. Boss transitions are reported separately.
- A nearby key transition requires the same marker and position with the detected state changing from one to zero. Repeated proximity to a Key Keeper is separate evidence. Neither gives a key balance. A locked chest reports a doubled item only when one offered stack rises by two. This does not establish a reroll price.
- Track underground Thieves’ Rooms and the Round Table by interior coordinates. A jump over 160 units within three seconds can land in an approach up to 80 units from a unique tracked room. A later sample must reach the inner 40 units before the approach counts. A matching surface marker switching off within 20 seconds of exit and 12 units of the original entrance sample is reported separately as `native_recent_room_exit`. The shard delta uses the first and last samples inside, including pickups after the surface marker disappears. This is a net change over the observed visit.
- In the two-chapter SteamOS recording from 28 December, the Gold Room marker disappeared at 361 shards. The last sample inside showed 416, up from 61 on entry. The Jinn shrine marker switched off during the boss transition. No shrine reward was inferred.
- In the 29 December Avalon recording, the combat room corridor started 59 units from center. The balance rose from 1,038 at landing to 1,083 near the center and 1,123 before exit. The entrance marker switched off about half a second later. The Round Table marker switched off about 15.5 seconds after leaving. Neither transition proves a clear.

### Chapter layouts

Bridge follows the local hero’s validated session to the game scene, then walks the loaded levels to the tile spawner. This runs alongside marker sampling within the same soft budget. Each step checks one level (up to 64 objects), or processes up to 12 slots or group boundaries. A walk stops at 50 levels, 32 groups or 512 total slots. Two matching walks are required. Failures retry after five seconds. Confirmed layouts are checked again after 30 seconds.

- `tile_probe_status` records changes in read status. Check scene and level lookup first (`scene`, `head`, `levels`, `objects`), then spawner ownership (`no_spawner`, `no_component`), then lists and slot decoding. An absent report means unknown.
- `map_tiles.entries` reports surface and interior resource names with the raw weight, a typed entity presence flag (`live`), optional rounded placement coordinates (`xyz`) and optional live coordinates (`entity_xyz`). Compare the two before using them on a map. The weight is uncalibrated. A placed tile can contain multiple objects. A tile alone cannot establish the reward, reveal, visit or completion of any of them.
- `map_tiles.skipped` counts unreadable or rejected slots and `issue` gives the last reason. Empty and explicitly unplaced slots are excluded. Entries contain no pointers or full paths.
- In `regression --summary`, look for `native_tile_layout`, `native_tile_interior`, `native_tile_position` and `native_tile_entity_position`. A `native_tile_probe_gap` can precede a successful reading. `native_tile_partial` indicates skipped slots in a published layout.

The layout is based on [RSMM’s placed tile reader](https://github.com/Ravenswatch-Modding/RavenswatchModManager/blob/abdbbfdf132fdd2c136d5e99764fbb0a05658f0b/src/loader/lua/rsmm/poi.lua#L361-L415) and [Ravenswatcher’s scene traversal](https://github.com/Skigim/Ravenswatcher/blob/afb4519cdcd462d2dc7488069e30f1dc17a61152/app/reader/tiles.ts#L515-L664). Bridge reads the current scene without installing a loader or triggering a reveal.

**Next field check.** Compare `tile_slices`, `passes_finished`, `locations` and watch capacity across chapters. Time the first Grimoire marker against the menu and tower reveals against the XP award. Before prioritization the Avalon Grimoire was first observed 285 seconds after its menu and six tower reveals arrived 3.9–6.7 seconds after the award. Check that teleporters still report activation and that a Grimoire can be tracked late in Storm Island. Compare menu search counts with discovery time for the first chest and refugee. No new location is shown to the player.

For calibration, compare the local hero and marker coordinates before and after using a Vision Tower, entering a room, defeating its enemies and claiming the reward. A display change alone does not establish a visit or completion. These probes do not influence routes or recommendations.

The independent reader uses the component layout documented by [the SDK entity reader](https://github.com/Ravenswatch-Modding/RavenswatchModManager/blob/v6.2.2/src/loader/lua/rsmm/entity.lua), the [component flag convention](https://github.com/Ravenswatch-Modding/RavenswatchModManager/blob/v6.2.2/src/loader/src/hook_ui_state.cpp) and Buddy’s archived marker role definitions. No external loader is required.


### Comparing with a friend

Choose **Social → Friends** and exchange a friend code. Confirm the request. This never grants access to your devices.

Select your co-op recording in **Run History**. In the friend card, confirm live stats or a replay summary for that run. The recipient enables each feed separately. Keep both apps open. Live offers expire without updates. Replay offers last 30 minutes and the recipient can keep the latest summary. Turning off replay receipt clears that cached summary.

The graph compares damage at elapsed times in the two recordings. Choose the matching run yourself. Loading pauses and different start times can shift the curves. These feeds exclude raw recordings, Steam IDs, backups and settings. Sharing a recording in chat is a separate action.

### Verify input artwork

The default plugin tests check the keyboard, mouse, PS4, PS5, Xbox and Switch prompt mappings against the artwork catalog. Before a private deployment, run the following check on a machine with a synced cache or set `RW_BUDDY_GAME_DIR` to a local game installation.

```sh
cargo test --locked --features buddy-plugin-ui --lib desktop::view::commands::coverage -- --include-ignored --nocapture
```

This reads the real textures, checks each referenced cell for visible pixels and validates the Buddy prompt strips. Keyboard letters use the blank keycap with text drawn on top. No game files are bundled in the tests.
