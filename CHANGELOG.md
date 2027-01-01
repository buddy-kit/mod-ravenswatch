# Changelog

## [Unreleased]

The current release candidate is 0.8.0-rc9.

### Added

- **Desktop** — Open a context menu on runs, builds and saves with the top face button, Y, Shift+F10 or right-click. Help shows the shortcut. Share, favorite or target from the list. Selecting a saved build opens the editor directly.
- **Desktop** — Extract a build from the final recorded loadout or at the selected timeline event. Review it in the editor before saving.
- **Desktop** — Delete a finished run or a verified backup from its original device, including from a trusted personal viewer or All Devices. Confirm the destination with Cancel selected first. Deleting a remote run also removes the matching copy on the requesting viewer. Other copies stay intact. Whole-profile restore remains local and asks for confirmation.

- **CLI** — Compare fresh level-one hero stats with `regression --summary`. Keep observed and maximum health separate alongside recorded modifiers, difficulty and game build.

- **Desktop** — Preview melodies, game modifiers and map or object effects in a compact icon grid below the results. Hover or focus an icon to inspect its effect.
- **Desktop** — Show the Hero row first in Effects with estimated level 10 maximum HP, Vitality adjustments and observed growth beyond level 10.
- **Desktop** — Review and apply a hero’s build across paired gaming devices from any viewer, with per-device confirmations and manual retry for failed updates.
- **Desktop** — Identify active builds with a green Target badge for the selected device. Controller focus stays gold.

- **Desktop** — See estimated bonuses by ability beside the build editor. Baba Yaga’s Mortar crosses out planned Legendaries and counts their damage bonus instead of their original effects.

- **Desktop** — Rename builds with a controller-friendly on-screen keyboard, touch, mouse or physical keyboard. The current name starts selected and Back restores it.

- **Desktop** — Mark recognized camp offers in the Chronicle separately from confirmed transactions. Reopening a conversation creates another choice without implying a purchase.

- **Desktop** — Show the observed Star balance change beside replacement cards in the Chronicle when consecutive hands agree with the recorded balances. An unchanged balance does not imply the next reroll is free.

- **Desktop** — Estimate Dragon Hide armor from rated talents and try a measured Holy Grail base heal with provider-side Mermaid Tears. The preview excludes the Ultimate from armor and suppresses consumed Grail effects.

- **Desktop** — Highlight a nearby stop on the replay map. Compare the selected device’s current build target with recorded stacks and prices to suggest checking a Mirror Room or collecting shards first.

- **Desktop + In-game** — Track a confirmed local Hungry Grass reset separately from revival in Run History. Optional Collection alerts remind you to collect healing orbs after getting back up. The current bonus stays unknown when pickup counts are unavailable.

- **Desktop** — Browse saved builds by portrait, choose a hero from a grid and edit numbered talent slots. Inspect talent and object tooltips in saved builds and the editor. Active set bonuses are highlighted in green. Browse larger icons with descriptions and set effects below the grid. Preview choices above the confirmation buttons and adjust rarity or quantity directly on the build with mouse, keyboard or controller.

- **In-game** — Show a conditional Magic Mirror budget for a missing target copy when ownership, global discounts and shard balance are known. Check availability in the game menu.

- **Desktop** — Explore Ogre Blood and Golden Egg damage in Build effects using estimated Vitality and completed groups of 150 shards spent.

- **Desktop + In-game** — Enable Collection alerts in overlay settings for a three-second notice when a new set completes during quiet gameplay. Alerts start off and skip existing sets on resume.

- **Desktop** — Show game compatibility warnings for paired gaming devices and partial recordings. Distinguish an unreadable executable from an unsupported patch in the Windows launcher.

- **Desktop** — Replay maps distinguish discovery, proximity and observed teleporter activation. Exclude stale markers and unverified teleporters from nearest-pin guidance after gaps.

- **Desktop + In-game** — Set or clear a hero’s overlay target on the selected paired gaming device. Confirm the saved target, detect conflicts and keep the build editor open when switching devices.

- **Desktop** — Preview and save a local diagnostic report from a Run History bookmark. Include selected stats and advice categories without attaching recordings, device identities or private notes.

- **Desktop + In-game** — Record offer advice with new runs. Click the advice line, press C or move the right stick sideways to compare with current scoring at the same moment. Current scoring ignores active local targets.

- **Desktop** — Preview planned object effects and collections in the build editor. See which Legendaries the Mortar consumes.

- **Desktop + In-game** — Record the exact executable fingerprint so stats from different patches can be compared separately, even when both support the same recording features.

- **Desktop** — Edit ten fixed talent slots and diamond-shaped magical objects with mouse, keyboard or controller. Keep gaps, adjust rarity and stacks, preview Mortar damage and clear incompatible upgrades when switching Ultimates.

- **Desktop + In-game** — Distinguish known modifiers, incomplete data and confirmed unmodified runs in Run History. Explain doubled starting health without scaling recorded HP again.

- **Desktop** — Review builds with hero portraits, talent icons and magical object stacks.
- **Desktop** — Create, edit, favorite and share plans in Builds. Extract goals from local, paired and downloaded runs or import a compatible Ravenswatch build from Social or Downloads.
- **Desktop + In-game** — Set a local target for each hero to guide verified talent and magical object offers. Completed stacks stop receiving priority.
- **Desktop** — Show stacked effects for all 30 collectible objects and distinguish active bonuses from missing copies.
- **In-game** — Mark confirmed corpse gambles with a die alongside the potential reward and risk, even without game textures.
- **Desktop** — Review distance along recorded trails, first sightings, activated teleporters, the nearest undimmed pin and hidden map pins. Compare observed ally damage gains and low health within the current party.
- **In-game** — Sample moving heroes twice a second and keep stationary positions fresh during long stops.

### Changed

