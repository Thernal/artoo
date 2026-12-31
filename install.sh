#!/bin/sh
# Installs the newest Artoo on macOS, or updates the one there:
#   curl -fsSL https://raw.githubusercontent.com/Thernal/artoo/main/install.sh | sh
# It downloads the release's zip and its signature from GitHub, checks the signature with the key below and puts
# Artoo.app in /Applications (~/Applications when that is another user's). Artoo is not notarized by Apple: what curl
# downloads has no quarantine mark, so macOS opens it without asking.
set -eu

# The public half of the key the release workflow signs with; the app carries the same (crates/updates/update-key.pub).
key='-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEPwhdBHy7DfdG2d8MyLpZcbsaxCoY
Y/2vofkA7DppFWTAjnQjXFuNIMwV7iEa4AuRbYUEH6/KJzsIeddiGMjGcQ==
-----END PUBLIC KEY-----'

fail() {
    echo "Artoo was not installed: $1" >&2
    exit 1
}

# All in a function called at the end: a script cut short on its way does nothing.
main() {
    releases=https://github.com/Thernal/artoo/releases
    [ "$(uname -s)" = Darwin ] || fail "this is for macOS; for Windows and Linux see $releases/latest"

    # The latest release's page is its tag: .../releases/tag/release/v2.7.0
    page=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$releases/latest") || fail "GitHub was not reached"
    version=${page##*/v}
    case "$version" in
        '' | *[!0-9A-Za-z.-]*) fail "no release was found at $releases" ;;
    esac
    name=Artoo-$version-macos.zip
    from=$releases/download/release/v$version/$name

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 1' HUP INT TERM
    echo "Downloading Artoo $version"
    # A connection that drops on the way is tried again.
    again='--retry 4 --retry-delay 1 --retry-all-errors --connect-timeout 15 --speed-limit 1000 --speed-time 30'
    curl -fsSL $again -o "$tmp/zip.sig" "$from.sig" || fail "the signature of Artoo $version was not downloaded"
    curl -fL $again --progress-bar -o "$tmp/zip" "$from" || fail "Artoo $version was not downloaded"
    printf '%s\n' "$key" > "$tmp/key.pub"
    /usr/bin/openssl dgst -sha256 -verify "$tmp/key.pub" -signature "$tmp/zip.sig" "$tmp/zip" > /dev/null 2>&1 ||
        fail "the download's signature is not Artoo's"
    /usr/bin/ditto -x -k "$tmp/zip" "$tmp/new" || fail "the download could not be unpacked"
    # A signed older build under a newer name is not taken either.
    has=$(/usr/bin/plutil -extract CFBundleShortVersionString raw -o - "$tmp/new/Artoo.app/Contents/Info.plist") || has=
    [ "$has" = "$version" ] || fail "the download is not Artoo $version"

    into=/Applications
    if [ ! -w "$into" ]; then
        into=$HOME/Applications
        mkdir -p "$into"
    fi
    app=$into/Artoo.app
    # Copied beside its place first, so the old one is away only for a rename.
    rm -rf "$into/.Artoo-new.app" "$into/.Artoo-old.app"
    /usr/bin/ditto "$tmp/new/Artoo.app" "$into/.Artoo-new.app" || fail "$into could not be written to"
    if [ -e "$app" ]; then
        mv "$app" "$into/.Artoo-old.app" || fail "$app could not be replaced"
    fi
    if ! mv "$into/.Artoo-new.app" "$app"; then
        [ ! -e "$into/.Artoo-old.app" ] || mv "$into/.Artoo-old.app" "$app"
        fail "$app could not be put in place"
    fi
    rm -rf "$into/.Artoo-old.app"

    echo "Artoo $version is in $into"
    if pgrep -xq Artoo; then
        echo "Artoo is running: quit it and open it again to use the new one."
    else
        echo "Open it: open '$app'"
    fi
}

main
