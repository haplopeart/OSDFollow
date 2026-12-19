# Builds the macOS deliverables: a real `.app` bundle, zipped, plus a drag-to-Applications `.dmg`.

# Why a bundle rather than the bare executable `cargo build` leaves in `target`: without `Contents/
# Info.plist` the process has no bundle identifier, so it gets no Dock identity, no application menu of
# its own, no icon, and nothing to sign later. Signing (issue 2) operates on a bundle; there is nothing
# to notarise in a loose Mach-O. This script is the thing issue 2 will be pointed at.
#
# It does NOT sign, notarise or staple, and that is not an oversight: a Developer ID, the notarisation
# submission and the staple are one decision about money and an Apple account, tracked in issue 2. What
# ships today is therefore an unsigned bundle, which on a current macOS means System Settings ->
# Privacy & Security -> "Open Anyway" the first time (the old right-click -> Open bypass for
# unidentified developers is gone). That is the same wall a bare executable hits, so the bundle costs
# nothing and is the version that becomes turnkey the day a certificate exists. When it does, the place
# it goes is immediately before the zip step below.
#
# The bundle identifier is permanent in the same way the MSI's UpgradeCode is: changing it later makes a
# Mac treat an update as a different application, with a second copy of the preferences and a second
# entry in the Dock. It is `io.github.haplopeart.OSDFollow` because that is a namespace this project
# actually owns - there is no domain behind it - and it must not be "corrected" to someone's company
# domain without deciding that once, before anyone installs it.
#
# No `CFBundleDocumentTypes`, so Finder offers nothing in "Open with" for `.log`. That is the same
# decision the Windows installer made about the extension, for the same reason: see
# installer/product.wxs and packaging/OSDFollow.desktop.

set -eu

version=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)
test -n "$version" || { echo "no version in Cargo.toml" >&2; exit 1; }

cargo build --release

# The architecture comes from the binary, not from the job, so a universal build made with `lipo` needs
# no change here. `lipo -archs` prints what the file was built for, which is the only answer that can
# end up in a published file name honestly.
case "$(lipo -archs "target/release/OSDFollow")" in
  *' '*) rel_arch=universal ;;
  arm64) rel_arch=aarch64 ;;
  x86_64) rel_arch=x86_64 ;;
  *) echo "unknown architecture" >&2; exit 1 ;;
esac

# The bundle is built in a temporary directory and only the two archives end up in `dist`. That is not
# tidiness: `dist` is what the release job uploads and hands to `gh release create`, and a bundle is a
# directory, so the first tag run uploaded `OSDFollow.app/` as if it were a file and failed with
# "read assets/OSDFollow.app: is a directory" - after uploading the ten real files, which is why the
# green-tick-free habit of looking at the result matters here too.
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="$stage/OSDFollow.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "target/release/OSDFollow" "$app/Contents/MacOS/OSDFollow"
cp assets/OSDFollow.icns "$app/Contents/Resources/OSDFollow.icns"
# Inside the bundle rather than beside it: a folder dragged to Applications carries its own licence, and
# nothing in the bundle should be a file the user has to keep next to it to stay compliant.
cp LICENSE "$app/Contents/Resources/LICENSE"
printf 'APPL????' > "$app/Contents/PkgInfo"

# `LSMinimumSystemVersion` read off the binary rather than typed in: the linker records the deployment
# target it actually used (`LC_BUILD_VERSION`'s `minos`, or `LC_VERSION_MIN_MACOSX` on an older one),
# and a plist claiming something else is either a lie or an untested narrowing. The fallback is the
# aarch64-apple-darwin default and is printed when used, because falling back silently is how a
# claim like "supports macOS 12" enters a release without anyone deciding it.
min_version=$(otool -l "$app/Contents/MacOS/OSDFollow" | awk '
  /LC_BUILD_VERSION/ { build = 1 }
  build && /minos/ { print $2; exit }
  /LC_VERSION_MIN_MACOSX/ { old = 1 }
  old && /version/ { print $2; exit }
')
if [ -z "$min_version" ]; then
  echo "warning: no deployment target in the binary; claiming 11.0" >&2
  min_version=11.0
fi

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDisplayName</key>
	<string>OSDFollow</string>
	<key>CFBundleExecutable</key>
	<string>OSDFollow</string>
	<key>CFBundleIconFile</key>
	<string>OSDFollow</string>
	<key>CFBundleIdentifier</key>
	<string>io.github.haplopeart.OSDFollow</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>OSDFollow</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>CFBundleVersion</key>
	<string>$version</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.developer-tools</string>
	<key>LSMinimumSystemVersion</key>
	<string>$min_version</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSHumanReadableCopyright</key>
	<string>MIT License</string>
</dict>
</plist>
EOF

# The plist is the bundle: a typo in a key name is not a warning, it is an app that launches without a
# name or an icon. `plutil -lint` is the bundle's test suite, and `CFBundleIdentifier` is checked
# because lint will not tell you that a wrong identifier has been baked into a release.
plutil -lint "$app/Contents/Info.plist"
plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist" | grep -qx io.github.haplopeart.OSDFollow

# `ditto` rather than `zip`: a bundle's metadata (the `PkgInfo`, the executable bit, extended
# attributes) has to survive the download, and `zip` is known for dropping exactly that. The app sits at
# the top level of the archive, so unzipping it gives a folder you can drag to Applications.
mkdir -p dist
zip_out="dist/OSDFollow-$version-macos-$rel_arch.zip"
rm -f "$zip_out"
ditto -c -k --keepParent "$app" "$zip_out"

# The disk image: the app plus a symlink to /Applications, which is what makes the mounted window a
# drag-to-install picture instead of a folder with a file in it.
mkdir -p "$stage/dmg"
ditto "$app" "$stage/dmg/OSDFollow.app"
ln -s /Applications "$stage/dmg/Applications"
dmg="dist/OSDFollow-$version-macos-$rel_arch.dmg"
rm -f "$dmg"
hdiutil create -quiet -volname "OSDFollow $version" -srcfolder "$stage/dmg" -ov -format UDZO "$dmg"
# Verifies the checksums the image was written with. Not a signature and not a notarisation ticket -
# it says the file arrived whole, which is the only claim an unsigned image can honestly make.
hdiutil verify -quiet "$dmg"

ls -l "$zip_out" "$dmg"
echo "LSMinimumSystemVersion $min_version, architecture $rel_arch"
