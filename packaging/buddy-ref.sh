#!/usr/bin/env bash
set -euo pipefail
ref=$(cat "$(dirname "$0")/buddy-ref")
if [[ $ref =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "$ref"
elif [[ $ref =~ ^[0-9a-f]{40}$ && ${GITHUB_REF_TYPE:-} != tag ]]; then
    echo "$ref"
else
    echo 'Pin packaging/buddy-ref to a stable Buddy tag before publication.' >&2
    exit 1
fi
