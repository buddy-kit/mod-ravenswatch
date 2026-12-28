# Windows x64

[Player instructions](../../README.md#install-on-windows-x64)

## Build and test

With the [native build prerequisites](../../README.md#build-from-source), run `bash package.sh --windows`. Setup uses `combined.iss`. The per-user Buddy installation and its Start menu shortcuts share the platform app ID. The build runs `buddy.exe --install-bundled` against a temporary data directory and verifies the active version and package digest. The old `tests/test-setup.ps1` covers the legacy standalone installer only.

### Live acceptance check

Use the Setup executable with a standard Windows account. Leave Steam launch options empty.

- [ ] From Start, launch **Ravenswatch with Buddy**. Confirm one game, one HUD and one recording. Launch the shortcut again and verify the original session continues.
- [ ] Close Desktop during play. Reopen it and confirm the same recording advances. Check that the selected PC shows recording status.
- [ ] Quit normally. Launch the game directly in Steam. In Desktop Settings select this PC, use the D-pad to reach **Start Buddy Bridge** and confirm with A. Check that the game stays open and the HUD appears. Earlier gameplay cannot be recovered.
- [ ] Check that controller focus skips the running Bridge action in both directions. Open and close Connections with the controller.
- [ ] With the game closed, use **Launch Ravenswatch** from Settings. Check that Steam starts the game with no additional terminal window.
- [ ] Move the game through Steam to another library, preferably a removable drive. Check the same shortcut again. Remove the drive only after closing the game and confirm that Buddy reports the missing installation without losing history.
- [ ] Upgrade an existing Buddy installation. Check the other games, paired devices and recordings. Confirm that uninstall preserves the library.
