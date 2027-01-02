#!/bin/bash
# Builds StudyAnalyzer for the iOS simulator or an iPhone without
# `tauri ios build`. Tauri's build signs automatically, which may register
# the app in the Apple developer account, and it refuses the simulator unless
# the runtime of Xcode's own SDK version is installed. This does what Tauri's
# build does (frontend, Rust static library, Xcode project, the file types of
# tauri.conf.json and Info.ios.plist in the app's Info.plist) and leaves the
# result unsigned; for a phone it is then signed with a provisioning profile
# this Mac already has, so the account is not touched.
#
#   scripts/ios.sh sim      build for the simulator, print the app's path
#   scripts/ios.sh phone    build a release for a device, sign it, print its path
#   scripts/ios.sh install  put the signed app on DEVICE and start it
#
# Needs Xcode, xcodegen, pnpm and Rust's aarch64-apple-ios and
# aarch64-apple-ios-sim targets. `phone` needs PROFILE: a development
# .mobileprovision that covers the app and the device, such as Xcode's
# wildcard profile in ~/Library/Developer/Xcode/UserData/Provisioning Profiles,
# and an "Apple Development" identity in the keychain. `install` needs DEVICE:
# an identifier from `xcrun devicectl list devices`. Neither belongs in the
# repository; nor does the team id, which is read from the profile.
set -euo pipefail
cd "$(dirname "$0")/.."

BUNDLE_ID=com.bmlibrarian.studyanalyzer
APPLE=src-tauri/gen/apple
OUT="$PWD/target/ios-app"
PHONE_APP="$OUT/dd/Build/Products/release-iphoneos/StudyAnalyzer.app"

# Says which step ($1) failed and where its output is ($2), and stops.
failed() {
    echo "ios.sh: $1 failed; see $2" >&2
    exit 1
}

# Builds the unsigned app: $1 the Rust target, $2 the Xcode configuration
# (debug or release), $3 the SDK, $4 the destination. Prints nothing to stdout;
# cargo's progress and the errors go to stderr.
build() {
    local target=$1 configuration=$2 sdk=$3 destination=$4
    local profile=()
    if [ "$configuration" = release ]; then profile=(--release); fi
    mkdir -p "$OUT"
    pnpm run vite:build >"$OUT/vite.log" 2>&1 || failed "the page's build" "$OUT/vite.log"
    # macOS's bash 3.2 takes an empty array for unset under `set -u`.
    IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build -p studyanalyzer --lib \
        ${profile[@]+"${profile[@]}"} \
        --target "$target" --features tauri/custom-protocol
    mkdir -p "$APPLE/Externals/arm64/$configuration" "$APPLE/assets"
    cp "${CARGO_TARGET_DIR:-target}/$target/$configuration/libstudyanalyzer_lib.a" \
        "$APPLE/Externals/arm64/$configuration/libapp.a"
    # The project without its last phase, in which Tauri builds the Rust code
    # (done above), under another name so that Tauri's own project is kept.
    sed -e 's/^name: studyanalyzer$/name: unsigned/' -e '/^    preBuildScripts:/,$d' \
        "$APPLE/project.yml" >"$OUT/project.yml"
    grep -q '^name: unsigned$' "$OUT/project.yml" ||
        failed "renaming the project" "$OUT/project.yml"
    if grep -q 'preBuildScripts' "$OUT/project.yml"; then
        failed "taking Tauri's build phase out of the project" "$OUT/project.yml"
    fi
    (cd "$APPLE" && xcodegen generate --spec "$OUT/project.yml" --project-root . --project . \
        >"$OUT/xcodegen.log" 2>&1) || failed xcodegen "$OUT/xcodegen.log"
    # As Tauri's build does, into the plist xcodegen wrote: the version and
    # the file types (`fileAssociations`) of tauri.conf.json, then
    # Info.ios.plist over it.
    python3 - "$APPLE/studyanalyzer_iOS/Info.plist" src-tauri/Info.ios.plist \
        src-tauri/tauri.conf.json <<'MERGE'
import json, plistlib, sys
generated, ours, conf = sys.argv[1:4]
with open(generated, "rb") as f:
    merged = plistlib.load(f)
with open(conf, encoding="utf-8") as f:
    conf = json.load(f)
# The version is tauri.conf.json's, not the one written in project.yml.
merged["CFBundleShortVersionString"] = merged["CFBundleVersion"] = conf["version"]
associations = conf["bundle"].get("fileAssociations", [])
documents, exported = [], []
for a in associations:
    document = {
        "CFBundleTypeExtensions": a["ext"],
        "CFBundleTypeName": a.get("name", a["ext"][0]),
        "CFBundleTypeRole": a.get("role", "Editor"),
        "LSHandlerRank": a.get("rank", "Default"),
    }
    kind = a.get("exportedType")
    if kind:
        document["LSItemContentTypes"] = [kind["identifier"]]
        tags = {"public.filename-extension": a["ext"]}
        if a.get("mimeType"):
            tags["public.mime-type"] = a["mimeType"]
        exported.append({
            "UTTypeIdentifier": kind["identifier"],
            "UTTypeConformsTo": kind.get("conformsTo", []),
            "UTTypeTagSpecification": tags,
        })
    documents.append(document)
if documents:
    merged["CFBundleDocumentTypes"] = documents
if exported:
    merged["UTExportedTypeDeclarations"] = exported
with open(ours, "rb") as f:
    merged.update(plistlib.load(f))
with open(generated, "wb") as f:
    plistlib.dump(merged, f)
MERGE
    if ! xcodebuild -project "$APPLE/unsigned.xcodeproj" -scheme studyanalyzer_iOS \
        -configuration "$configuration" -sdk "$sdk" -destination "$destination" \
        -derivedDataPath "$OUT/dd" CODE_SIGNING_ALLOWED=NO build >"$OUT/xcodebuild.log" 2>&1; then
        echo "xcodebuild failed; see $OUT/xcodebuild.log" >&2
        exit 1
    fi
}

