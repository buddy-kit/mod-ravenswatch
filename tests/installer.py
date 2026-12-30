"""Exercise the unpacked SteamOS bundle without touching Steam or game data."""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest

PACKAGE = Path(sys.argv.pop(1)).resolve()
sys.path.insert(0, str(PACKAGE))
import buddy_art
import steam_art
import steam_live
import shutil
import launch_options
from unittest.mock import patch


def shortcut(exe, name="Ravenswatch Buddy", appid=3500000001):
    return (b"\x00shortcuts\0\x000\0\x02appid\0" + struct.pack("<I", appid)
            + b"\x01AppName\0" + name.encode() + b"\0\x01Exe\0\""
            + str(exe).encode() + b"\"\0\x00tags\0\x08\x08\x08")


def script(file, body):
    file.write_text("#!/bin/sh\nset -eu\n" + body)
    file.chmod(0o755)


class Setup(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        home = self.home = Path(temp.name) / "Test Player"
        data = home / ".local/share"
        self.network = data / "buddy/platform-v1/network-v1.json"
        self.app = home / "Applications/buddy"
        self.desktop = data / "applications/buddy.desktop"
        self.config = data / "Steam/userdata/42/config"
        self.config.mkdir(parents=True)
        self.game = home / "SD Card/steamapps/common/Ravenswatch"
        (self.game / "DarkTalesResources/_Cooking").mkdir(parents=True)
        (self.game / "Ravenswatch.exe").touch()
        (data / "Steam/steamapps").mkdir()
        (data / "Steam/steamapps/libraryfolders.vdf").write_text(
            f'"path" "{home}/SD Card"\n')
        self.bin = home / "bin"
        self.bin.mkdir()
        # Isolate tests from any system dialog installed on the test runner.
        script(self.bin / "zenity", "exit 2")
        self.env = dict(HOME=str(home), PATH=f"{self.bin}:{Path(sys.executable).parent}:/usr/bin:/bin",
                        LC_ALL="C.UTF-8")

    def command(self, *args, script="install.sh", success=True):
        result = subprocess.run([PACKAGE / script, *args], env=self.env, cwd=self.home,
                                text=True, capture_output=True, timeout=20)
        self.assertEqual(result.returncode == 0, success, result.stdout + result.stderr)
        return result.stdout + result.stderr

    def network_fixture(self):
        # Exercise the GUI handoff without starting a service on the test runner.
        package = self.home / "bundle"
        shutil.copytree(PACKAGE, package, ignore=shutil.ignore_patterns("buddy"))
        self.installer = package / "install.sh"
        script(package / "buddy", '''
test "$1" = --network-mode
echo "$2" >> "$HOME/modes"
''')
        script(self.bin / "systemctl", 'exit 0')
        script(self.bin / "kdialog", 'case "$*" in *--msgbox*) ;; *) exit 99;; esac')

    def test_network_picker(self):
        self.network_fixture()
        script(self.bin / "zenity", r'''
case "$*" in
    *--checklist*--ok-label=Continue*) echo desktop ;;
    *--radiolist*--ok-label=Install*) printf '%s\n' "$@" > "$HOME/options"; echo standalone ;;
    *) exit 99 ;;
esac
''')
        self.command(script=self.installer)
        options = (self.home / "options").read_text().splitlines()
        self.assertEqual(options.count("TRUE"), 1)
        self.assertEqual(options[options.index("TRUE") + 1], "standalone")
        self.assertIn("embedded", options)
        self.assertIn("disabled", options)
        self.assertEqual((self.home / "modes").read_text(), "standalone\n")

    def test_network_cancel_before_install(self):
        script(self.bin / "systemctl", 'exit 0')
        script(self.bin / "kdialog", "exit 99")
        script(self.bin / "zenity", '''
case "$*" in
    *--checklist*) echo desktop ;;
    *--radiolist*) exit 1 ;;
    *) exit 99 ;;
esac
''')
        self.command()
        self.assertFalse(self.app.exists())
        self.assertFalse(self.desktop.exists())
        self.assertFalse(self.network.exists())

    def test_no_user_service(self):
        self.network_fixture()
        script(self.bin / "systemctl", "exit 1")
        script(self.bin / "kdialog", '''
case "$*" in
    *--checklist*) echo desktop ;;
    *--radiolist*standalone*) exit 99 ;;
    *--radiolist*systemd*embedded*on*disabled*off*) echo embedded ;;
    *--msgbox*) ;;
    *) exit 99 ;;
esac
''')
        self.command(script=self.installer)
        self.assertEqual((self.home / "modes").read_text(), "embedded\n")

    def configured(self):
        self.network.parent.mkdir(parents=True, exist_ok=True)
        self.network.write_text('"disabled"')

    def test_checkbox_selection(self):
        self.configured()
        script(self.bin / "zenity", """
printf '%s\\n' "$@" > "$HOME/arguments"
echo 'desktop|overlay'
""")
        script(self.bin / "kdialog", """
case "$*" in
    *--checklist*) exit 99 ;;
    *) exit 0 ;;
esac
""")
        self.command()
        argv = (self.home / "arguments").read_text().splitlines()
        self.assertIn("--checklist", argv)
        self.assertIn("--ok-label=Install", argv)
        self.assertEqual(self.network.read_text(), '"disabled"')
        self.assertIn("--hide-column=2", argv)
        self.assertIn("--print-column=2", argv)
        self.assertEqual(argv.count("TRUE"), 3)
        self.assertNotIn("artwork", argv)
        state = json.loads((self.app / ".buddy-install.json").read_text())
        self.assertTrue(state["desktop"] and state["independent"])
        self.assertNotIn("steam", state)

    def test_checkbox_cancel_leaves_home_untouched(self):
        script(self.bin / "zenity", "exit 1")
        script(self.bin / "kdialog", "exit 99")
        self.command()
        self.assertFalse(self.app.exists())
        self.assertFalse(self.desktop.exists())

    def test_graphical_setup_and_upgrade(self):
        self.configured()
        script(self.bin / "kdialog", '''
case "$*" in
    *--checklist*) printf 'desktop\\nsteam\\n' ;;
    *--msgbox*) ;;
    *) exit 99 ;;
esac
''')
        vdf = self.config / "shortcuts.vdf"
        (self.home / "sample").write_bytes(shortcut(self.app / "viewer.sh"))
        script(self.bin / "steamos-add-to-steam", '''
test -f "$1"
echo request >> "$HOME/requests"
cp "$HOME/sample" "$HOME/.local/share/Steam/userdata/42/config/shortcuts.vdf"
''')
        self.command()
        cli = self.home / ".local/bin/ravenswatch-buddy"
        self.assertEqual(cli.readlink(), self.app / "ravenswatch-buddy")
        self.assertIn(str(self.app / "viewer.sh"), self.desktop.read_text())
        self.assertFalse((self.home / "commands").exists())
        self.assertTrue(os.access(self.app / "viewer.sh", os.X_OK))
        self.assertEqual(vdf.read_bytes(), (self.home / "sample").read_bytes())
        grid = self.config / "grid"
        self.assertEqual(sorted(p.name for p in grid.iterdir()),
                         ["3500000001.jpg", "3500000001_hero.jpg", "3500000001_icon.png",
                          "3500000001p.jpg"])
        custom = grid / "3500000001p.jpg"
        custom.write_bytes(b"custom")
        self.command("--desktop", "--steam")
        self.command("--desktop", "--steam", "--artwork")  # Legacy command.
        self.assertEqual((self.home / "requests").read_text(), "request\n")
        self.command("--yes", script="uninstall.sh")
        self.assertEqual(custom.read_bytes(), b"custom")
        self.assertEqual(list(grid.iterdir()), [custom])
        self.assertFalse(self.desktop.exists())
        self.assertTrue(vdf.exists())
        self.assertFalse(cli.is_symlink())

    def test_preserve_existing_command(self):
        cli = self.home / ".local/bin/ravenswatch-buddy"
        cli.parent.mkdir(parents=True)
        cli.write_text("custom")
        self.command("--desktop")
        self.command("--yes", script="uninstall.sh")
        self.assertEqual(cli.read_text(), "custom")

    def test_delayed_artwork(self):
        self.command("--desktop")
        (self.app / ".buddy-install.json").write_text(json.dumps({
            "desktop": True, "steam": str(self.config), "artwork": True}))
        (self.config / "shortcuts.vdf").write_bytes(shortcut(self.app / "viewer.sh"))
        self.command("--sync-artwork")
        import hashlib
        for source, suffix in buddy_art.ART.items():
            dest = self.config / f"grid/3500000001{suffix}"
            original = dest.read_bytes()
            dest.write_bytes(b"custom")
            steam_art.sync(self.config, self.app, self.desktop)
            self.assertEqual(dest.read_bytes(), b"custom")
            digest = hashlib.sha256(b"custom").hexdigest()
            with patch.dict(buddy_art.LEGACY, {source: {digest}}):
                steam_art.sync(self.config, self.app, self.desktop)
                self.assertEqual(dest.read_bytes(), original)
        (self.config / "shortcuts.vdf").write_bytes(b"\x00shortcuts\0")
        with self.assertRaises(ValueError):
            steam_art.find_id(self.config, self.app, self.desktop)

    def test_launcher_tracks_upgrade_rollback_and_missing_plugin(self):
        self.command("--desktop")
        base = self.home / ".local/share/buddy/platform-v1/plugins/ravenswatch"
        active = base / "active"
        old = active.read_text().strip()
        bridge = self.app / "ravenswatch-buddy"
        bridge.unlink()
        bridge.symlink_to(base / old / bridge.name)
        self.command("--desktop")
        for version in (old, "1.2.3-rc.1", old):
            directory = base / version
            directory.mkdir(exist_ok=True)
            script(directory / bridge.name, f'echo "{version}"\nprintf "%s\\n" "$@"')
            active.write_text(version + "\n")
            output = subprocess.check_output([self.home / ".local/bin/ravenswatch-buddy",
                                              "play", "--", "a b", "*"], env=self.env, text=True)
            self.assertEqual(output.splitlines(), [version, "play", "--", "a b", "*"])
        for bad in ("", "9.0.0", "1/../../outside"):
            active.write_text(bad)
            result = subprocess.run([bridge, "play", "--", "/bin/echo", "vanilla"], env=self.env,
                                    capture_output=True, text=True, check=True)
            self.assertEqual(result.stdout.strip(), "vanilla")
            self.assertIn("repair", result.stderr)

    def test_preserve_modified_launcher(self):
        self.command("--desktop")
        bridge = self.app / "ravenswatch-buddy"
        script(bridge, "echo custom")
        self.command("--desktop", success=False)
        self.assertIn("custom", bridge.read_text())

    def test_host_registration_and_removal(self):
        data = self.home / "Data"
        self.env["XDG_DATA_HOME"] = str(data)
        plugin = data / "buddy/platform-v1/plugins/ravenswatch"
        recording = data / "ravenswatch-buddy/library/recordings/run.jsonl"
        recording.parent.mkdir(parents=True)
        recording.write_text("test")
        for _ in range(2):
            self.command("--desktop")
            active = plugin / (plugin / "active").read_text().strip()
            self.assertFalse(active.is_symlink())
            self.assertIn("Buddy-managed", (self.app / "ravenswatch-buddy").read_text())
            self.assertTrue(os.access(self.app / "buddy", os.X_OK))
            self.assertIn("exec ./buddy", (self.app / "viewer.sh").read_text())
            self.assertTrue((active / "buddy-window.json").is_file())
            self.assertEqual((active / "buddy-icon.png").read_bytes(),
                             (PACKAGE / "buddy-icon.png").read_bytes())
            self.assertEqual((self.app / "artwork/icon.png").read_bytes(),
                             (PACKAGE / "artwork/icon.png").read_bytes())
            self.assertNotEqual((active / "buddy-icon.png").read_bytes(),
                                (self.app / "artwork/icon.png").read_bytes())
            for resource in ("buddy-theme.css", "buddy-heading.ttf"):
                self.assertEqual((active / resource).read_bytes(), (PACKAGE / resource).read_bytes())
            layer = json.loads((active / "vulkan/buddy.json").read_text())["layer"]
            self.assertEqual(layer["enable_environment"], {"BUDDY_VULKAN": "1"})
            self.assertTrue((active / "vulkan" / layer["library_path"]).is_file())
            manifest = json.loads((active / "manifest.json").read_text())
            self.assertEqual(manifest["version"], active.name)
            self.assertEqual(manifest["target"], "x86_64-unknown-linux-gnu")
            self.assertTrue(os.access(active / manifest["entrypoint"], os.X_OK))
        self.command("--yes", script=self.app / "uninstall.sh")
        self.assertFalse(active.exists())
        self.assertFalse((plugin / "active").exists())
        self.assertEqual(recording.read_text(), "test")

    def test_catalog_copy_keeps_ownership_and_pairings(self):
        self.command("--desktop")
        root = self.home / ".local/share/buddy/platform-v1"
        plugin = root / "plugins/ravenswatch"
        active = plugin / (plugin / "active").read_text().strip()
        receipt = json.loads((active / ".buddy-install.json").read_bytes())
        self.assertTrue(all((active / f).is_file() for f in receipt["files"]))
        (active / ".buddy-bundle").unlink()
        (root / "pairings.json").write_text("preserved")
        self.command("--desktop")
        self.assertFalse((active / ".buddy-bundle").exists())
        self.command("--yes", script=self.app / "uninstall.sh")
        self.assertTrue((active / "manifest.json").is_file())
        self.assertEqual((root / "pairings.json").read_text(), "preserved")

    def test_layer_install_rejects_linked_directory(self):
        self.command("--desktop")
        plugin = self.home / ".local/share/buddy/platform-v1/plugins/ravenswatch"
        active = plugin / (plugin / "active").read_text().strip()
        layer = active / "vulkan"
        layer.rename(active / "previous")
        external = self.home / "external"
        external.mkdir()
        (external / "buddy.json").write_text("unmanaged")
        layer.symlink_to(external, target_is_directory=True)
        self.command("--desktop", success=False)
        self.command("--yes", script=self.app / "uninstall.sh", success=False)
        self.assertEqual((external / "buddy.json").read_text(), "unmanaged")
        self.assertTrue((plugin / "active").is_file())

    def test_preserve_unmanaged_host(self):
        self.app.mkdir(parents=True)
        host = self.app / "buddy"
        host.write_bytes(b"existing")
        self.command("--desktop", success=False)
        self.assertEqual(host.read_bytes(), b"existing")

    def test_other_plugin_install_is_preserved(self):
        plugin = self.home / ".local/share/buddy/platform-v1/plugins/ravenswatch"
        plugin.mkdir(parents=True)
        (plugin / "active").write_text("1.2.3")
        self.command("--desktop", success=False)
        self.assertEqual((plugin / "active").read_text(), "1.2.3")
        self.assertFalse(self.app.exists())

    def test_independent(self):
        expected = f'"{self.app}/ravenswatch-buddy" play -- %command%'
        for _ in range(2):
            output = self.command("--desktop", "--independent")
            self.assertEqual(output.splitlines()[-1], expected)
        self.assertIn(f'Exec="{self.app}/viewer.sh"', self.desktop.read_text())
        self.assertTrue(os.access(self.app / "ravenswatch-buddy", os.X_OK))
        self.command("--independent", "--native", success=False)
        self.assertFalse((self.home / "commands").exists())
        self.assertFalse((self.game / "mods").exists())
        self.assertFalse((self.game / "winhttp.dll").exists())
        self.command("--sync-artwork", script=self.app / "install.sh")
        self.assertIn("launch options", self.command("--yes", script=self.app / "uninstall.sh"))

    def test_steam_options_are_scoped_and_reversible(self):
        command = f'"{self.app}/ravenswatch-buddy" play -- %command%'
        text = '"UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "1" { "LaunchOptions" "existing" } "2071280" {\r\n\t} } } } } }'
        path = self.config / "localconfig.vdf"
        path.write_bytes(text.encode())
        with patch.object(launch_options, "stopped", return_value=False), patch.object(
                steam_live, "configure", return_value=None) as live:
            self.assertFalse(launch_options.configure(self.config, command))
            live.assert_called_once_with("42", command, False)
            live.return_value = True
            self.assertTrue(launch_options.configure(self.config, command))
            self.assertEqual(path.read_bytes(),text.encode())
        with patch.object(launch_options, "stopped", return_value=True):
            self.assertTrue(launch_options.configure(self.config, command))
        changed = path.read_bytes().decode()
        self.assertIn(json.dumps(command),changed)
        self.assertIn('"LaunchOptions" "existing"',changed)
        self.assertEqual(changed.count('\r\n'),2)
        self.assertEqual(launch_options.edit(changed,command),changed)
        self.assertIsNone(launch_options.edit(changed,'different'))
        self.assertIsNone(launch_options.edit(changed[:-1],command))
        cleared = launch_options.edit(changed,command,remove=True)
        self.assertNotIn('play --',cleared)
        self.assertEqual(launch_options.edit(cleared,command), changed)

    @unittest.skipUnless(shutil.which("node"), "JavaScript runtime unavailable")
    def test_live_launch_options(self):
        subprocess.run(["node", "-e", "const configure = " + steam_live.SCRIPT + ";\n" + r"""
const assert = require("node:assert/strict");
global.window = {App: {m_CurrentUser: {strSteamID:"123"}}};
global.location = {origin:"https://steamloopback.host"};
async function run(initial, remove, expected, writes, account="123") {
    let calls = [], closed = false, callback;
    const report = value => queueMicrotask(() => callback({unAppID:2071280,strLaunchOptions:value}));
    global.SteamClient = {Apps:{
        RegisterForAppDetails(id, fn) {
            assert.equal(id,2071280);
            callback = fn;
            report(initial);
            return {unregister(){closed=true}};
        },
        SetAppLaunchOptions(id,value) {
            assert.equal(id,2071280);
            calls.push(value);
            report(value);
        }
    }};
    assert.equal(await configure([account,"buddy",remove]),expected);
    await Promise.resolve();
    assert.deepEqual(calls,writes);
    if (callback) assert.ok(closed);
}
(async()=>{
    await run("",false,true,["buddy"]);
    await run("buddy",false,true,[]);
    await run("custom",false,false,[]);
    await run("custom",true,false,[]);
    await run("buddy",true,true,[""]);
    await run("",false,false,[],"456");
    await run(undefined,false,false,[]);
})().catch(err=>{console.error(err);process.exitCode=1});
"""], check=True, timeout=6)

    def test_graphical_independent(self):
        self.configured()
        script(self.bin / "pgrep", "exit 0")
        script(self.bin / "ss", "exit 1")
        (self.config / "localconfig.vdf").write_text(
            '"UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "2071280" {\n} } } } } }')

        script(self.bin / "kdialog", r'''
case "$*" in
    *--checklist*) printf 'desktop\noverlay\n' ;;

    *"Steam is closed"*|*"Steam → Exit"*) exit 99 ;;
    *--msgbox*|*--yesno*) ;;
    *--inputbox*) ;;
    *) exit 99 ;;
esac
''')
        self.assertIn(f'"{self.app}/ravenswatch-buddy" play -- %command%', self.command())
        self.assertFalse((self.home / "commands").exists())


if __name__ == "__main__":
    unittest.main()
