#!/usr/bin/env bash
# Builds burrow and wraps it in target/<debug|release>/Burrow.app, then signs it. macOS GPUI reads the bundle's
# identifier instead of set_app_identity, so OS notifications only work when the app is started from a bundle.
# Usage: scripts/bundle-macos.sh [--release]. Prints the bundle path on stdout; everything else goes to stderr.
# Set BURROW_SIGN_IDENTITY to a code signing identity from the keychain for a signature that survives rebuilds.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
    echo "usage: scripts/bundle-macos.sh [--release]" >&2
}

profile="debug"
build_flags=()
case "$#" in
    0) ;;
    1)
        if [[ "$1" == "--release" ]]; then
            profile="release"
            build_flags=(--release)
        else
            usage
            exit 2
        fi
        ;;
    *)
        usage
        exit 2
        ;;
esac

# A debug bundle is another app to macOS, with its own permissions, notification settings and Dock entry, so it never
# mixes with an installed release or with Burrow 1.x, which used the release id. Keep equal to APP_ID in desk.rs.
if [[ "$profile" == "release" ]]; then
    app_id="io.github.bunny-holes.burrow"
    app_name="Burrow"
else
    app_id="io.github.bunny-holes.burrow.dev"
    app_name="Burrow Dev"
fi

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "bundle-macos.sh only runs on macOS." >&2
    exit 1
fi

# macOS ships bash 3.2, where expanding an empty array under set -u fails, hence the `+` form.
cargo build -p burrow --locked ${build_flags[@]+"${build_flags[@]}"} >&2

# The package id ends in #version (or @version). The bundle wants dotted numbers only: 2.0.0-next.1 becomes 2.0.0.
pkgid="$(cargo pkgid -p burrow --locked)"
version="${pkgid##*[#@]}"
version="${version%%-*}"
if [[ ! "$version" =~ ^[0-9]+(\.[0-9]+)*$ ]]; then
    echo "cannot read a numeric version from '$pkgid'" >&2
    exit 1
fi

bundle="target/$profile/Burrow.app"
rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS"
cp "target/$profile/burrow" "$bundle/Contents/MacOS/burrow"
sed -e "s/@VERSION@/$version/g" -e "s/@APP_ID@/$app_id/g" -e "s/@APP_NAME@/$app_name/g" \
    crates/burrow/macos/Info.plist > "$bundle/Contents/Info.plist"
printf 'APPL????' > "$bundle/Contents/PkgInfo"

# The icon file holds the SVG rendered at every size the Dock and Finder ask for. sips reads SVG, so no tool is needed.
iconset="target/$profile/Burrow.iconset"
rm -rf "$iconset"
mkdir -p "$iconset" "$bundle/Contents/Resources"
for size in 16 32 128 256 512; do
    double=$((size * 2))
    sips -s format png -z "$size" "$size" crates/burrow/macos/icon.svg --out "$iconset/icon_${size}x${size}.png" > /dev/null
    sips -s format png -z "$double" "$double" crates/burrow/macos/icon.svg \
        --out "$iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil --convert icns "$iconset" --output "$bundle/Contents/Resources/Burrow.icns"
rm -rf "$iconset"
plutil -lint "$bundle/Contents/Info.plist" >&2

if [[ -n "${BURROW_SIGN_IDENTITY:-}" ]]; then
    sign_identity="$BURROW_SIGN_IDENTITY"
else
    sign_identity="-"
    echo "Signing ad-hoc: the signature changes with every build, so macOS asks for permissions again." >&2
    echo "To keep it fixed, set BURROW_SIGN_IDENTITY to an identity from 'security find-identity -v -p codesigning'." >&2
fi
codesign --force --sign "$sign_identity" --identifier "$app_id" --timestamp=none "$bundle" >&2
codesign --verify --strict --verbose=2 "$bundle" >&2

echo "$PWD/$bundle"
