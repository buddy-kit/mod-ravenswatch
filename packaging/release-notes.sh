#!/usr/bin/env bash
# Render the same notes for CI previews and published releases.
set -euo pipefail
version=${1:?expected a version without v}
ref=$(bash packaging/buddy-ref.sh)
if [[ $ref == v* ]]; then
    host="Buddy ${ref#v}"
    link="releases/tag/$ref"
else
    host="Buddy preview ${ref:0:7}"
    link="tree/$ref"
fi
awk -v heading="[$version]" '
    /^## / { if (found) exit; found = ($2 == heading); next }
    /^\[[^]]+\]: / { exit }
    found && (started || NF) { print; started = 1 }
    END {
        if (!started) {
            print "Missing or empty changelog entry for " heading > "/dev/stderr"
            exit 1
        }
    }
' CHANGELOG.md

cat <<EOF

### Installation

Download the **.desktop** file for SteamOS, **-setup.exe** for Windows x64, or **.dmg** for Mac (aarch64 for Apple silicon, x86_64 for Intel). Each includes [$host](https://github.com/buddy-kit/buddy/$link). Mac is a viewer for paired gaming devices.

On Mac with **Always available**, [check signing compatibility](https://github.com/buddy-kit/buddy#replacing-a-mac-app-bundle) before replacing Buddy. If the check fails, keep the installed app.

Social and shared builds require an up-to-date Buddy host. Then refresh **Your games** and select **Ravenswatch**. Keep the existing game launcher. ZIP updates leave Steam launch options and Windows shortcuts alone.

[Setup and backup guide](https://github.com/buddy-kit/mod-ravenswatch/blob/v$version/README.md)
EOF
