"""Build the optional native installer from the exact Buddy catalog package."""
import argparse
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
SDK = ROOT.parent / "Buddy"
sys.path.insert(0, str(SDK / "scripts"))
import plugin_release


def run(*args, **kw):
    subprocess.run(args, check=True, cwd=ROOT, **kw)


def descriptor(archive, target):
    manifest = plugin_release.read_bundle(archive)
    if manifest["target"] != target or manifest["id"] != "ravenswatch":
        raise ValueError("Wrong installer package")
    tag = "v" + manifest["version"]
    package = dict(target=target, entrypoint=manifest["entrypoint"],
                   url=plugin_release.release_url("buddy-kit/mod-ravenswatch", tag, archive.name),
                   sha256=plugin_release.sha256(archive))
    return dict(plugin_release.info(manifest), prerelease="-" in tag, packages=[package])


def host(target, release, stage):
    manifest = SDK / "app/Cargo.toml"
    output = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    env = dict(os.environ, BUDDY_HOST_MANIFEST=str(manifest))
    if "linux" not in target:
        env["BUDDY_BUNDLED_RELEASE"] = json.dumps(release, separators=(",", ":"))
    run("cargo", "build", "--release", "--locked", "--manifest-path", manifest,
        "--target", target, "--target-dir", output, env=env)
    run(sys.executable, "packaging/notices.py", target, stage / "HostNotices.txt", env=env)
    return output / target / "release" / ("buddy.exe" if "windows" in target else "buddy")


def smoke(binary, release, work):
    # No GUI, login service or real user profile during the package smoke test.
    data = work / "isolated"
    env = dict(os.environ, BUDDY_DATA_DIR=str(data))
    run(binary, "--install-bundled", env=env, timeout=45)
    base = data / "plugins" / release["id"]
    assert (base / "active").read_text().strip() == release["version"]
    receipt = json.loads((base / release["version"] / ".buddy-install.json").read_bytes())
    assert receipt["sha256"] == release["packages"][0]["sha256"]


def mac(binary, archive, release, work, dest):
    app = work / "Buddy.app"
    contents = app / "Contents"
    resources = contents / "Resources"
    agents = contents / "Library/LaunchAgents"
    for folder in (contents / "MacOS", resources, agents):
        folder.mkdir(parents=True)
    exe = contents / "MacOS/buddy"
    shutil.copy2(binary, exe)
    shutil.copy2(archive, resources / "buddy-plugin.zip")
    shutil.copy2(work / "HostNotices.txt", resources)
    version = tomllib.loads((SDK / "app/Cargo.toml").read_text())["package"]["version"]
    info = dict(CFBundleExecutable="buddy", CFBundleIdentifier="io.dk2b.Buddy",
                CFBundleName="Buddy", CFBundlePackageType="APPL", CFBundleShortVersionString=version,
                CFBundleVersion=version, CFBundleIconFile="AppIcon.icns", NSHighResolutionCapable=True,
                NSBluetoothAlwaysUsageDescription="Buddy uses connected game controllers for navigation.")
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    label = "io.dk2b.Buddy.network"
    agent = dict(Label=label, BundleProgram="Contents/MacOS/buddy",
                 ProgramArguments=["buddy", "--network"], RunAtLoad=True,
                 KeepAlive={"SuccessfulExit": False}, ProcessType="Background")
    (agents / (label + ".plist")).write_bytes(plistlib.dumps(agent))
    icons = work / "AppIcon.iconset"
    icons.mkdir()
    for size in (16, 32, 128, 256, 512):
        for factor, suffix in [(1, ""), (2, "@2x")]:
            pixels = str(size * factor)
            run("sips", "-z", pixels, pixels, "data/app-icon-macos.png", "--out",
                icons / f"icon_{size}x{size}{suffix}.png", stdout=subprocess.DEVNULL)
    run("iconutil", "-c", "icns", icons, "-o", resources / "AppIcon.icns")
    run("codesign", "--force", "--sign", os.getenv("BUDDY_SIGN_IDENTITY", "-"), app)
    run("codesign", "--verify", "--strict", app)
    smoke(exe, release, work)
    run("swift", "packaging/forest.swift", work)
    run(sys.executable, "-m", "venv", work / "env")
    tools = work / "env/bin"
    run(tools / "python", "-m", "pip", "install", "-q", "--disable-pip-version-check",
        "--only-binary=:all:", "--require-hashes", "-r", "packaging/dmg-requirements.txt")
    run(tools / "dmgbuild", "-s", "packaging/dmg.py", "-D", f"app={app}", "Ravenswatch Buddy", dest)
    run("hdiutil", "verify", dest)


def windows(binary, archive, release, work, dest):
    exe = work / "buddy.exe"
    shutil.copy2(binary, exe)
    shutil.copy2(archive, work / "buddy-plugin.zip")
    smoke(exe, release, work)
    compiler = shutil.which("ISCC") or r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
    if not Path(compiler).is_file():
        run("choco", "install", "innosetup", "--yes", "--no-progress")
    run(compiler, "/Qp", f"/DSourceDir={work}", f"/DAppVersion={release['version']}",
        f"/O{dest.parent}", f"/F{dest.stem}", "packaging/windows/combined.iss")


def linux(binary, archive, release, work, dest):
    stage = work / "payload"
    shutil.copytree(ROOT / "packaging/linux", stage,
                    ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    with zipfile.ZipFile(archive) as package:
        package.extractall(stage)
        receipt = dict(sha256=release["packages"][0]["sha256"], files=package.namelist())
    (stage / ".buddy-install.json").write_text(json.dumps(receipt))
    (stage / "ravenswatch-buddy").chmod(0o755)
    shutil.copy2(work / "HostNotices.txt", stage / "licenses")
    shutil.copy2(binary, stage / "buddy")
    shutil.copy2(ROOT / "src/steam.sh", stage)
    shutil.copy2(SDK / "app/assets/buddy.png", stage / "artwork/icon.png")
    for path in stage.glob("*.sh"):
        path.chmod(0o755)
    payload = work / "payload.tar.gz"
    with tarfile.open(payload, "w:gz") as tar:
        for path in sorted(stage.iterdir()):
            tar.add(path, arcname=path.name)
    run(sys.executable, "packaging/steamos.py", payload, dest)
    run(sys.executable, "-B", "tests/installer.py", stage)
    run(sys.executable, "-B", "tests/steamos.py", dest)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--target", required=True, choices=plugin_release.TARGETS)
    parser.add_argument("--archive", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    archive = args.archive.resolve()
    target = args.target
    release = descriptor(archive, target)
    stem = args.out.resolve() / f"ravenswatch-buddy-{release['version']}-{target}"
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        binary = host(target, release, work)
        if "linux" in target:
            linux(binary, archive, release, work, str(stem) + ".desktop")
        elif "windows" in target:
            windows(binary, archive, release, work, Path(str(stem) + "-setup.exe"))
        else:
            mac(binary, archive, release, work, str(stem) + ".dmg")


if __name__ == "__main__":
    main()
