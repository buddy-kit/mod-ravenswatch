# Ravenswatch Buddy

An unofficial in-game overlay and desktop run viewer for Ravenswatch. Get suggestions during choices, track damage, and revisit your build at any point in a recorded run.

## Install the 0.5.1 plugin

Install [Buddy 0.2.0](https://github.com/buddy-kit/buddy/releases/tag/v0.2.0) for your platform. After the plugin is published, open **Your games → Refresh**, then install and open **Ravenswatch**. Buddy remembers your last game. Press both sticks to switch games, or use the bottom menu.

The plugin packages include the desktop viewer and recorder executable. Installing a plugin alone does not configure Steam launch options or Windows shortcuts. Keep an existing working launcher. For a fresh SteamOS setup see the [combined installer instructions](BUDDY-PLUGIN.md#steamos-preview-installer). macOS is a viewer for paired devices and local archives.

## Networking

Choose how Buddy syncs during SteamOS setup or on first launch on Mac and Windows. Change it anytime in **Settings → General → Networking**.

- **Always available** starts at sign-in. Choose this on Steam Deck to follow runs from another computer while the desktop app is closed.
- **While Buddy is open** runs sync with the desktop app. This is the recommended Windows setting.
- **Disabled** keeps local recording and existing pairings. Sync resumes when you enable networking again.

Background sync requires a supported login service. Approve it in System Settings if macOS asks. You can change modes independently on each device. Friend sharing requires the desktop app.

## Playing and watching

Launch Ravenswatch with the installed SteamOS launch option or the Windows **Ravenswatch with Buddy** shortcut. The Rust Buddy Bridge runs alongside the game, feeds the HUD and archives runs independently of the desktop window. The viewer can stay closed, including on Steam Deck.

Buddy uses [device pairing](BUDDY-PLUGIN.md#recording-sync-preview) to follow live and completed recordings. Use the header menu to follow one device or select **All Devices** to join chapters across devices. Open **Settings → Connections** to pair with one eight-character code and approve the request on the other device. The standalone installers below describe the previous distribution.

## Standalone Bridge (legacy installation)

Download the installer for your platform from [Releases](https://github.com/pegasd/mod-ravenswatch-buddy/releases). Close the game before installing Buddy. Setup leaves game files alone.

**Upgrading from 0.3.0 or earlier?** Disable the old Buddy collector and restore a clean game installation first. On SteamOS, remove the old Buddy wrapper from Launch Options before setup. Keep unrelated custom options. Your recordings and backups can stay in place.

Bridge supports Ravenswatch **1.06.02.03.27532**. Bridge checks the executable hash and records only supported builds. It reads gameplay state from the selected game and watches its level log. It never writes to the game process. If access is denied, keep your normal system permissions and check the log.

### When Ravenswatch updates

Keep the Steam launch command unchanged. If Buddy cannot verify the game build, Steam can still start Ravenswatch. The overlay, recording and automatic backups pause. Check **Settings → Ravenswatch** on the gaming device for game compatibility. Install a compatible Buddy update in the same location and launch the game normally. Buddy checks again each launch. Existing runs and backups stay available.

## Install on SteamOS

In Desktop Mode, download **`ravenswatch-buddy-<version>-linux-x86_64.desktop`** from Releases and open it. Allow execution when KDE prompts. Leave the default choices selected for the viewer and Bridge. **Add desktop application to Steam** includes library artwork and keeps your custom images.

Select **Continue** to choose how Buddy syncs. **Always available** starts a background service at sign-in. If your session cannot run a user service, setup offers **While Buddy is open** or **Disabled**. Select **Install** to apply your choice. Updates keep your existing networking preference and skip this step.

Leave Steam running. The preview installer can set empty launch options through Steam’s existing local UI interface and verify the change. It never enables debugging. If Steam is already closed, setup can configure the saved options directly.

If the interface is unavailable or you have custom launch options, Setup offers a command to copy into **Ravenswatch → Properties → Launch Options**. Keep any custom settings. For the standard SteamOS user, the command is

```sh
"/home/deck/Applications/buddy/ravenswatch-buddy" play -- %command%
```

- **SteamOS / Linux** — Put `"/absolute/path/to/ravenswatch-buddy" play -- %command%` in the game's Steam launch options. Bridge uses the game in the launch command, including an installation on removable storage. To specify a folder, add `--game "/path/to/Ravenswatch"` before `--`. Add `--headless` for recording alone. Removing the launch option disables the integration.
- **Windows x64** — From a source build, run `ravenswatch-buddy.exe play --game "D:\SteamLibrary\steamapps\common\Ravenswatch"` before starting the game in Steam. Bridge waits up to two minutes for its window. Windows gameplay testing is pending.
- **Settings** — On the gaming device, open **Settings → Ravenswatch**. Use up/down to select a row and left/right to change it. The preview updates as you browse. The Apply shortcut is Square on PlayStation, X on Xbox, Y on Switch or R on a keyboard. Choose **Apply to** the named device to save its overlay, history and backup limits, and Linux screenshot preferences in `bridge.json` in its configuration directory. Restart Ravenswatch if already open. Steam launch options stay the same.
- **Melodies** — The Chronicle lists confirmed melodies when first observed, including ones already active on resume. They inform suggestions without an overlay announcement. Older recordings without melody data cannot establish when a melody was acquired.
- **Overlay** — In **Settings → Ravenswatch**, adjust opacity and scale or reset the position. New Linux and SteamOS profiles default to **Vulkan** when the bundled layer is available. Buddy falls back to the native overlay if the layer cannot connect. Existing profiles keep their renderer. Choose **Automatic** for the native overlay. Apply and restart Ravenswatch. No system-wide layer registration or Steam launch edits are needed.
- **Screenshot copies** — On Linux, enable Steam’s uncompressed PNG copies and keep the overlay visible. **Auto** checks Buddy’s configured folder first, then Steam’s enabled PNG folder if unambiguous. **On** falls back to `~/.screenshots`. The directory must exist. Buddy keeps the Steam original and adds a `-buddy` copy only if it cannot detect the overlay in the capture. Both cases mark the moment in the Chronicle during a run. **Off** disables Buddy copies and screenshot bookmarks. Steam still saves the original.
- **Mac** — Choose a paired gaming device, All Devices or a local archive folder.

Bridge reads the local hero, held talents and tiers, item stacks, stats, modifiers, game time and score counters. In co-op, talent advice requires a verified local menu owner. When Bridge identifies the full party, switch heroes in Run History to see observed teammate health. The host usually has no separate damage counter for an ally. Buddy leaves that total unavailable and keeps your damage separate. In solo and co-op, Buddy can suggest magical objects, consumables, Grimoire rewards and Sandman purchases, and explain known refugee and corpse trades. In co-op, Bridge checks that the menu belongs to your game window and waits for the choices to settle after a reroll. Opening advice can also use the fixed starting pool. These menu readers are experimental. Exact refugee trades, teammate details, hit targets and victory detection still need work. A sustained solo death with no feathers followed by a level exit can register as Defeat. A co-op defeat requires the game's loss signal, no feathers and verified zero health for everyone at exit. Ambiguous exits stay Recorded.

To uninstall, remove the Buddy launch command from Steam and run `sh ~/Applications/buddy/uninstall.sh`. Recordings and backups stay in place.

## Friends and private devices

Under **Settings → Connections**, choose a device or friend, confirm to enter the details and use Back to return to the list. **Add device** is for your own computers. For co-op use **Add friend** on both computers, exchange five-minute friend codes privately and assign a nickname on each side. These contacts belong to this Ravenswatch installation. Friend codes never grant device access.

1. Select the co-op run in Run History. Open Connections and choose your friend. Verify their nickname and the selected run before confirming. Buddy can establish that a run was multiplayer but cannot verify that a particular friend was there.
2. **Share live stats** offers the current hero, build, chapter, level, HP and available damage for this run. **Share summary at finish** independently offers the final build and up to 121 samples when this recording closes. A completed recording can also be offered directly for 30 minutes. Keep both desktops open on the same library while sharing. Switching libraries or closing Buddy can end an offer.
3. On the receiving side, enable live stats or **Keep latest replay summary** per friend. Both default off. The latest summary replaces the previous one, separately from your history. Compare elapsed times manually. Different clocks, recording gaps and resumes can shift them.
4. Stop sharing to withdraw access. Removing a friend clears their local summary. A copy already received by another player stays with them.

Only the selected perspective is offered. Friends cannot browse other runs, access saves, change settings or download raw recordings.

## Windows desktop recording from source

The viewer checks the configured game folder, Setup metadata and Steam's
library list, including libraries on other drives. The Windows builds also
accept `play`, `bridge` and `overlay` without `--game` for a single detected installation.
In **Settings → Ravenswatch**, select **Launch Ravenswatch** to start through Steam.
If the game is already open, select **Start Buddy Bridge**.
Use one launcher per session. **Bridge running** means the recorder is active.
Bridge diagnostics go to `logs/desktop-bridge.log` in the Buddy data folder.


To import a library, enter its path, its recordings folder or the portable app
folder in Settings. Buddy includes paired device caches in
All Devices. The standalone viewer can read those caches offline.

## Install on Windows x64

### Windows Setup

Run **`ravenswatch-buddy-setup-<version>-windows-x86_64.exe`**. Setup defaults to Desktop Buddy and Bridge. Confirm the detected Steam library or select the folder containing `Ravenswatch.exe`. Find it in Steam under **Manage → Browse local files**. Start **Ravenswatch with Buddy** from the Start menu. It opens the game through Steam and waits for the selected game window. If the game moves, Buddy searches Steam libraries again. Rerun Setup to choose between multiple installations. Launching the game directly through Steam skips Bridge on Windows. To join an open game, select this PC in Desktop Settings and choose **Start Buddy Bridge**. You can close Desktop while recording.

## Browse runs

- **Linux** — Open **Ravenswatch Buddy** from the applications menu or run `ravenswatch-buddy` directly.
- **Mac with Apple silicon** — Open the DMG from [Releases](https://github.com/pegasd/mod-ravenswatch-buddy/releases), drag **Ravenswatch Buddy** into **Applications**, then eject the disk image. The app is ad-hoc signed and has not been notarized.
- **Windows x64** — Open **Ravenswatch Buddy** from Start after [installing the viewer](#install-on-windows-x64). With both components installed, the viewer reads icons from the game folder you selected.

The viewer can open existing libraries without the game. Run History lists files directly in `recordings/`. Saved Games reads backups from `checkpoints/<backup>/`. Move copies outside those locations to keep them out of the viewer. New runs record automatically while you play through the launcher, even with the viewer closed. Completed recordings use Zstandard compression.

- In **Run History**, select a run and scrub the timeline or select a Chronicle event. Hover over a talent or item for details. Hover over the total duration to see how Buddy calculated it.
- Hover over **?** for page shortcuts or click to pin them. Toggle help with **F1** or **?**, **Menu** on Xbox or Steam Deck, **Options** on PlayStation, or **+** on Switch. Click the end of the timeline to follow the latest event.
- With a controller, change tabs with the triggers, browse runs and events with the D-pad, inspect items with the left stick, and scroll the Chronicle with the right stick.
- On Windows, the viewer supports Xbox and other XInput-compatible controllers.
- Choose a library from the device menu in the header. Manage devices and friends under **Settings → Connections**. **All Devices** includes paired recordings and existing cached archives.
- On Mac, use **Settings → Ravenswatch** to inspect a paired gaming device. For remote changes, enable **Allow remote edits** for that Mac in Connections on the gaming device. Select the Mac in **Device details** to grant or revoke access. To change automatic backups, select the gaming device in **Connections**, change **Back up on Save & Quit** and confirm with **Apply**.
- Paired devices exchange recordings and read-only saved chapter summaries. Restore from the original device’s local library. Use **Rename** in Connections to change your shared name or set a local nickname for a peer.

## Where Buddy stores your data

Close the old viewer and game before updating. The first launch moves managed data from the old `ravenswatch-overlay` folder, or from the previous portable layout. Buddy checks the copied files before removing originals. Leave enough free space for a second copy during the move. If two recordings conflict, Buddy stops and keeps both. Manually archived runs stay where you put them.

| System | Application | Data folder |
| --- | --- | --- |
| Windows Setup | `%LOCALAPPDATA%\Programs\Ravenswatch Buddy` | `%LOCALAPPDATA%\Ravenswatch Buddy` |
| Earlier Windows portable builds | Extracted folder | `Data` beside the EXE |
| macOS | `/Applications/Ravenswatch Buddy.app` | `~/Library/Application Support/Ravenswatch Buddy` |
| Linux and SteamOS | `~/Applications/buddy` | `~/.local/share/ravenswatch-buddy` |

- Local runs live in `library/recordings`, save backups in `library/checkpoints` and local stars in `library/favorites.json`. Previously downloaded libraries in `devices/<host>` include downloaded save profiles. Treat them as private. All Devices and imported folders store favorites under `all-devices` and `imports`.
- Paired devices share missing game icons automatically. Update the plugin on both devices and enable sync. Each computer uses one artwork cache for all libraries. Existing valid files are reused.
- On Windows, settings are in `config/settings.json`, artwork in `cache/artwork` and logs in `logs` inside the data folder. On Mac, settings use the same relative path, artwork lives in `~/Library/Caches/Ravenswatch Buddy/artwork` and the log directory is `~/Library/Logs/Ravenswatch Buddy`.
- Linux uses `~/.config/ravenswatch-buddy/settings.json`, `~/.cache/ravenswatch-buddy/artwork` and `~/.local/state/ravenswatch-buddy/` for logs and overlay positions. Absolute `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME` and `XDG_STATE_HOME` override the defaults. The desktop installer adds `~/.local/bin/ravenswatch-buddy` if available.
- Run `ravenswatch-buddy paths` with an installed build to print resolved directories. For testing, set `RW_BUDDY_HOME` to an absolute, dedicated directory to isolate Buddy data. The portable marker always takes precedence.

The game keeps its live profile in `_Save`. Device sync leaves it on the gaming machine.

## Save and restore

Solo Save & Quit backups default to on for new installations. Existing preferences are preserved. Check **Settings → Connections → My devices → Device details → Back up on Save & Quit** before playing. Use **Save & Quit** after a boss and wait at the menu for the backup. Buddy expects one local save profile.

**Restoring replaces the whole profile, including ranks and unlocks.** Close Ravenswatch and use **Saved Games → Restore** on the Linux gaming PC. Buddy verifies a recovery copy before switching. To undo, select the matching **Previous profile** by date and time. Progress from different profiles stays separate.

Run and backup retention default to **Unlimited**. In Bridge settings, choose 10, 50 or 100 runs and 5, 10 or 20 saved games. Older limits stay in effect until changed. Older entries are removed as new ones are archived. Local favorites, manual backups and recovery copies are protected.

## Troubleshooting

If a run is missing, verify your launch option or shortcut, the game version and the selected device. The viewer alone cannot record gameplay. Close the game before changing installations. `ravenswatch-buddy paths` prints Buddy’s resolved directories.

For offline diagnostics, `inspect --state file.json` accepts a single JSON snapshot such as `{"status":"fresh","data":{"level":2}}`. Use `replay run.jsonl --instant` for recordings. File-based diagnostic commands require an explicit snapshot path.

Run `ravenswatch-buddy regression <recordings-directory>` to inspect solo and co-op menus. Each entry under `menus` reports the opening time and milliseconds until confirmed contents. A null delay means the recording has no confirmed contents for that opening. New captures distinguish searching, retrying, unverified data and waiting for a matching second sample. The timings measure Bridge recognition. They exclude rendering time. Starting menus wait for the actual cards, and local co-op picks require matching inventory or talent changes.

Use `ravenswatch-buddy regression --summary` to scan local and paired recordings together. For older recordings with map events, the room counts under `marker_events` require a matching hidden-to-visible transition for the same marker on the same map. Missing counts do not establish that a room was absent. New Bridge captures sample marker components during gameplay. See [marker diagnostics](BUDDY-PLUGIN.md#marker-diagnostics) for the limits of this evidence.

## Build from source

Use stable Rust, Python 3 and a C compiler. Run `bash package.sh` on x86-64 Linux or `bash package.sh --macos` on macOS with Xcode command line tools. The Mac build installs pinned DMG tools in a Python virtual environment under `target/`.

On Windows x64, use Git Bash with PowerShell 7, MSVC Rust and the Visual Studio C++ build tools. Run `bash package.sh --windows` to build the viewer and overlay. The script verifies pinned Inno Setup downloads. Follow the [Windows test instructions](packaging/windows/README.md#build-and-test) to exercise Setup.

Local builds write packages and SHA-256 checksums to `target/`. Run `ravenswatch-buddy --help` on an installed copy for recording and analysis commands. Buddy includes Germania One and third-party dependency notices in `licenses/` on Linux and Windows and `Contents/Resources/` on Mac.

### Run bookmarks

Press **M** or **Mark** in Run History to mark the displayed moment, including when following a paired device. Select a bookmark in the Chronicle or mark the same moment again to edit its optional note. Bookmarks sync between confirmed personal devices. They stay outside recording files, friend feeds and portable reports.

Hold **L3 + R3** together for about a second on a supported controller. Buddy observes the buttons without blocking their game actions. On SteamOS you can also assign **Take Screenshot** to a rear grip in Steam Input. With screenshot copies enabled and Steam PNGs configured, Buddy marks new captured screenshots during a run. Steam originals remain untouched.
