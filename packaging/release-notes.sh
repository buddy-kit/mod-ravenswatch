#!/usr/bin/env bash
# Render the same notes for CI previews and published releases.
set -euo pipefail
version=${1:?expected a version without v}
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

Install [Buddy 0.2.0](https://github.com/buddy-kit/buddy/releases/tag/v0.2.0), refresh **Your games** and select **Ravenswatch**. Keep the existing game launcher. Plugin archives do not configure Steam launch options or Windows shortcuts.

[Setup and backup guide](https://github.com/buddy-kit/mod-ravenswatch/blob/v$version/README.md)
EOF