- **Desktop** — Align ability icons, stats and values in compact Effects rows. Show in-game melody icons when available and keep symbols as a fallback. Remove manual reward, stat and healing orb inputs from Run assumptions.

- **Installer** — Check every plugin package for the retired Build Maker endpoint and URL import prompts. Previously saved plans still work offline.

- **Desktop** — Keep the Mortar damage total in Effects and remove the duplicate summary from magical object grids.
- **Desktop** — Show the active controller or keyboard glyph inside each build adjustment button.
- **Desktop** — Keep build editor descriptions below the grid and use one set of rarity and quantity controls for the highlighted slot. Controller and keyboard shortcuts remain available.
- **Desktop** — Match Run History magical objects to the rarity-colored diamonds in Builds. Keep square talent frames and compact stack counts.
- **Desktop** — Open Builds one tab after Run History. Saved Games follows Builds in the header and keyboard and controller navigation.

- **Desktop + In-game** — Keep recording and HUD stats when only executable resources or build metadata change. Pause advice and automatic backups until verified. A changed native layout still pauses live features.

- **Desktop** — Show the Ravenswatch companion icon beside the title in the repository guide.

### Fixed

- **Desktop** — Show recorded HP in shared co-op stats and summaries even when health is fractional. Round positive fractions up so a living hero never appears down.

- **Desktop + In-game** — Budget for the same lowest-cost target copy on the map and at the Magic Mirror. Skip disputed stacks after trades and recalculate after each purchase.

- **Desktop + In-game** — Show Elaine’s estimated HP cost. Match payments to rewards for Elaine, Victor and the King’s Man in run history, and identify the talents Finn upgraded for shards.

- **Desktop** — Preserve uncertain inventory after trades and removals when sharing runs. Keep stale pickup totals out of builds extracted from downloaded replays.

- **Desktop** — Restore replay map suggestions for fountains, Dream Crystals and Mirror Rooms when the game records decimal HP and shard balances.

- **In-game** — Keep the Hungry Grass revival reminder when a teammate also falls. Clear stale reminders after a recording gap or party change.

- **Desktop + In-game** — Keep stale and partial rewards hidden during a paid reroll, even when the Star balance or talent count briefly disappears.

- **Desktop** — Show recorded difficulty and known modifiers in shared replays and reports. Keep the partial recording warning when sharing a run recorded after a game update.

- **Desktop** — Restore the compact difficulty tooltip when a run has no recorded modifiers.
- **Desktop** — Keep picker shortcuts readable, preview pending choices in their slots and open Builds on the first saved plan or the hero gallery.

- **In-game** — Withhold price estimates when the current price multiplier is missing, invalid or changes during sampling. Keep the remaining observed modifiers available.

- **Desktop** — Keep map trails and revivals attached to the same teammate when party rows reorder. Skip ambiguous or replaced seats and include the fourth seat.

- **Desktop** — Keep removed items out of recovered builds when cumulative grants reappear after an inventory snapshot or a co-op recording loses the current item list.

- **Desktop + In-game** — Warn when an unfamiliar talent or object makes a menu unsafe to rank. Keep health and combat recording active, recover automatically on recognized choices and resolve Aladdin’s Aerial Catch separately from Carmilla’s Life Essence.

- **In-game** — Keep unidentified camp trades neutral, distinguish Cowherd’s one-Star option and show the cost alongside low-health advice for Hua and Elaine.

- **Desktop** — Keep co-op analysis tied to the same player when teammates change display order. Include the fourth slot, ignore duplicate bindings and reset player focus across recording boundaries.

- **Desktop** — Cancelling build edits returns focus to the original library row. Backing out of an icon picker keeps the draft intact and restores slot focus.

- **Desktop** — Stop replay and extracted builds from restoring removed objects from cumulative pickup counts. Keep Legendary and Cursed objects at one copy across additional grants and resumed chapters.

- **In-game** — Prompt players to check unverified reroll costs before spending Stars. Keep the fallback talent visible and suppress late reroll prompts on cached offers.

- **Desktop + In-game** — Reject duplicate Legendary and Cursed stacks in build goals. Pause reward suggestions when an offer still shows an owned unique object, including Hungry Grass after revival.

- **In-game** — Favor a spare parry over Defense cooldown reduction for Sun Wukong. Successful blocks reset Empty Palm, while Moonstone and collection bonuses still count.

- **CLI** — Match Run History when identifying legacy Avalon victories and saved checkpoints in regression reports.
- **Desktop** — Keep recorded talent rarities when extracting builds from local, paired and downloaded runs.

- **In-game** — Frame magical objects such as Goldilocks’ Porridge in their original diamond shape above the rarity label.
- **CLI** — Count confirmed inventory picks in regression totals and list choices that differed from advice.
- **Desktop** — Keep stationary local map trails connected across menu pauses when the chapter clock confirms continuity.
- **Desktop + In-game** — Recognize solo Adventure victories when the last hit also levels up the hero, including previously recorded runs with matching evidence.

## [0.7.0] - 2026-12-30

Revisit a run chapter by chapter, follow your team on the map and share a replay or just the build with a friend. The new controller layout puts Social, Analysis and help within reach on Steam Deck.

### Added

