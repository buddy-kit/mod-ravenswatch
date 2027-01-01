# <img src="data/app-icon.png" width="40" height="40" alt="" align="absmiddle"> Ravenswatch Buddy

Review your Ravenswatch runs, get on-device build recommendations and back up solo saves. Recommendations work offline without an API key. This is an unofficial companion.

## Install

**Upgrading a Mac with Always available enabled?** Before closing Buddy or replacing the app, follow [Buddy’s Mac upgrade check](https://github.com/buddy-kit/buddy#replacing-a-mac-app-bundle). If the signing check fails, leave Buddy running and keep the installed app. You can still update the plugin separately.

Close the game and Buddy, then choose a download from [the latest release](https://github.com/buddy-kit/mod-ravenswatch/releases/latest). Each installer includes Buddy and Ravenswatch.

| System | Download | First step |
| --- | --- | --- |
| SteamOS / Linux x64 | `.desktop` | Open in Desktop Mode and [choose components](#install-on-steamos). |
| Windows x64 | `-setup.exe` | Run Setup and use **Ravenswatch with Buddy** from Start. |
| Mac viewer | `aarch64-apple-darwin.dmg` for Apple silicon or `x86_64-apple-darwin.dmg` for Intel | Drag **Buddy.app** to Applications, open it and pair a gaming device. |

Already using Buddy? Update the host first for Social and shared builds. Open **Your games**, refresh and install or update **Ravenswatch**. Buddy uses the same plugin ZIPs as the installers. Keep your existing game launcher. To set up Steam launch options or Windows shortcuts for the first time, use the matching installer. Use **Preview builds** in Plugin Manager to opt into prereleases. Stable updates work with this off.

## Networking

Choose how Buddy syncs during SteamOS setup or on first launch on Mac and Windows. Change it anytime in **Social → Settings (gear) → Networking**.

- **Always available** starts at sign-in. Choose this on Steam Deck to follow runs from another computer while the desktop app is closed.
- **While Buddy is open** runs sync with the desktop app. This is the recommended Windows setting.
- **Disabled** keeps local recording and existing pairings. Sync resumes when you enable networking again.

Background sync requires a supported login service. Approve it in System Settings if macOS asks. You can change modes independently on each device. Friend sharing requires the desktop app.

## Playing and watching

Launch Ravenswatch with the installed SteamOS launch option or the Windows **Ravenswatch with Buddy** shortcut. The Rust Buddy Bridge runs alongside the game, feeds the HUD and archives runs independently of the desktop window. The viewer can stay closed, including on Steam Deck.

Buddy uses [device pairing](BUDDY-PLUGIN.md#recording-and-artwork-sync) to follow live and completed recordings. Click the active **Run History** or **Saved Games** tab to follow one device or select **All Devices** to join chapters across devices. Open **Social** to pair with one eight-character code and approve the request on the other device.

## Game compatibility

**Upgrading from 0.3.0 or earlier?** Disable the old Buddy collector and restore a clean game installation first. On SteamOS, remove the old Buddy wrapper from Launch Options before setup. Keep unrelated custom options. Your recordings and backups can stay in place.

Bridge supports Ravenswatch **1.06.02.03.27532**. Bridge checks the executable hash and records only supported builds. It reads gameplay state from the selected game and watches its level log. It never writes to the game process. If access is denied, keep your normal system permissions and check the log.

### When Ravenswatch updates

Keep the Steam launch command unchanged. If only Windows resources, timestamp or checksum change and the rest of the executable still matches exactly, Buddy keeps recording and showing HUD stats. Advice and automatic backups pause. If Buddy cannot verify the native layout, Steam can still start Ravenswatch. The overlay, recording and automatic backups pause. Check **Settings** on the gaming device for game compatibility. Install a compatible Buddy update in the same location and launch the game normally. Buddy checks again each launch. Existing runs and backups stay available.

## Install on SteamOS

In Desktop Mode, download **`ravenswatch-buddy-<version>-x86_64-unknown-linux-gnu.desktop`** from Releases and open it. Allow execution when KDE prompts. Leave the default choices selected for the viewer and Bridge. **Add desktop application to Steam** includes library artwork and keeps your custom images.

Select **Continue** to choose how Buddy syncs. **Always available** starts a background service at sign-in. If your session cannot run a user service, setup offers **While Buddy is open** or **Disabled**. Select **Install** to apply your choice. Updates keep your existing networking preference and skip this step.

Leave Steam running. The installer can set empty launch options through Steam’s existing local UI interface and verify the change. It never enables debugging. If Steam is already closed, setup can configure the saved options directly.

If the interface is unavailable or you have custom launch options, Setup offers a command to copy into **Ravenswatch → Properties → Launch Options**. Keep any custom settings. For the standard SteamOS user, the command is

```sh
"/home/deck/Applications/buddy/ravenswatch-buddy" play -- %command%
```

## Overlay and recording

- **Settings** — Use up/down to select a row and left/right to change it. The preview updates as you browse. The Apply shortcut is Square on PlayStation, X on Xbox, Y on Switch or R on a keyboard. Choose **Apply to** the named device to save its overlay, history and backup limits, and Linux screenshot preferences in `bridge.json` in its configuration directory. Both groups marked **On next launch** take effect when the game starts. If it’s running, look for **Requires game restart** beside unsaved changes. Steam launch options stay the same.
- **Melodies** — The Chronicle lists confirmed melodies when first observed, including ones already active on resume. They inform suggestions without an overlay announcement. Older recordings without melody data cannot establish when a melody was acquired.
- **Overlay** — In **Settings**, adjust opacity and scale. The overlay positions itself automatically. New Linux and SteamOS profiles default to **Vulkan** when the bundled layer is available. Buddy falls back to the native overlay if the layer cannot connect. Existing profiles keep their renderer. Choose **Automatic** for the native overlay. Apply and restart Ravenswatch. No system-wide layer registration or Steam launch edits are needed.
- **Screenshot copies** — On Linux, enable Steam’s uncompressed PNG copies and keep the overlay visible. **Auto** checks Buddy’s configured folder first, then Steam’s enabled PNG folder if unambiguous. **On** falls back to `~/.screenshots`. The directory must exist. Buddy keeps the Steam original and adds a `-buddy` copy only if it cannot detect the overlay in the capture. Both cases mark the moment in the Chronicle during a run. **Off** disables Buddy copies and screenshot bookmarks. Steam still saves the original.
- **Mac** — Open the top-row device menu and choose a paired gaming device or **All Devices**.

Bridge reads the local hero, held talents and tiers, item stacks, stats, modifiers, game time and score counters. In co-op, talent advice requires a verified local menu owner. When Bridge identifies the full party, switch heroes in Run History to see observed teammate health. The host usually has no separate damage counter for an ally. Buddy leaves that total unavailable and keeps your damage separate. In solo and co-op, Buddy can suggest magical objects, consumables, Grimoire rewards and Sandman purchases, and explain known refugee and corpse trades. In co-op, Bridge checks that the menu belongs to your game window and waits for the choices to settle after a reroll. Opening advice can also use the fixed starting pool. These menu readers are experimental. Exact refugee trades, teammate details, hit targets and victory detection still need work. A sustained solo death with no feathers followed by a level exit can register as Defeat. A co-op defeat requires the game's loss signal, no feathers and verified zero health for everyone at exit. Ambiguous exits stay Recorded.

To uninstall, remove the Buddy launch command from Steam and run `sh ~/Applications/buddy/uninstall.sh`. Recordings and backups stay in place.

## Friends and private devices

Open **Social** from the Buddy footer, F7 or the controller menu button (Options, Menu or +). Use the bumpers to switch between Social and Plugins, and the triggers to switch between Friends and Devices. Pair only your own computers in **Devices**. One approval lets them discover each other, exchange friends and recent messages, and change Ravenswatch settings. Existing private pairings receive this access on upgrade. Use **Friends** for other players. Exchange a friend code and accept the invitation. Friends get no device access.

Open a conversation with the D-pad and confirm. Use the west button to reply or the north button for quick phrases. Select **Send** to confirm. When a replay is selected, left and right move through the preview.

1. Select the co-op run in Run History. In Settings, choose your teammate under co-op sharing. Verify their nickname and the selected run before confirming. Buddy can establish that a run was multiplayer but cannot verify that a particular friend was there.
2. **Share live stats** offers the current hero, build, chapter, level, HP and available damage for this run. **Share summary at finish** independently offers the final build and up to 121 samples when this recording closes. A completed recording can also be offered directly for 30 minutes. Keep both desktops open on the same library while sharing. Switching libraries or closing Buddy can end an offer.
3. On the receiving side, enable live stats or **Keep latest replay summary** per friend. Both default off. The latest summary replaces the previous one, separately from your history. Compare elapsed times manually. Different clocks, recording gaps and resumes can shift them.
4. Stop sharing to withdraw access. Removing a friend clears their local summary. A copy already received by another player stays with them.

Only the selected perspective is offered. Friends cannot browse other runs, access saves, change settings or download raw recordings.

## Install on Windows x64

Run the **setup.exe** from [Releases](https://github.com/buddy-kit/mod-ravenswatch/releases/latest). Open **Ravenswatch Buddy** from Start to browse runs. Use **Ravenswatch with Buddy** to play with the overlay and recorder. Keep Steam launch options empty. The [live Windows checks](packaging/windows/README.md#live-acceptance-check) still need a Windows player.

The viewer checks the configured game folder, Setup metadata and Steam's
library list, including libraries on other drives. The Windows builds also
accept `play`, `bridge` and `overlay` without `--game` for a single detected installation.
In **Settings**, select **Launch Ravenswatch** to start through Steam.
If the game is already open, select **Start Buddy Bridge**.
Use one launcher per session. **Bridge running** means the recorder is active.
Bridge diagnostics go to `logs/desktop-bridge.log` in the Buddy data folder.

For a folder outside the library, use `ravenswatch-buddy --library PATH` from the command line.

## Browse runs

The viewer can open existing libraries without the game. Run History lists files directly in `recordings/`. Saved Games reads backups from `checkpoints/<backup>/`. Move copies outside those locations to keep them out of the viewer. New runs record automatically while you play through the launcher, even with the viewer closed. Completed recordings use Zstandard compression.

- Open the **Context Menu** on a run, saved build or backup with the top face button (Xbox Y, PlayStation Triangle, Switch X), keyboard Y, Shift+F10 or right-click. Use Up/Down to choose, confirm to select, and Back or Escape to cancel. Help lists the shortcut.
- Choose **Favorite** or **Unfavorite** in the menu. **Delete** asks for confirmation with **Cancel** selected first. Check the device name before confirming. Deleting a recording removes its chapters together. Deleting a backup leaves your current profile intact.
- To delete remotely, select a trusted personal device or a single-owner entry in **All Devices**. Both devices need an online Buddy worker and the Ravenswatch plugin from 0.8.0 or later. The original device checks the selection and current trust before deleting. A confirmed remote recording deletion also removes the matching copy on this viewer. Other devices’ copies and saved builds stay intact. Backup cards refresh on the next sync. If the result is unconfirmed, check the original device before retrying. Live recordings, imported folders and runs spanning devices cannot be deleted here.
- In **Run History**, select a run and scrub the timeline or select a Chronicle event. Step left or right to review events individually, even when the game clock was paused. Hover over a talent or item for details. Hover over the total duration to see how Buddy calculated it.
- Select **Analysis**, press **I** or click the **left stick** in Run History. Step through events or scrub the timeline to update the view. Press Back or Escape to return to the same moment. Scroll with the right stick or mouse wheel.
- Health, shards and damage per second (DPS) charts show the full recording. DPS averages the previous five seconds of recorded time and restarts after gaps, chapter changes or damage resets. Its logarithmic scale keeps small fights visible alongside big bursts. Zero stays at the baseline. The cursor and peak show actual DPS. The run summary and chapter comparison keep damage totals. The vertical line, dots and current values follow the timeline. Peak covers the whole run.
- Build changes and chapter comparisons stop at the selected moment. Comparisons use the lowest observed HP, net shard changes and damage increases between consecutive readings. Gaps and counter resets can leave some changes uncounted. Shard drops include purchases and losses.
- The Chronicle groups a down and its confirmed revival at the moment the hero fell. Select the entry to inspect that moment. It shows the recovery time and identifies a feather or altar when supported. Shared feather changes stay separate when several heroes are down.
- Look for **Map** under the hero portrait in Run History. Open **Analysis** and select a moment within a recorded chapter. Chat replays omit position samples.
- With position samples, the map follows the recorded hero. Trails highlight the last three minutes. Dots show the latest positions and red crosses mark where players went down. An ally can revive a downed player without spending a feather.
- A mint ring highlights a nearby stop to check when at least a minute remains. Low HP favors a Healing Fountain. For a visible Mirror Room, Buddy can compare recorded inventory and prices with the selected device’s current target. If a desired copy looks too expensive, look for a highlighted Dream Crystal instead. A paired target needs a matching saved build on this viewer. Distances are straight lines. Stock, access and rewards remain unverified.
- Landmark icons show places previously displayed in that area. They do not confirm completion. The legend gives the first sighting of each landmark type. Dimmed pins were subsequently hidden. Route distance only sums connected samples in the displayed area. Co-op combat shows observed damage gains and the lowest recorded health for each continuous teammate binding. Chapter map alignment is approximate. Distant rooms use a plain background. Missing artwork falls back to a plain route and numbered landmarks.
- Hover over **?** for page shortcuts or click to pin them. Toggle help with **F1**, **?** or a right stick click (R3). Click the end of the timeline to follow the latest event.
- Use the bumpers or Tab to cycle through Run History, Builds, Saved Games and Settings. In the Buddy plugin, either trigger opens the device picker from Run History, Builds or Saved Games. In Settings, the triggers switch sections. Browse runs and events with the D-pad, inspect items with the left stick and scroll the Chronicle with the right stick.
- Co-op cards show the party at the selected moment. Move the left stick up from the top of a build, then left or right to inspect a hero. Move down to return to the build.
- On macOS, connect a controller recognized by macOS and bring Buddy to the front. Press a D-pad button to switch to controller prompts.
- On Windows, the viewer supports Xbox and other XInput-compatible controllers.
- Use the top-row device menu in **Run History** or **Saved Games** to choose a library. Manage devices and friends under **Social**. **All Devices** includes paired recordings and existing cached archives.
- Select a gaming device from the top-row device menu, then open **Settings**. Review the target and use **Apply** to change its overlay, retention or **Back up on Save & Quit**. A Mac can manage gaming devices and view recordings. Restore saves on the original device.
- Paired devices exchange recordings and saved chapter summaries. Profile files stay on the original device. Restore from the original device’s local library.

### Share a replay or build

1. In **Run History**, select a finished run. Open the context menu and choose **Share**.
2. Pick **Share replay** for the timeline and stats, or **Share final build** for the final hero, talents and magical objects. Build needs at least one recognized talent or item. Press confirm to choose a friend.
3. Move up or down to select the recipient. Check **Send to** and confirm. For a build, move right to **Save a copy** to keep a `.buddybuild` file in Downloads. Back or Escape cancels.

Open a received card in Social with confirm or a click. Shared replays show the recorded difficulty and recognized modifiers. **Known modifiers** means the list may be incomplete. **Back to chat**, controller Back or Escape closes the replay. Select a build card anywhere on the row to see all talents and magical objects. The final **[…]** tile marks the full view. Scroll with up and down. **Import** saves a private copy under Buddy’s `builds/ravenswatch` folder. **Cancel** or Back returns to the conversation. Neither action changes your active recommendations.

### Builds

Build Maker links are unsupported in 0.8.0. Previously saved plans still open offline.

Use the bumpers or Tab to open **Builds**. Create a plan, extract the final build from a run in the selected library, or choose **Import from chat or Downloads**. Open a shared replay first to download it. For chat builds, use **Import** on the card. Only compatible Ravenswatch builds are offered. Saving an edit creates a private copy and leaves the original file alone.

Select a portrait to start a new build. Selecting a saved build opens the editor directly. Back cancels the draft and returns to the same entry. To start from a recording, choose **Extract final build** in Run History or move to an earlier moment and choose **Extract at** with its timestamp. Previously saved plans remain available offline. Targets use talent names and object counts.

In **Rename**, the caret starts at the end of the current name. Use the QWERTY keyboard or type directly. Choose **←** or **→** to fix a typo, **·** for the separator in automatic names, or **Clear** to start over. The left face button erases one character and the top face button toggles Shift. **Done** keeps the draft name. **Back** cancels just this edit.

Use the D-pad or left stick to browse. Press Right on a saved build to inspect talents and objects, then Back to return to the list. Hover an icon with the mouse for the same tooltip. Green **Active** means the planned copies complete the set. Gold shows incomplete sets and bonuses that require Lucky Hans.

Confirm a talent slot or the diamond **+** to open its picker. Select an icon to preview it in the bottom row. Object descriptions include set bonuses and the copy thresholds with and without Lucky Hans. Confirm applies the choice. Back closes the picker without changing the draft.

In the build editor, hover briefly or focus a slot to see its effects below the grid. Move to the shared **Lower / Raise** or **Less / More** controls, or use the left and top face buttons (**X / Y** on Xbox, **Square / Triangle** on PlayStation, **R / F** on keyboard) to adjust rarity or quantity. Decreasing a stack of one opens a removal preview. Confirm removes it and Back keeps it. Changing the Ultimate in slot 5 clears its upgrade in slot 10.

The **Hero** row at the top of **Effects** estimates maximum HP at level 10 for a standard run. It applies nine 10% increases to starting HP, then includes Vitality from the build and selected fountains. Each point adds 1% HP, or 0.5% with Bloody Mary’s Mirror ([wiki](https://ravenswatch.wiki.gg/wiki/Vitality)). Run modifiers, unmodeled talents and pickups can change the result. Across nine recordings, 29 same-chapter level-ups above 10 with verified builds, reconciled inventory and unchanged reported Vitality and modifiers showed another 10% each, compounded through level 16.

Starting HP estimates from recordings range from 80 for Geppetto and Pied Piper to 120 for Beowulf and Kintaro. Juliet uses the [1.06 value](https://ravenswatch.wiki.gg/wiki/Version_1.06). Carmilla uses a [historical estimate](https://primagames.com/tips/how-to-unlock-each-hero-in-ravenswatch-1-0). Romeo’s starting HP is still unknown.

The right-hand **Effects** panel groups estimated stat changes by ability. Select **Effects** to browse the rows. The teal **Run assumptions** grid below the results is editable. Move with the D-pad or arrow keys. Hover or focus an icon for its effect. Select toggles a switch or resets a number. Adjust numbers with the same buttons as item quantities. With a mouse, click to increase, right-click to decrease and middle-click to reset. Back resumes editing. These inputs affect only the preview and reset when you leave the editor.

Try [melodies](https://ravenswatch.wiki.gg/wiki/Melodies) and [game modifiers](https://ravenswatch.wiki.gg/wiki/Difficulty) individually or together. Count only the keys and completed 20-second intervals that earned rewards. Lady of the Lake applies to every [healing fountain](https://ravenswatch.wiki.gg/wiki/Healing_Fountain) and [sacrificial idol](https://ravenswatch.wiki.gg/wiki/Sacrificial_Idol) entered. Melodies and modifiers use game icons when available. The preview excludes extra stat pickups and healing orb stacks. A dash leaves an input unspecified. Healing and price combinations are estimates.

Bonuses that need a trigger are separate from fixed totals or explained in tooltips. The Mortar crosses out planned Legendaries and replaces their effects with 50 DMG each. Removing it restores them. Dragon Hide counts only rated talents. For Holy Grail, enter the base heal observed at your chosen level to estimate healing with provider-side Mermaid Tears before rounding.

Choose a gaming device in the top selector. A green **Target** badge marks the matching saved build for each hero on that device. Remote badges refresh every 30 seconds while the list is open. **All Devices** shows no target badges. Use **Save & target** in the editor or **Set target** from the saved build’s context menu. Check the destination and confirmation before starting the game. A paired device needs a compatible Buddy plugin, networking and permission to edit settings. If confirmation fails, refresh the target before retrying. Selecting a remote device never falls back to local targeting.

Open a saved build’s context menu and choose **Set target → All devices** to review the current target for that hero on each paired device. With **All Devices** selected, **Save & target** opens the same review. Choose **Apply to all** to update available gaming devices, including the current Windows or Linux device. Macs can review and apply targets remotely. Viewer-only devices are skipped.

Check each confirmation. **Retry failed** skips confirmed devices. Offline changes are never queued. If a target changed elsewhere, use **Refresh** to review it first. You can still change one device independently afterward.

The overlay favors missing goals among verified offers for the matching hero. Unknown ranks, incomplete offers and unsupported menus can limit suggestions. The Magic Mirror budget estimates the price if a copy is offered. **Clear target** restores ordinary advice on the selected device. **Collection alerts** in overlay settings are optional and off by default. They show completed sets and remind you to collect healing orbs after a confirmed Hungry Grass reset. Run History records the reset separately from revival. Orb pickups remain unmeasured.

### Reviewing advice

In Run History, click the advice line, press **C** or move the right stick sideways to compare the original recommendation with current advice. Older recordings can lack the original. To report a problem, open an existing bookmark, choose **Report**, describe the problem and review the preview. Saving creates a local text file. It does not upload the replay or include the private bookmark note.

## Where Buddy stores your data

Close the old viewer and game before updating. The first launch moves managed data from the old `ravenswatch-overlay` folder, or from the previous portable layout. Buddy checks the copied files before removing originals. Leave enough free space for a second copy during the move. If two recordings conflict, Buddy stops and keeps both. Manually archived runs stay where you put them.

| System | Application | Data folder |
| --- | --- | --- |
| Windows Setup | `%LOCALAPPDATA%\Programs\Buddy Platform` | `%LOCALAPPDATA%\Ravenswatch Buddy` |
| Earlier Windows portable builds | Extracted folder | `Data` beside the EXE |
| macOS | `/Applications/Buddy.app` | `~/Library/Application Support/Ravenswatch Buddy` |
| Linux and SteamOS | `~/Applications/buddy` | `~/.local/share/ravenswatch-buddy` |

- Local runs live in `library/recordings` and save backups in `library/checkpoints`. Buddy imports existing run stars from the local and All Devices favorites files once. Keep `library/.retention-v1` with the library. It tracks stars and verified cleanup for each recording device. Older downloads in `devices/<host>` may contain private save profiles. Imported folders and save favorites keep their own stars.
- Paired devices share missing game icons and chapter map previews automatically. Update the plugin on both devices and enable sync. Each computer uses one artwork cache for all libraries. Existing valid files are reused.
- On Windows, settings are in `config/settings.json`, artwork in `cache/artwork` and logs in `logs` inside the data folder. On Mac, settings use the same relative path, artwork lives in `~/Library/Caches/Ravenswatch Buddy/artwork` and the log directory is `~/Library/Logs/Ravenswatch Buddy`.
- Linux uses `~/.config/ravenswatch-buddy/settings.json`, `~/.cache/ravenswatch-buddy/artwork` and `~/.local/state/ravenswatch-buddy/` for logs and overlay positions. Absolute `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME` and `XDG_STATE_HOME` override the defaults. The desktop installer adds `~/.local/bin/ravenswatch-buddy` if available.
- Run `ravenswatch-buddy paths` with an installed build to print resolved directories. For testing, set `RW_BUDDY_HOME` to an absolute, dedicated directory to isolate Buddy data. The portable marker always takes precedence.

The game keeps its live profile in `_Save`. Device sync leaves it on the gaming machine.

## Save and restore

Solo Save & Quit backups default to on for new installations. Existing preferences are preserved. Check **Settings → Back up on Save & Quit** before playing. Use **Save & Quit** after a boss and wait at the menu for the backup. Buddy expects one local save profile.

**Restoring replaces the whole profile, including ranks and unlocks.** Close Ravenswatch and use **Saved Games → Context Menu → Restore** on the Linux gaming PC. Buddy verifies a recovery copy before switching. To undo, select the matching **Previous profile** by date and time. Progress from different profiles stays separate.

Run and backup retention default to **Unlimited**. Select the recording device at the top, then choose 10, 50 or 100 runs in Settings. You can apply the same change from a paired device with settings access. Each recording device has its own limit. With 20 favorites and a limit of 10, you keep those 20 plus the 10 newest unstarred runs. Resumed chapters count together. Star a run in its library or in **All Devices**.

**Changing the run limit or archiving a new run can permanently remove older runs.** Install a compatible plugin on every paired device and let favorites sync before lowering the limit. The recording device waits for a fresh exchange with all peers, including any that were offline. Matching paired copies disappear on subsequent syncs. Deleting a file manually does not propagate. Imported folders and old SSH downloads are independent.

Backup retention stays local. Choose 5, 10 or 20 saved games. Manual backups, recovery copies and favorite saves are protected.

## Troubleshooting

If a run is missing, verify your launch option or shortcut, the game version and the selected device. The viewer alone cannot record gameplay. Close the game before changing installations. `ravenswatch-buddy paths` prints Buddy’s resolved directories.

For offline diagnostics, `inspect --state file.json` accepts a single JSON snapshot such as `{"status":"fresh","data":{"level":2}}`. Use `replay run.jsonl --instant` for recordings. File-based diagnostic commands require an explicit snapshot path.

Run `ravenswatch-buddy regression <recordings-directory>` to inspect solo and co-op menus. Each entry under `menus` reports the opening time and milliseconds until confirmed contents. A null delay means the recording has no confirmed contents for that opening. New captures distinguish searching, retrying, unverified data and waiting for a matching second sample. The timings measure Bridge recognition. They exclude rendering time. Starting menus wait for the actual cards, and local co-op picks require matching inventory or talent changes.

Selection totals include confirmed inventory picks. A selection event for the same menu takes precedence in the totals. The separate inventory counters cover only verified inventory changes. `inventory_disagreements` lists up to 32 picks per recording with their timestamps and alternative suggestions.

The regression summary includes `openings` when a recording starts at level one with a zero game clock, zero Vitality, no talents or items and reconciled inventory. Each distinct recording contributes at most one observation. Compare `max_hp` separately from current `hp`. Group by hero, party size, difficulty, recorded modifiers and game build before comparing patches. A null value means missing evidence. An empty modifier list without complete coverage does not rule out modifiers. These observations never change build estimates automatically.

Use `ravenswatch-buddy regression --summary` to scan local and paired recordings together. For a single run, `ravenswatch-buddy regression <recording>` lists experimental map observations with nearby menus, stat changes and room visits. A missing marker does not rule out a location, and a disappearing icon alone cannot confirm a reward. See [marker diagnostics](BUDDY-PLUGIN.md#marker-diagnostics) for details.

## Build from source

Check out [Buddy](https://github.com/buddy-kit/buddy) at the revision in [packaging/buddy-ref](packaging/buddy-ref) beside this repository as `../Buddy`. The hosted macOS controller loop lives in the SDK. Use stable Rust, Python 3.12 and native C/C++ tools. Build on the target OS.

- Linux x64 — `bash package.sh`
- macOS with Xcode command line tools — `bash package.sh --macos`
- Windows x64 with MSVC Rust, Git Bash and Inno Setup 6 — `bash package.sh --windows`

The build writes the plugin ZIP and combined installer to `target/dist/<version>/` under the Cargo target directory. Release CI verifies all four ZIPs and publishes `SHA256SUMS`. See the [package contract](BUDDY-PLUGIN.md#release-contract) and [Windows checks](packaging/windows/README.md).

### Run bookmarks

Press **M** or **Mark** in Run History to mark the displayed moment, including when following a paired device. Select a bookmark in the Chronicle or mark the same moment again to edit its optional note. Bookmarks sync between confirmed personal devices. They stay outside recording files, friend feeds and portable reports.

On SteamOS, assign **Take Screenshot** to a rear grip in Steam Input. With screenshot copies enabled and Steam PNGs configured, a capture bookmarks that moment. The original stays untouched. **L3 + R3** no longer adds a bookmark.
