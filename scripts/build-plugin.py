#!/usr/bin/env python3
"""Ravenswatch's packaging hook for the shared Buddy plugin release workflow."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]


def build(target: str, stage: Path) -> None:
    meta = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    entrypoint = meta["entrypoints"].get(target)
    if entrypoint is None:
        raise SystemExit(f"Unsupported target: {target}")
    stage = stage.resolve()
    stage.mkdir(parents=True, exist_ok=True)
    output = Path(os.environ.get("CARGO_TARGET_DIR", str(ROOT / "target")))
    if not output.is_absolute():
        output = ROOT / output
    # Exercise the actual independent viewer process against an isolated run
    # on every native release target before admitting it to a bundle.
    subprocess.run([
        "cargo", "test", "--locked", "--release", "--features", meta["cargo"]["features"],
        "--target", target, "--test", "buddy_plugin_ui",
    ], cwd=ROOT, check=True)
    subprocess.run([
        "cargo", "build", "--locked", "--release", "--features", meta["cargo"]["features"],
        "--target", target, "--bin", "ravenswatch-buddy",
    ], cwd=ROOT, check=True)
    executable = output / target / "release" / entrypoint
    dest = stage / entrypoint
    shutil.copy2(executable, dest)
    if not entrypoint.endswith(".exe"):
        dest.chmod(0o755)
    licenses = stage / "licenses"
    licenses.mkdir(exist_ok=True)
    shutil.copy2(ROOT.parent / "Buddy/rust/buddy-widgets/icons/LICENSE-Tabler.txt", licenses)
    shutil.copy2(ROOT / "data/germania-one/OFL.txt", licenses / "GermaniaOne-OFL.txt")
    subprocess.run([sys.executable, str(ROOT / "packaging/notices.py"), target,
                    str(licenses / "ThirdPartyNotices.txt")], cwd=ROOT, check=True,
                   env={**os.environ, "RAVEN_PACKAGE_FEATURES": meta["cargo"]["features"]})
    if target == "x86_64-unknown-linux-gnu":
        layer = ROOT.parent / "Buddy/rust/vulkan-layer"
        manifest = str(layer / "Cargo.toml")
        subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path", manifest,
                        "--target-dir", str(output), "--target", target], cwd=ROOT, check=True)
        folder = stage / "vulkan"
        folder.mkdir(exist_ok=True)
        shutil.copy2(layer / "buddy.json", folder)
        shutil.copy2(executable.parent / "libdk2b_vulkan_layer.so", folder)
        subprocess.run([sys.executable, str(ROOT / "packaging/notices.py"), target,
                        str(licenses / "VulkanNotices.txt")], cwd=ROOT, check=True,
                       env={**os.environ, "BUDDY_HOST_MANIFEST": manifest})
    if target == "x86_64-pc-windows-msvc":
        (stage / "buddy-overlay-v1.json").write_text(
            json.dumps({"version": 1, "renderers": ["native"], "default": "native", "appearance": ["opacity", "scale", "position"]}), encoding="utf-8"
        )
    stage_visuals(target, stage)
    check_offline_imports(stage)


def check_offline_imports(stage: Path) -> None:
    """Block the retired URL importer in every native plugin package (#120)."""
    markers = (b"buildmaker.ravenswatch.com", b"import from url", b"preview from clipboard")
    for path in stage.rglob("*"):
        if path.is_file():
            data = path.read_bytes().lower()
            if any(marker in data for marker in markers):
                raise SystemExit(f"Build Maker import reference in {path.relative_to(stage)}")


def stage_visuals(target: str, stage: Path) -> None:
    """Share target-specific artwork between catalog builds and local previews."""
    icon = "app-icon-macos.png" if target.endswith("-apple-darwin") else "app-icon.png"
    shutil.copy2(ROOT / "data" / icon, stage / "buddy-icon.png")
    shutil.copy2(ROOT / "buddy-theme.css", stage)
    shutil.copy2(ROOT / "data/germania-one/GermaniaOne-Regular.ttf", stage / "buddy-heading.ttf")
    for name in ("README.md", "CHANGELOG.md", "buddy-window.json", "buddy-share.json", "buddy-notifications.json"):
        shutil.copy2(ROOT / name, stage / name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True)
    parser.add_argument("--stage", type=Path, required=True)
    args = parser.parse_args()
    build(args.target, args.stage)
