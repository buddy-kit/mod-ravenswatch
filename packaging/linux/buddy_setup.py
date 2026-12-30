"""SteamOS user installation. No root privileges or third-party Python packages."""
import argparse
import contextlib
import fcntl
import hashlib
import shlex
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

SOURCE = Path(__file__).resolve().parent
sys.path.insert(0, str(SOURCE))
import buddy_art
import steam_art
import launch_options

NAME = steam_art.NAME
DATA = Path(os.environ.get("XDG_DATA_HOME", ""))
if not DATA.is_absolute():
    DATA = Path.home() / ".local/share"
CLI = Path.home() / ".local/bin/ravenswatch-buddy"
APP = Path.home() / "Applications/buddy"
ENTRY = DATA / "applications/buddy.desktop"
STATE = APP / ".buddy-install.json"
PENDING = APP / ".steam-requested"
NETWORK = DATA / "buddy/platform-v1/network-v1.json"
PLUGIN = DATA / "buddy/platform-v1/plugins/ravenswatch"
GAME_FILES = ("manifest.json", "buddy-window.json", "buddy-notifications.json", "buddy-share.json", "buddy-icon.png", "buddy-theme.css", "buddy-heading.ttf", "ravenswatch-buddy",
              "vulkan/buddy.json", "vulkan/libdk2b_vulkan_layer.so", "README.md", "CHANGELOG.md",
              "licenses/LICENSE-Tabler.txt", "licenses/ThirdPartyNotices.txt", "licenses/VulkanNotices.txt",
              "licenses/GermaniaOne-OFL.txt", ".buddy-install.json")
FILES = (
    "buddy", "licenses/HostNotices.txt", "licenses/VulkanNotices.txt", "viewer.sh", "steam.sh",
    "install.sh", "uninstall.sh", "buddy_setup.py", "steam_art.py", "buddy_art.py", "launch_options.py", "steam_live.py",
    "README.md", "CHANGELOG.md", "licenses/ThirdPartyNotices.txt", "licenses/GermaniaOne-OFL.txt",
    *("artwork/" + name for name in buddy_art.ART),
)


def dialog(*args):
    result = subprocess.run(["kdialog", "--title", NAME, *args], text=True, stdout=subprocess.PIPE)
    if result.returncode == 1:
        raise SystemExit(0)
    result.check_returncode()
    return result.stdout.strip()


def select(paths, prompt, gui):
    if len(paths) == 1:
        return paths[0]
    if not paths or not gui:
        raise ValueError(prompt)
    options = [item for p in paths for item in (str(p), str(p))]
    return Path(dialog("--menu", prompt, *options))


