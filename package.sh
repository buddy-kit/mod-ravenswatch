#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
version=$(cargo pkgid --locked | sed 's/.*[#@]//')
if [[ -n ${GITHUB_REF_NAME:-} && ${GITHUB_REF_TYPE:-} == tag && $GITHUB_REF_NAME != "v$version" ]]; then
    echo 'Tag and package versions differ' >&2
    exit 1
fi

target=$(rustc -vV | sed -n 's/^host: //p')
case "${1:-}:$target" in
    --windows:x86_64-pc-windows-msvc) python=python ;;
    --macos:*-apple-darwin|:x86_64-unknown-linux-gnu) python=python3 ;;
    *) echo "Use --macos on Mac, --windows on Windows or no options on Linux x64." >&2; exit 1 ;;
esac
export PYTHONUTF8=1
dist="${CARGO_TARGET_DIR:-$PWD/target}/dist/$version"
mkdir -p "$dist"
"$python" -B ../Buddy/scripts/plugin_release.py build --plugin-id ravenswatch \
    --metadata plugin.json --target "$target" --build-script scripts/build-plugin.py --output "$dist"
"$python" -B scripts/build-installer.py --target "$target" --out "$dist" \
    --archive "$dist/buddy-plugin-ravenswatch-$version-$target.zip"