# Signs the device build with PROFILE. The app's identifier in the signature
# is what the keychain goes by: without it every key call fails.
sign() {
    local team entitlements="$OUT/entitlements.plist"
    team=$(security cms -D -i "$PROFILE" | plutil -extract TeamIdentifier.0 raw -o - -)
    cp "$PROFILE" "$PHONE_APP/embedded.mobileprovision"
    plutil -create xml1 "$entitlements"
    plutil -insert application-identifier -string "$team.$BUNDLE_ID" "$entitlements"
    plutil -insert 'com\.apple\.developer\.team-identifier' -string "$team" "$entitlements"
    # Lets Instruments and the debugger attach; not for a build that is given out.
    plutil -insert get-task-allow -bool YES "$entitlements"
    if [ -d "$PHONE_APP/Frameworks" ]; then
        find "$PHONE_APP/Frameworks" -mindepth 1 -maxdepth 1 \
            -exec codesign --force --sign "Apple Development" {} +
    fi
    codesign --force --sign "Apple Development" --entitlements "$entitlements" "$PHONE_APP"
    codesign --verify --strict "$PHONE_APP"
}

case "${1:-}" in
sim)
    build aarch64-apple-ios-sim debug iphonesimulator 'generic/platform=iOS Simulator'
    echo "$OUT/dd/Build/Products/debug-iphonesimulator/StudyAnalyzer.app"
    ;;
phone)
    : "${PROFILE:?set PROFILE to a development .mobileprovision that covers $BUNDLE_ID}"
    build aarch64-apple-ios release iphoneos 'generic/platform=iOS'
    sign
    echo "$PHONE_APP"
    ;;
install)
    : "${DEVICE:?set DEVICE to an identifier from: xcrun devicectl list devices}"
    xcrun devicectl device install app --device "$DEVICE" "$PHONE_APP"
    xcrun devicectl device process launch --device "$DEVICE" --terminate-existing "$BUNDLE_ID"
    ;;
*)
    echo "usage: $0 sim|phone|install" >&2
    exit 2
    ;;
esac