def write(path, content, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        staged = Path(tmp) / path.name
        staged.write_bytes(content)
        staged.chmod(mode)
        staged.replace(path)


def save(state):
    write(STATE, json.dumps(state, indent=2).encode(), 0o600)


def desktop():
    return (f"[Desktop Entry]\nType=Application\nName={NAME}\n"
            f'Exec="{APP}/viewer.sh"\nIcon={APP}/artwork/icon.png\n'
            "Terminal=false\nCategories=Game;\n").encode()


def install_files(managed):
    if not managed and any((APP / name).exists() for name in FILES):
        raise ValueError(f"Setup would overwrite files in {APP}. Move them aside before setup.")
    for name in FILES + GAME_FILES:
        if not (SOURCE / name).is_file():
            raise ValueError(f"Missing package file {name}. Extract the whole Linux archive.")
    for name in FILES:
        if (APP / name).parent.is_symlink():
            raise ValueError(f"Unexpected linked installation directory for {name}.")
        executable = name.endswith(".sh") or name == "buddy"
        write(APP / name, (SOURCE / name).read_bytes(), 0o755 if executable else 0o644)


def plugin_dir(version):
    if not isinstance(version, str) or not version or Path(version).name != version or version in (".", ".."):
        raise ValueError("Invalid plugin version.")
    return PLUGIN / version


def unregister(version):
    if not version:
        return
    link = plugin_dir(version)
    if link.is_symlink() or not link.is_dir() or not (link / ".buddy-bundle").is_file():
        return
    if any((link / folder).is_symlink() for folder in ("vulkan", "licenses")):
        raise ValueError("Unexpected linked plugin directory.")
    active = PLUGIN / "active"
    if active.is_file() and not active.is_symlink() and active.read_text().strip() == version:
        active.unlink()
    for name in (*GAME_FILES, ".buddy-bundle"):
        (link / name).unlink(missing_ok=True)
    for folder in (link / "vulkan", link / "licenses", link, PLUGIN):
        with contextlib.suppress(OSError):
            folder.rmdir()


def launcher():
    root = shlex.quote(str(PLUGIN))
    return f"""#!/bin/sh
# Buddy-managed Ravenswatch launcher
set -eu
root={root}
version= invalid=
if [ -f "$root/active" ] && [ ! -L "$root/active" ]; then
    version=$(cat "$root/active") || version=
fi
case "$version" in
    ''|[!0-9]*|*[!0-9a-zA-Z.+_-]*) invalid=yes ;;
esac
dir="$root/$version"
exe="$dir/ravenswatch-buddy"
if [ -z "$invalid" ] && [ ! -L "$dir" ] && [ ! -L "$exe" ] && [ -f "$exe" ] && [ -x "$exe" ]; then
    exec "$exe" "$@"
fi
echo 'Ravenswatch plugin unavailable. Open Manage games in Buddy to repair it.' >&2
if [ "$#" -gt 2 ] && [ "$1" = play ] && [ "$2" = -- ]; then
    shift 2
    exec "$@"
fi
exit 1
""".encode()


def owns_launcher(bridge, state):
    if not state.get("plugin"):
        return False
    if bridge.is_symlink():
        return bridge.readlink() == plugin_dir(state["plugin"]) / bridge.name
    return (bridge.is_file() and state.get("launcher_sha256") and
            hashlib.sha256(bridge.read_bytes()).hexdigest() == state["launcher_sha256"])


def write_launcher(bridge, state):
    content = launcher()
    write(bridge, content, 0o755)
    state["launcher_sha256"] = hashlib.sha256(content).hexdigest()


def catalog_copy(link):
    receipt = link / ".buddy-install.json"
    return (not link.is_symlink() and not receipt.is_symlink() and receipt.is_file()
            and not (link / ".buddy-bundle").exists()
            and json.loads(receipt.read_bytes()) == json.loads((SOURCE / ".buddy-install.json").read_bytes())
            and all((link / name).is_file() and not (link / name).is_symlink() for name in GAME_FILES))


def install_plugin(state):
    version = json.loads((SOURCE / "manifest.json").read_text())["version"]
    link = plugin_dir(version)
    active = PLUGIN / "active"
    bridge = APP / "ravenswatch-buddy"
    if any((link / folder).is_symlink() for folder in ("vulkan", "licenses")):
        raise ValueError("Unexpected linked plugin directory.")
    reuse = catalog_copy(link)
    if link.is_symlink() or (link.exists() and not reuse and (
            state.get("plugin") != version or not (link / ".buddy-bundle").is_file())):
        raise ValueError("This Ravenswatch version is already managed by another installer.")
    if bridge.is_symlink() or bridge.exists():
        if not owns_launcher(bridge, state):
            raise ValueError("Existing game launcher differs.")
    if active.is_symlink() or (active.exists() and active.read_text().strip() not in
                               (version, state.get("plugin"))):
        raise ValueError("Another Ravenswatch plugin is active. Remove it before installing.")
    install_files(state.get("installed"))
    if not reuse:
        link.mkdir(parents=True, exist_ok=True)
        for name in GAME_FILES:
            write(link / name, (SOURCE / name).read_bytes(), 0o755 if name == bridge.name else 0o644)
        write(link / ".buddy-bundle", version.encode())
    write_launcher(bridge, state)
    write(active, version.encode())
    if state.get("plugin") != version:
        unregister(state.get("plugin"))
    state["plugin"] = version


def remove_files(state):
    if NETWORK.is_file() and (APP / "buddy").is_file() and json.loads(NETWORK.read_text()) == "standalone":
        subprocess.run([str(APP / "buddy"), "--shutdown"], timeout=20, check=True)
    unregister(state.get("plugin"))
    bridge = APP / "ravenswatch-buddy"
    if owns_launcher(bridge, state):
        bridge.unlink()
    config = state.get("steam")
    if config and Path(config) in steam_art.accounts() and state.get("artwork"):
        steam_art.sync(Path(config), APP, ENTRY, remove=True)
    if state.get("desktop") and ENTRY.exists() and ENTRY.read_bytes() == desktop():
        ENTRY.unlink()
    if state.get("cli") and CLI.is_symlink() and CLI.readlink() == APP / "ravenswatch-buddy":
        CLI.unlink()
    for name in FILES:
        path = APP / name
        if not path.parent.is_symlink():
            path.unlink(missing_ok=True)
    PENDING.unlink(missing_ok=True)
    STATE.unlink()
    for folder in (APP / "licenses", APP / "artwork", APP):
        with contextlib.suppress(OSError):
            folder.rmdir()


def game_options():
    return f'"{APP}/ravenswatch-buddy" play -- %command%'


def show_options(line):
    message = ("In Steam open Ravenswatch > Properties > Launch Options.\n"
               "Set this command once. Buddy updates keep the same path. "
               "Keep unrelated options.\n\n" + line)
    if shutil.which("qdbus6"):
        dialog("--yes-label", "Copy launch options", "--no-label", "Done", "--yesno", message)
        if not subprocess.run(["qdbus6", "org.kde.klipper", "/klipper", "setClipboardContents", line],
                              capture_output=True).returncode:
            return
    dialog("--inputbox", "Copy this line into Ravenswatch launch options", line)


def configure_launch(config, remove=False):
    try:
        return launch_options.configure(config, game_options(), remove)
    except (OSError, UnicodeError):
        return False


COMPONENTS = {
    "desktop": "Desktop application",
    "steam": "Add desktop application to Steam",
    "overlay": "In-game overlay and run recording",
}


MODES = {
    "standalone": "Always available — Start at sign-in",
    "embedded": "While Buddy is open — Stop when you quit",
    "disabled": "Disabled — Local recordings only",
}


def picker(prompt, options, action, single=False):
    kind = "--radiolist" if single else "--checklist"
    rows = [(key, label, not single or i == 0) for i, (key, label) in enumerate(options.items())]
    if shutil.which("zenity"):
        items = [item for key, label, selected in rows
                 for item in ("TRUE" if selected else "FALSE", key, label)]
        result = subprocess.run([
            "zenity", "--list", kind, "--title", NAME, "--text", prompt,
            "--no-markup", "--width=560", "--height=270", f"--ok-label={action}",
            "--hide-header", "--column=Select", "--column=ID", "--column=Option",
            "--hide-column=2", "--print-column=2", "--separator=|", *items,
        ], text=True, capture_output=True)
        if result.returncode == 1:
            raise SystemExit(0)
        if result.returncode == 0:
            return result.stdout.strip().split("|")
    items = [item for key, label, selected in rows
             for item in (key, label, "on" if selected else "off")]
    if single:
        return [dialog(kind, prompt, *items)]
    return dialog("--separate-output", kind, prompt, *items).splitlines()


def service_available():
    try:
        return subprocess.run([
            "systemctl", "--user", "--no-pager", "--no-ask-password", "show", "--property=Version",
        ], capture_output=True, timeout=3).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        return False


def network_choice():
    prompt = "When should Buddy sync with your devices?"
    options = MODES.copy()
    if not service_available():
        del options["standalone"]
        prompt += "\nBackground sync needs a systemd user session."
    else:
        prompt += "\nChange later in Settings → General → Networking."
    selected = picker(prompt, options, "Install", single=True)
    if len(selected) != 1 or selected[0] not in options:
        raise ValueError("Choose one networking mode.")
    return selected[0]


def choose(args):
    ask = not NETWORK.exists() and "BUDDY_DATA_DIR" not in os.environ
    prompt = f"Install or update in {APP}\nClose the game and viewer before updating."
    opts = picker(prompt, COMPONENTS, "Continue" if ask else "Install")
    for key in COMPONENTS:
        setattr(args, key, key in opts)
    if not args.desktop:
        args.steam = False
    if ask and (args.desktop or args.overlay):
        return network_choice()
    return None


def configure_network(mode):
    try:
        subprocess.run([str(APP / "buddy"), "--network-mode", mode], check=True,
                       capture_output=True, text=True, timeout=20)
    except (OSError, subprocess.SubprocessError) as error:
        detail = error.stderr.strip() if isinstance(error, subprocess.CalledProcessError) else str(error)
        return ("Networking setup failed. Open Buddy → Settings → General → Networking "
                f"to try again.\n{detail[-400:]}")
    return "Networking · " + MODES[mode].split(" — ")[0]


def setup(args, gui):
    if APP.is_symlink() or any(c in str(APP) for c in '"$%`\\\r\n'):
        raise ValueError("Use a regular home directory without shell or desktop expansion characters.")
    state = json.loads(STATE.read_text()) if STATE.exists() else {}
    if args.sync_artwork:
        if state.get("steam") and Path(state["steam"]) in steam_art.accounts():
            config = Path(state["steam"])
            if state.get("artwork") and steam_art.sync(config, APP, ENTRY):
                PENDING.unlink(missing_ok=True)
        return
    if args.uninstall:
        if not state:
            raise ValueError("No installer-managed Buddy installation found.")
        if gui:
            dialog("--warningyesno", "Remove Buddy? Recordings, saves, "
                   "settings stay in place.\n\n"
                   "Setup removes only Buddy’s own launch command.")
        configured = False
        if gui and state.get("launch_account"):
            account = Path(state["launch_account"])
            if account in steam_art.accounts():
                configured = configure_launch(account, remove=True)
        remove_files(state)
        msg = "Removed Buddy. Recordings, backups and settings are preserved."
        if not configured and (state.get("profile") or state.get("independent")):
            msg += "\nRemove Buddy from Ravenswatch launch options."
        if state.get("steam"):
            msg += "\nIn Steam, right-click Buddy and select Manage > Remove non-Steam game."
        print(msg)
        if gui:
            dialog("--msgbox", msg)
        return

    mode = choose(args) if gui else None
    if not (args.overlay or args.desktop):
        raise ValueError("Select the desktop application or the overlay.")
    if args.desktop and ENTRY.exists() and ENTRY.read_bytes() != desktop():
        raise ValueError(f"Existing shortcut differs. Check {ENTRY} before continuing.")
    config = None
    if args.steam or (gui and args.overlay):
        configs = steam_art.accounts()
        if args.account:
            configs = [p for p in configs if p.parent.name == args.account]
        if configs or not gui:
            config = select(configs, "Choose the signed-in Steam account. Start Steam first. "
                            "For terminal setup use --account ID.", gui)
        else:
            args.steam = False

    if state.get("profile") and not state.get("independent"):
        raise ValueError("Remove the previous installation with its original installer first.")
    install_plugin(state)
    state["installed"] = True
    if args.overlay:
        state["independent"] = True
    save(state)
    notes = []
    if args.desktop:
        write(ENTRY, desktop(), 0o755)
        state["desktop"] = True
        try:
            CLI.parent.mkdir(parents=True, exist_ok=True)
            CLI.symlink_to(APP / "ravenswatch-buddy")
            state["cli"] = True
        except FileExistsError:
            pass  # Leave existing user commands alone.
        except OSError as error:
            notes.append(f"Could not add the optional command in {CLI.parent}: {error}")
        save(state)
        notes.append(f"Desktop application installed in {APP}.")
    if args.overlay:
        notes.append("Buddy Bridge installed. Manage preferences in Desktop Buddy.")
    if args.steam:
        state.update(steam=str(config), artwork=True)
        save(state)
        try:
            notes.append(steam_art.register(config, APP, ENTRY, PENDING))
            notes.append("Open Buddy from Steam to finish syncing any missing artwork.")
        except (ValueError, OSError, subprocess.SubprocessError) as error:
            notes.append(f"Steam integration needs attention. {error}")
    configured = gui and args.overlay and config and configure_launch(config)
    if configured:
        state["launch_account"] = str(config)
        save(state)
        notes.append("Launch Ravenswatch normally in Steam. Buddy starts automatically.")
    elif args.overlay:
        notes.append("One manual step remains. Set the Ravenswatch launch command in Steam. Keep any custom options.")
    if mode:
        notes.append(configure_network(mode))
    print("\n".join(notes))
    if args.overlay:
        line = game_options()
        print(line)
    if gui:
        dialog("--msgbox", "\n\n".join(notes))
        if args.overlay and not configured:
            show_options(line)


def main():
    parser = argparse.ArgumentParser(description="Install Ravenswatch Buddy for this Linux user.")
    parser.add_argument("--desktop", action="store_true", help="install the local run viewer")
    parser.add_argument("--steam", action="store_true", help="add the viewer to Steam with artwork")
    parser.add_argument("--account", help="Steam userdata folder number")
    parser.add_argument("--artwork", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--overlay", "--independent", action="store_true",
                        help="install Buddy Bridge and print Steam launch options")
    parser.add_argument("--uninstall", action="store_true")
    parser.add_argument("--yes", action="store_true", help="uninstall without graphical confirmation")
    parser.add_argument("--sync-artwork", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.steam and not args.desktop or args.artwork and not args.steam:
        parser.error("--steam requires --desktop, --artwork requires --steam")
    gui = len(sys.argv) == 1 or (args.uninstall and not args.yes)
    if gui and not shutil.which("kdialog"):
        parser.error("Use KDE Desktop Mode or run install.sh --help for terminal options.")
    try:
        # Keep two setup windows from modifying the same installation at once.
        lock = os.open(Path.home(), os.O_RDONLY)
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            setup(args, gui)
        finally:
            os.close(lock)
    except (ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
        detail = str(error)
        if isinstance(error, subprocess.CalledProcessError):
            detail = (error.stderr or error.stdout or detail).strip()[-1000:]
        if gui:
            dialog("--error", detail)
        sys.exit(detail)


if __name__ == "__main__":
    main()
