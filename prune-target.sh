#!/bin/sh
# Deletes what cargo leaves in target/ and never reads again, keeping every cache it builds from.
#
# On macOS a dev build's debug info stays unpacked: each build leaves its object files (`*.rcgu.o`) in
# target/*/deps for the binaries' line tables, and nothing removes the old ones. Over weeks they reached a million
# files (2026-12-17), and every rustc and rustdoc call, which lists that folder to find crates, slowed with them.
# Object files older than a day only serve old binaries' line numbers; `rmeta*` folders are interrupted builds'.
# Run it through the build queue so no build is writing meanwhile: `otto queue -- sh prune-target.sh`.
set -eu
cd "$(dirname "$0")"
for deps in target/*/deps target/*/*/deps; do
    [ -d "$deps" ] || continue
    before=$(find "$deps" -maxdepth 1 -type f | wc -l | tr -d ' ')
    find "$deps" -maxdepth 1 -type f -name '*.rcgu.o' -mtime +0 -delete
    find "$deps" -maxdepth 1 -type d -name 'rmeta*' -exec rm -rf {} +
    after=$(find "$deps" -maxdepth 1 -type f | wc -l | tr -d ' ')
    echo "$deps: $before → $after files"
done