- **Desktop** — Compare health, shards and damage in Analysis. Scrub to a moment to inspect the build you had then. [#62](https://github.com/buddy-kit/mod-ravenswatch/pull/62)
- **Desktop** — Follow recorded routes, ally trails, downs and landmarks on chapter maps. Older runs without position data still show their timeline. [#65](https://github.com/buddy-kit/mod-ravenswatch/pull/65)
- **Desktop** — Share a read-only replay or send a build without its recording. Inspect talents, item stacks and the final build in chat. Jump back to a matching replay if it was shared there. [#84](https://github.com/buddy-kit/mod-ravenswatch/pull/84) [#90](https://github.com/buddy-kit/mod-ravenswatch/pull/90)
- **Desktop** — Pair your own devices in Social to manage settings and share favorites. Friend requests do not grant device access.
- **Desktop** — **Update all paired devices before lowering a run limit.** Applying a changed limit or archiving a run can permanently delete older unstarred runs and their paired copies. Cleanup waits for every paired device to sync favorites. [#83](https://github.com/buddy-kit/mod-ravenswatch/pull/83)
- **In-game** — Record validated ally positions even when your hero stands still. Keep tracking interactive objects in crowded chapters.
- **CLI** — Inspect chapter layouts, unknown landmarks and shard changes around Thieves’ Rooms in replay diagnostics.

### Changed

- **Desktop** — Open Social with Options, Menu or +. Use bumpers to switch sections, triggers for tabs or the device picker, and R3 for help. [#81](https://github.com/buddy-kit/mod-ravenswatch/pull/81)
- **Desktop** — Identify co-op runs by party size below the hero portrait. Jump from a confirmed revival to the original down in the Chronicle. [#66](https://github.com/buddy-kit/mod-ravenswatch/pull/66) [#89](https://github.com/buddy-kit/mod-ravenswatch/pull/89)
- **Desktop** — Configure automatic backups in game settings and see which pending changes require a game restart. Preview versions are now in Plugin Manager.
- **Installer** — Bundle Buddy 0.4.0 with shared Grimoire artwork. Preserve custom Steam artwork and existing game shortcuts. [#93](https://github.com/buddy-kit/mod-ravenswatch/pull/93)

### Fixed

- **Desktop** — Keep controller input working after returning from Social on Mac and when reopening Networking. [#76](https://github.com/buddy-kit/mod-ravenswatch/pull/76)
- **Desktop** — Bookmark the exact Chronicle event even when several choices share a timestamp. [#61](https://github.com/buddy-kit/mod-ravenswatch/pull/61)
- **Desktop + In-game** — Recognize the Roc cave and match names for live and recorded landmarks, including wells and mirror rooms.

[Full comparison](https://github.com/buddy-kit/mod-ravenswatch/compare/v0.6.0...v0.7.0)

## [0.6.0] - 2026-12-28

Install Ravenswatch Buddy in one step, follow a live run from another device and bookmark the moments worth revisiting. Build recommendations run on your device and work offline.

### Added

- **Installer** — Download a Windows setup, SteamOS desktop installer or Mac disk image with Buddy 0.3.0 included. Existing Buddy users can still install or update through Your games. ([#54](https://github.com/buddy-kit/mod-ravenswatch/pull/54))
- **Desktop + In-game** — Choose background sync, sync while Buddy is open or local recording only. Changing modes preserves your pairings. ([#45](https://github.com/buddy-kit/mod-ravenswatch/pull/45))
- **Desktop** — See which devices are online and switch libraries in the header. Connections shows each device’s hardware, OS and permissions. ([#43](https://github.com/buddy-kit/mod-ravenswatch/pull/43), [#46](https://github.com/buddy-kit/mod-ravenswatch/pull/46))
- **Desktop** — Share live co-op stats or a selected replay summary with a friend and compare damage. Sharing is opt-in. Friends have no access to your private recordings, saves or settings. ([#38](https://github.com/buddy-kit/mod-ravenswatch/pull/38), [#41](https://github.com/buddy-kit/mod-ravenswatch/pull/41))
- **Desktop + In-game** — Bookmark with Mark, M or a configured SteamOS screenshot. Add notes in the Chronicle and sync them between your devices. Stick-click bookmarking is disabled. ([#42](https://github.com/buddy-kit/mod-ravenswatch/pull/42), [#54](https://github.com/buddy-kit/mod-ravenswatch/pull/54))
- **Desktop** — Review likely shard thefts as a group with hit count and duration. ([#39](https://github.com/buddy-kit/mod-ravenswatch/pull/39))
- **CLI** — Inspect experimental map markers and local hero positions in new recordings. A marker change alone cannot confirm a visit or a cleared room. ([#49](https://github.com/buddy-kit/mod-ravenswatch/pull/49), [#52](https://github.com/buddy-kit/mod-ravenswatch/pull/52))

### Changed

- **Desktop** — Manage versions and track downloads in Buddy’s game manager. The footer now matches Ravenswatch. ([#50](https://github.com/buddy-kit/mod-ravenswatch/pull/50), [#54](https://github.com/buddy-kit/mod-ravenswatch/pull/54))
- **Desktop** — Manage Save & Quit backups and remote edits under Connections → Device details. Restore on the original device. Restoring replaces the entire profile, including ranks and unlocks. ([#44](https://github.com/buddy-kit/mod-ravenswatch/pull/44))
- **Installer** — Choose networking during SteamOS setup. Adding Buddy to Steam includes artwork and preserves custom images. Keep the stable launcher when switching versions. ([#47](https://github.com/buddy-kit/mod-ravenswatch/pull/47))
- **In-game** — New SteamOS and Linux installations prefer the bundled Vulkan overlay. Existing preferences stay intact. Skip the extra screenshot copy when Steam already captured Buddy. ([#51](https://github.com/buddy-kit/mod-ravenswatch/pull/51))

### Fixed

- **Desktop** — Recover missing artwork from paired devices, reuse cached icons across devices and restore Mac app icon margins. ([#48](https://github.com/buddy-kit/mod-ravenswatch/pull/48), [#46](https://github.com/buddy-kit/mod-ravenswatch/pull/46))
- **In-game** — Keep Sandman prices and balances together and show the full damage and cooldown tradeoff. Center short hints even when system fonts are missing. ([#40](https://github.com/buddy-kit/mod-ravenswatch/pull/40), [#37](https://github.com/buddy-kit/mod-ravenswatch/pull/37))

[Full comparison](https://github.com/buddy-kit/mod-ravenswatch/compare/v0.5.1...v0.6.0)

## [0.5.1] - 2026-12-27

Reroll suggestions now stay hidden until replacement choices arrive. SteamOS players can switch plugin versions without changing Steam launch options after updating the combined launcher.

### Added

- **CLI** — Distinguish Gold, Combat, Cursed and Mirror room reveals in recordings with map marker events. [#33](https://github.com/buddy-kit/mod-ravenswatch/pull/33)

### Fixed

- **In-game** — Keep old choices hidden when the Star balance disappears or briefly reverts during a reroll. [#33](https://github.com/buddy-kit/mod-ravenswatch/pull/33)
- **Desktop** — Distinguish similarly named devices on narrow screens and keep one selection when switching between mouse and controller. [#32](https://github.com/buddy-kit/mod-ravenswatch/pull/32)
- **CLI** — Include paired devices in default replay audits. [#31](https://github.com/buddy-kit/mod-ravenswatch/pull/31)
- **Installer** — The updated SteamOS launcher follows plugin upgrades and rollbacks. Steam still opens the game if the plugin is missing. **Older version-specific launchers need a one-time combined installer update.** Installing the plugin ZIP alone does not replace the launcher. [#30](https://github.com/buddy-kit/mod-ravenswatch/pull/30)

[Full comparison](https://github.com/buddy-kit/mod-ravenswatch/compare/v0.5.0...v0.5.1)

## [0.5.0] - 2026-12-27

Ravenswatch runs inside Buddy 0.2.0. Follow live runs from another device, revisit saved chapters and switch games in one window.

### Added

- **Desktop** — Pair two devices with a five-minute code and approve the request on the other device. Reuse trusted devices with separate permissions for each game. [#18](https://github.com/buddy-kit/mod-ravenswatch/pull/18) [#21](https://github.com/buddy-kit/mod-ravenswatch/pull/21)
- **Desktop** — Follow live recordings and saved chapter summaries both ways. Upgrade older connections with **Pair both ways** on both devices. Full save profiles and restoration stay on the original device. [#10](https://github.com/buddy-kit/mod-ravenswatch/pull/10)
- **Desktop** — Choose a device or join chapters across devices in **All Devices**. New transfers use Buddy networking. Existing offline caches remain readable. [#19](https://github.com/buddy-kit/mod-ravenswatch/pull/19)
- **Desktop** — Enable remote Bridge edits on the gaming device, then apply settings from a paired viewer. [#14](https://github.com/buddy-kit/mod-ravenswatch/pull/14)
- **Desktop + In-game** — Adjust overlay size and opacity or reset its position. SteamOS offers Vulkan alongside the default native overlay. [#26](https://github.com/buddy-kit/mod-ravenswatch/pull/26)

### Changed

- **Installer** — Install through Buddy’s game catalog. Keep your game launcher. Plugin archives alone do not configure launch options. The separate SteamOS setup uses ~/Applications/buddy and can keep Steam open. [#5](https://github.com/buddy-kit/mod-ravenswatch/pull/5) [#23](https://github.com/buddy-kit/mod-ravenswatch/pull/23)
- **Desktop** — Buddy opens the last game directly. The window icon and game picker follow Ravenswatch’s theme. [#22](https://github.com/buddy-kit/mod-ravenswatch/pull/22) [#28](https://github.com/buddy-kit/mod-ravenswatch/pull/28)
- **Desktop** — Switch pages with triggers and settings tabs or devices with bumpers. Gaming Mode opens fullscreen. [#9](https://github.com/buddy-kit/mod-ravenswatch/pull/9)
- **Desktop + In-game** — Solo Save & Quit backups default to on for new installs. Existing opt-outs and limits remain intact. Keep 10, 50 or 100 runs and 5, 10 or 20 saves, or leave both unlimited. Restoring replaces the whole profile, including permanent progression. [#25](https://github.com/buddy-kit/mod-ravenswatch/pull/25)

### Fixed

- **In-game** — Clear the frozen startup message when Vulkan takes over. [#27](https://github.com/buddy-kit/mod-ravenswatch/pull/27)
- **Desktop** — Show restart reminders only for changed settings during play. [#27](https://github.com/buddy-kit/mod-ravenswatch/pull/27)

[Full comparison](https://github.com/buddy-kit/mod-ravenswatch/compare/ddb1f0f1ee5f151d3e5338ab3d0ef5d2a63fcd49...v0.5.0)

## [0.4.2] - 2026-12-26

Buddy follows your own choices more reliably in co-op. Run History now shows teammates’ health and distinguishes a hero getting back up from the party spending a feather.

### Added

- **Desktop + In-game** — Switch heroes in Run History to see recorded health when Buddy verifies the party. Ally damage requires a separate verified score. [#130](https://github.com/pegasd/mod-ravenswatch-buddy/pull/130)

### Fixed

- **Desktop** — Paired devices share their display names as soon as they connect. Local nicknames still take priority.

- **Desktop** — Mac Settings shows the selected gaming device’s overlay and backup preferences again. Remote edits need explicit permission in Connections on that device.

- **Desktop** — Connections shows Pending until the first verified exchange. Device names, status and actions line up on wider screens and stack on narrow ones.

- **Desktop** — Refresh short chapter recordings and pause data even when the file size and timestamp stay the same. This keeps resumed runs grouped correctly in All Devices.

- **Desktop** — Windows now directs players to the current launcher when another overlay is active. Removed obsolete setup instructions.

- **In-game** — Restore advice for co-op rewards, shops, rerolls and dialogues. Recheck cards as they load and keep local choices working when a teammate leaves. [#131](https://github.com/pegasd/mod-ravenswatch-buddy/pull/131) [#132](https://github.com/pegasd/mod-ravenswatch-buddy/pull/132) [#134](https://github.com/pegasd/mod-ravenswatch-buddy/pull/134)
- **Desktop + In-game** — Recognize more co-op defeats in existing recordings. Name heroes entering Death’s Door or reviving when their health confirms it, and track shared feather use separately. [#132](https://github.com/pegasd/mod-ravenswatch-buddy/pull/132) [#133](https://github.com/pegasd/mod-ravenswatch-buddy/pull/133) [#134](https://github.com/pegasd/mod-ravenswatch-buddy/pull/134)
- **Desktop + CLI** — Recover verified purchases, talent upgrades and corpse rewards after pauses. Keep unconfirmed starting choices out of the timeline. [#132](https://github.com/pegasd/mod-ravenswatch-buddy/pull/132) [#133](https://github.com/pegasd/mod-ravenswatch-buddy/pull/133)
- **In-game** — Apply Dreamcatcher discounts to Lise, Afiong, Fedelma and Finn. Warn when a consumable would waste healing at full health. [#129](https://github.com/pegasd/mod-ravenswatch-buddy/pull/129) [#131](https://github.com/pegasd/mod-ravenswatch-buddy/pull/131)

[Full changelog](https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.4.1...v0.4.2)

## [0.4.1] - 2026-12-24

Buddy starts preparing the overlay while your chapter loads and checks for choices more often. Resuming a run after Save & Quit also keeps your history together when you collect Hourglass rewards right away.

### Changed

- **In-game** — Long hints wrap upward above the minimap. The speed bonus now reads “Attack speed”. [#122](https://github.com/pegasd/mod-ravenswatch-buddy/pull/122) [#123](https://github.com/pegasd/mod-ravenswatch-buddy/pull/123)

### Fixed

- **In-game** — Show the ready banner at the first main menu and clear it when loading begins. Dismiss the Hourglass reminder after opening rewards or 12 seconds, even with the chapter clock paused. [#123](https://github.com/pegasd/mod-ravenswatch-buddy/pull/123) [#126](https://github.com/pegasd/mod-ravenswatch-buddy/pull/126)
- **In-game** — Keep resumed solo chapters linked when early Hourglass rewards change your level or shard count. Skip the reminder if you already collected the shards. [#125](https://github.com/pegasd/mod-ravenswatch-buddy/pull/125)
- **In-game** — Check for menus between regular updates, recheck offers on return visits and apply Dreamcatcher discounts to Arjan’s duplication price. [#122](https://github.com/pegasd/mod-ravenswatch-buddy/pull/122) [#124](https://github.com/pegasd/mod-ravenswatch-buddy/pull/124) [#127](https://github.com/pegasd/mod-ravenswatch-buddy/pull/127)
- **In-game** — On SteamOS and Linux, Auto now finds Steam’s enabled PNG folder when Buddy has no folder set and the location is unambiguous. Steam keeps the originals. [#127](https://github.com/pegasd/mod-ravenswatch-buddy/pull/127)

[Full changelog](https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.4.0...v0.4.1)

## [0.4.0] - 2026-12-24

Buddy now runs alongside Ravenswatch without a mod manager. Start the game, get suggestions during your run and follow along from another computer. The gaming device records even when Desktop Buddy is closed.

### Added

- **Desktop + In-game** — Standalone Bridge reads your build, modifiers, game clock and damage from the running game. It requires a clean installation of **Ravenswatch 1.06.02.03.27532**. [#100](https://github.com/pegasd/mod-ravenswatch-buddy/pull/100)
- **Desktop** — Configure the overlay, optional solo backups, retention and Linux screenshot copies with a controller, keyboard or mouse. Apply settings to one device locally or over SSH, then restart the game. [#107](https://github.com/pegasd/mod-ravenswatch-buddy/pull/107)
- **Desktop + In-game** — Check Bridge status in Settings. On Windows you can also start recording an open game from there. [#110](https://github.com/pegasd/mod-ravenswatch-buddy/pull/110) [#116](https://github.com/pegasd/mod-ravenswatch-buddy/pull/116)
- **In-game** — Talent advice recognizes 39 more combinations across all 13 heroes and accounts for unlock ranks. [#120](https://github.com/pegasd/mod-ravenswatch-buddy/pull/120)
- **Desktop + In-game** — See more precise refugee trade costs, confirmed exchanges and boss fight times. The Chronicle records completed melodies without interrupting play. [#105](https://github.com/pegasd/mod-ravenswatch-buddy/pull/105) [#118](https://github.com/pegasd/mod-ravenswatch-buddy/pull/118)

### Changed

- **Installer** — On SteamOS, open the self-contained `.desktop` installer. With Steam closed it can fill empty launch options. When upgrading, disable the old collector and replace its launch command using the setup instructions. Custom commands stay untouched. [#101](https://github.com/pegasd/mod-ravenswatch-buddy/pull/101) [#109](https://github.com/pegasd/mod-ravenswatch-buddy/pull/109)
- **Installer** — Windows Setup installs the viewer and Bridge by default. Start **Ravenswatch with Buddy** from the Start menu. Windows support is experimental and the portable ZIP has been retired. [#109](https://github.com/pegasd/mod-ravenswatch-buddy/pull/109)
- **Desktop + In-game** — Unsupported game updates pause recording, the overlay and automatic backups. You can still play. Buddy checks again at the next launch. [#108](https://github.com/pegasd/mod-ravenswatch-buddy/pull/108)
- **Desktop + In-game** — Co-op talent advice checks who owns the menu. Teammate details and end-of-run detection can still be incomplete. [#119](https://github.com/pegasd/mod-ravenswatch-buddy/pull/119)

### Fixed

- **In-game** — The overlay follows Steam’s display in Game Mode. Choice suggestions update faster and stale cards clear after spending a Star. [#114](https://github.com/pegasd/mod-ravenswatch-buddy/pull/114) [#119](https://github.com/pegasd/mod-ravenswatch-buddy/pull/119)
- **In-game** — Sandman suggestions account for confirmed free Dreamcatcher purchases and return to discounted prices afterward. [#111](https://github.com/pegasd/mod-ravenswatch-buddy/pull/111)
- **Desktop** — Matching chapters stay together across Save & Quit, while restored saves start separate runs. Improved solo victory detection and damage tracking across transformations. [#102](https://github.com/pegasd/mod-ravenswatch-buddy/pull/102) [#112](https://github.com/pegasd/mod-ravenswatch-buddy/pull/112) [#113](https://github.com/pegasd/mod-ravenswatch-buddy/pull/113)
- **Desktop** — Verified ally artwork stays visible at results, and the Chronicle identifies a teammate’s downs and revivals when the evidence is clear. [#117](https://github.com/pegasd/mod-ravenswatch-buddy/pull/117)

[Full changelog](https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.3.0...v0.4.0)

## [0.3.0] - 2026-12-23

Private co-op comes to Buddy. Open the map to see how much damage your teammates dealt this chapter, then review the fight from your recording in Run History. We tested a SteamOS host with a Windows teammate. Windows co-op still needs a live test with the release installer.

### Added

- **In-game** — See observed ally damage on the map and party Death’s Door alerts during combat. Each player who wants a recording launches Buddy locally. [#74](https://github.com/pegasd/mod-ravenswatch-buddy/pull/74)
- **Desktop** — Switch players in Run History with **P** or the controller’s View, Share or − button. Ally totals can miss hits. The build and Chronicle follow your own hero. [#76](https://github.com/pegasd/mod-ravenswatch-buddy/pull/76)
- **CLI** — Compare observations with `ravenswatch-buddy party <recording>`. **Keep raw and synced recordings private.** They can contain lobby display names, including those of teammates without Buddy. The report omits names and account IDs. [#74](https://github.com/pegasd/mod-ravenswatch-buddy/pull/74)
- **In-game** — After an early boss victory, look for a blue Hourglass of Dreams reminder near Sandman. Reroll advice also stands out in blue. [#83](https://github.com/pegasd/mod-ravenswatch-buddy/pull/83) [#87](https://github.com/pegasd/mod-ravenswatch-buddy/pull/87)

### Changed

- **Desktop + In-game** — **Close the game and viewer before upgrading.** Buddy moves managed data into [native per-user folders](https://github.com/pegasd/mod-ravenswatch-buddy/blob/v0.3.0/README.md#where-buddy-stores-your-data) and verifies copies before removing originals. Allow space for a second copy. Portable Windows data stays beside the app. [#92](https://github.com/pegasd/mod-ravenswatch-buddy/pull/92)
- **Desktop** — Find devices and settings in the header and shortcuts under **?**. View difficulty and modifiers together. Stepping through offers keeps your build in place. [#73](https://github.com/pegasd/mod-ravenswatch-buddy/pull/73) [#89](https://github.com/pegasd/mod-ravenswatch-buddy/pull/89)
- **Desktop** — Remote libraries share artwork. Forgetting a device removes its local cache. Large transfers have limits, and partial refreshes leave other devices accessible. [#64](https://github.com/pegasd/mod-ravenswatch-buddy/pull/64) [#72](https://github.com/pegasd/mod-ravenswatch-buddy/pull/72)
- **Desktop + In-game** — Suggestions weigh talent rarity, specific combinations, health and feather reserves. Co-op spending and picks require clearer evidence before Buddy credits them to you. [#68](https://github.com/pegasd/mod-ravenswatch-buddy/pull/68) [#76](https://github.com/pegasd/mod-ravenswatch-buddy/pull/76)
- **Installer** — On Windows, select both components and use **Ravenswatch with Buddy** to play and record. The portable ZIP is viewer-only. Windows uses standard telemetry, so some randomized choices and shop advice may be missing. Linux enhanced telemetry grants native access to every loaded mod. Enable it only with trusted mods. [#95](https://github.com/pegasd/mod-ravenswatch-buddy/pull/95)

### Fixed

- **Desktop + In-game** — Keep more solo runs together across chapter loads, resumed levels and the epilogue. Recover item stacks and talent order without counting restored pickups twice. [#77](https://github.com/pegasd/mod-ravenswatch-buddy/pull/77) [#84](https://github.com/pegasd/mod-ravenswatch-buddy/pull/84) [#86](https://github.com/pegasd/mod-ravenswatch-buddy/pull/86) [#91](https://github.com/pegasd/mod-ravenswatch-buddy/pull/91)
- **Desktop + In-game** — Handle later-level checkpoints and keep solo restore and backup logic out of co-op. **Backups are opt-in. Restoring on Linux replaces the entire profile, including permanent progression.** Buddy keeps a recovery copy. [#75](https://github.com/pegasd/mod-ravenswatch-buddy/pull/75) [#76](https://github.com/pegasd/mod-ravenswatch-buddy/pull/76) [#77](https://github.com/pegasd/mod-ravenswatch-buddy/pull/77)
- **Desktop + In-game** — Keep Wukong’s build through Transfiguration and recognize Scarlet’s Evisceration in choices and older recordings. [#85](https://github.com/pegasd/mod-ravenswatch-buddy/pull/85) [#93](https://github.com/pegasd/mod-ravenswatch-buddy/pull/93)
- **In-game** — Keep local ability icons when Gamescope changes resolution, show a lock before Ultimate unlocks and accept Steam captures with two extra scanlines. [#94](https://github.com/pegasd/mod-ravenswatch-buddy/pull/94) [#96](https://github.com/pegasd/mod-ravenswatch-buddy/pull/96)
- **Desktop** — Windows viewers open without a console, support XInput controllers and use the system OpenSSH client. [#62](https://github.com/pegasd/mod-ravenswatch-buddy/pull/62) [#63](https://github.com/pegasd/mod-ravenswatch-buddy/pull/63) [#95](https://github.com/pegasd/mod-ravenswatch-buddy/pull/95)

[Full comparison](https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.2.0...v0.3.0)

## [0.2.0] - 2026-12-20

Windows x64 support debuts in this release with an experimental installer and a portable desktop viewer. Run History can now follow a run across devices, and Buddy weighs your recent damage, modifiers and Dream Shards when recommending picks.

### Added

- **Desktop** — Run History shows Damage, Crit Chance and Crit Damage at the selected moment when recorded. The stat strip uses smaller text and wraps on narrow screens.
- **Desktop + In-game** — Run History shows difficulty and modifier badges beside each run when recorded. Hover over the badges or browse with the D-pad to see modifier effects.
- **Desktop** — A portable Windows x64 ZIP lets you browse runs and saves without installing Buddy. Move the folder to take your library, preferences and favorites with you.
- **Desktop + In-game** — At Sandman, Buddy compares confirmed unsold items against your Dream Shards. It shows the estimated price and remaining balance, or how much more to save. Run History shows the available stock and advice for supported recordings.
- **In-game** — Weigh Chapter of Dreams against your purchasing power and Aladdin’s Dream Wish cost. Golden Egg estimates use observed Sandman spending in the current chapter.
- **Installer** — Windows x64 Setup offers the desktop viewer, in-game overlay with automatic recording, or both. Choose the active mod manager profile and start **Ravenswatch with Buddy** from the Start menu.
- **Desktop** — **All Devices** (`all://`) combines local runs and cached SSH recordings, skipping duplicate copies. Search by device, hero or date. Open each server to refresh its recordings. Favorites in this view stay separate.
- **In-game** — Record damage taken, incoming hit counts, confirmed enemy kills by ability and the game's best hit. Discarded hits stay separate when the SDK reports them.
- **CLI** — `damage` shows these combat counters when available and includes the final hit from new recordings.
- **Desktop + In-game** — New recordings can link consecutive chapters across devices when the save fingerprints and run details match. This works with automatic backups off. Restoring a backup in Buddy starts a separate run.
- **CLI** — `history` identifies Magic Mirror purchases in existing recordings when the item grant, registration and shard balance agree.
- **Desktop** — Use the D-pad or left stick in Settings to switch libraries and select saved servers.
- **CLI** — `choices` shows when talent or item offers change in the same menu, including the Stars of Fate balance before and after. Experimental reroll costs appear separately.
- **Desktop** — Item tooltips now show combined effects for stacked Raven objects, Dreamcatcher, Dragon Hide, Goldilocks' Porridge, Green Armor, Moonstone and Ogre Blood.
- **In-game** — With advanced telemetry enabled, Buddy can record Sandman’s six item slots and sold flags. The `choices` command shows these experimental readings separately from shop pools.
- **In-game** — Record chapter reports, hero forms, down and feather-loss signals. Compatible loaders can also report hero-targeted modifiers and resource gains.
- **CLI** — `project` explains talent comparisons from a snapshot. `inspect --diagnostics` reports which optional SDK observers are available.
- **In-game** — Record links between reveal and interaction events, and track teleporter activations separately. Compatible SDKs can also report map and minimap marker changes. Unexplored locations stay off the overlay.
- **CLI** — `regression` checks recorded offers, rerolls, inventory and damage offline. Use `--summary` to count duplicate recordings once or `--strict` to treat warnings as failures.
- **CLI** — `regression --summary` counts recordings with specific telemetry, including observed Star changes, six shop slots, shield amounts and marker transitions.

### Changed

- **Desktop** — Run History shares identical player snapshots and loads changed recordings in parallel, with at most three readers.
- **Desktop + In-game** — Talent, object and Sandman advice now accounts for active run modifiers. Buddy weighs Dash triggers with Light Feet, extra charges with Hyperactive, and shorter runs when saving shards. Rain of Stars can prompt you to reroll only if the game shows it as free.
- **Desktop + In-game** — Scarlet’s starting advice and damage projections respect Eternal Sun and Solar Eclipse. Healing, fountain and melody tips account for unavailable recovery options.
- **In-game** — Enhanced telemetry samples the solo hero’s magical objects and possible stack counts for diagnostics. These readings do not change recommendations or saved inventories.
- **CLI** — `inspect --diagnostics` shows experimental inventory readings. `regression` compares them with confirmed stacks and reports missing or conflicting values separately.
- **Desktop + In-game** — Sandman advice weighs guaranteed Shaping copies, talent upgrade value and Dreamcatcher purchase order. Buddy can suggest saving a small shortfall for a stronger purchase and checks Inflation against observed prices.
- **Desktop + In-game** — For regular talent picks at levels 7–9, Buddy weighs your remaining Stars against stronger unlocked options. Reroll advice includes a fallback from the current offer and reserves Stars for later picks.
- **Desktop** — Buddy opens a little taller on larger displays to give the footer more padding.
- **Installer** — On a fresh interactive Windows installation, Setup preselects Desktop Buddy and the overlay when it detects the mod manager CLI. Otherwise it selects Desktop Buddy alone.
- **Installer** — Releases include a single `SHA256SUMS` file covering all four downloads.
- **In-game** — Talent recommendations across all 13 heroes now weigh rarity and recent enemy damage. When enough data is available, the overlay estimates how much a talent could increase total damage and explains when its effect applies.
- **In-game** — When comparing Ace of Spades, King of Clubs and Jack of Diamonds, Buddy accounts for copies already held and how much damage each ability deals.
- **Desktop** — A more compact handheld layout leaves room for damage, talents, magical objects and the Chronicle together.

### Fixed

- **CLI** — Ignore stale or inconsistent end counters when reporting damage.
- **Desktop** — Run History counts the last hit between the final sample and the result screen when the combat counters agree. Earlier frames and verified damage from previous chapters stay intact.
- **Desktop** — All Devices now uses available pause logs and matching checkpoint clocks so duplicate caches and resumed chapters show the same play time as individual libraries.
- **Desktop** — Small and high-DPI windows fit the controls and footer. Resizing the Chronicle keeps the selected event in view, and off-screen rows skip text and icon rendering.
- **Desktop** — Chronicle combines simultaneous revival signals, skips unchanged cards during menu refreshes and stops treating sold shop slots as fresh rolls. New menus and rerolls stay visible.
- **In-game** — Talent rolls can still be recognized when the SDK briefly switches away from the solo hero. Buddy retries partial roster reads and refreshes held rarities after upgrades that leave the talent count unchanged.
- **CLI** — Coverage distinguishes verified Sandman slots from the hidden pool before a purchase. History and coverage resolve numbered talent upgrades using the recorded solo hero.
- **Desktop + In-game** — Run History counts both copies of a solo locked-chest pick when the key, two-Star cost, cards and opening agree. A single hero in a multiplayer session no longer implies double loot.
- **Desktop + In-game** — Recognize Beowulf’s Explosive Fire under its in-game controller name.
- **Desktop** — Early process-wide recordings split separate attempts after a confirmed restart. Complete starter menus and the equipped pick can identify heroes with shared starting talents.
- **Desktop + In-game** — A lost solo hero binding no longer substitutes projectile balances for Stars or shards. Buddy uses independently checked scene counters when available and keeps Armor from the game’s stat report.
- **CLI** — Recognize the remaining refugee scenario names in recorded dialogue outcomes.
- **Desktop + In-game** — Shylock trades invalidate stale inventory totals. Run History discounts sold Raven objects when the payment and cooldown change agree. Camp hints no longer suggest unrelated talent resets.
- **In-game** — Keep counting solo item grants and registrations when the SDK temporarily follows a projectile instead of the hero.
- **Desktop** — Run History recovers missing solo items from confirmed picks and purchases, orders talents newest first when recorded, and skips redundant “Learned” entries when rebuilding a hero.
- **Desktop + In-game** — Pied Piper's projectiles no longer cause Buddy to lose his identity and ability icons mid-chapter in solo runs.
- **In-game** — The overlay keeps the last confirmed Ultimate icon during a player tracking gap and shows verified item offers in menu order with icons when it can't rank them.
- **Desktop** — Run History hides outdated item offers and advice after a paid reroll until the recording shows the replacement cards.
- **CLI** — `choices` marks stale item offers in older recordings as `awaiting_reroll`. The regression audit still reports the original mismatch.
- **CLI** — Choice reports and regression checks now use the same solo hero recovery as Run History. Missing player data no longer looks like a Star spend or produces advice from unverified balances.
- **Desktop + In-game** — Match resumed chapters consistently in Run History and All Devices, even if a save finishes writing late. Conflicting checkpoints, restored saves and ambiguous retries stay separate.
- **Desktop + In-game** — Keep the confirmed solo hero when the game loses track of the player mid-chapter. Run History retains the last verified build and applies confirmed picks. Missing balances stay blank and matching Save & Quit checkpoints can still link to the run.
- **Installer** — Windows can remove the application and shortcuts if the original game, mod manager profile or CLI is missing. Buddy asks before leaving the mod in place.
- **Desktop** — The Windows viewer loads game icons from the folder selected during overlay setup.
- **In-game** — Windows records observed offer replacements and Star changes without requiring the experimental reroll cost probe.
- **Desktop + In-game** — Show level 10 Ultimate upgrades in offer order when the game mixes named and numbered IDs. Pied Piper no longer shows regular Virtuoso targets during upgrade selection.
- **Desktop + In-game** — Read party size and shard price modifiers from the scene. Solo locked chests can qualify for double rewards again, and the Chronicle distinguishes a party member going down from a solo down. Record shield amounts alongside the original status.
- **Desktop + In-game** — Recognize known Transfiguration forms from hero templates while waiting for the talent list. Existing inventory checks still apply.
- **Desktop + In-game** — Sun Wukong's verified inventory now carries through recognized Transfiguration forms without logging the same items as new pickups.
- **In-game** — Keep inventory tracking active through incomplete opening samples and clear stale item identities when the pool reloads. New recordings separate grant calls, distinct objects, copies and registrations.
- **CLI** — `inventory` reports saved object types and quantities separately. It only lists registered power-ups when the object IDs agree with the save.
- **Desktop** — Restored missing talent descriptions for Pied Piper and Kintarō.
- **In-game** — Match interaction outcomes to a recent target even when the game sends local success to the hero. Discard conflicting or expired requests.
- **Desktop** — Prevented chapter labels from overlapping or extending past the timeline.
- **Desktop** — Corrected oversized text and missing build details in Steam Deck Game Mode when X11 applies display scaling.

## [0.1.0] - 2026-12-18

### Added

- **In-game** — SteamOS overlay with hero stats, damage shares, and recommendations for talents, magical objects and other rewards.
- **Installer** — SteamOS installer for the viewer, Steam shortcut, library artwork and optional in-game overlay.
- **Installer** — Mod Manager ZIP and automatic discovery of Steam libraries, including games on SD cards.
- **In-game** — In-game icons from the local installation and optional screenshot copies with Buddy visible.
- **Desktop + In-game** — Automatic run recording, compressed history, and a timeline for exploring builds and combat events.
- **Desktop** — Linux and macOS viewers with controller support, favorites, SSH libraries and offline browsing.
- **Installer** — Drag-to-install disk image for Apple silicon Macs.
- **Desktop + In-game** — Opt-in chapter backups, local whole-profile recovery, and separate retention settings for runs and saves.

[Unreleased]: https://github.com/buddy-kit/mod-ravenswatch/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/buddy-kit/mod-ravenswatch/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/buddy-kit/mod-ravenswatch/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/buddy-kit/mod-ravenswatch/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/buddy-kit/mod-ravenswatch/compare/ddb1f0f1ee5f151d3e5338ab3d0ef5d2a63fcd49...v0.5.0
[0.4.2]: https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/pegasd/mod-ravenswatch-buddy/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/pegasd/mod-ravenswatch-buddy/releases/tag/v0.1.0
