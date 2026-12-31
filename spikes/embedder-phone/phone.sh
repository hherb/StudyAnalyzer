#!/bin/bash
# The measurement on a phone: `phone.sh install`, then `phone.sh model <file.gguf>`,
# then `phone.sh run <file name> <context> <passes>`, and `phone.sh remove`.
# `phone.sh vectors <file name>-<context>.bin <copy to>` fetches a run's vectors.
# Needs Xcode, xcodegen and Rust's aarch64-apple-ios target.
# DEVICE is the phone's identifier, TEAM the signing team, PROFILE the path of
# a development profile that covers both (a wildcard one registers no app ID).
# Signed by hand: Xcode takes no profile it manages itself in a manual build.
set -euo pipefail
cd "$(dirname "$0")"
APP=com.bmlibrarian.studyanalyzer.embedderspike
case "${1:-}" in
install)
    IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build --release --lib \
        --target aarch64-apple-ios --target-dir target/ios
    xcodegen --quiet
    xcodebuild -quiet -project EmbedderPhone.xcodeproj -scheme EmbedderPhone \
        -configuration Release -destination "generic/platform=iOS" -derivedDataPath build \
        CODE_SIGNING_ALLOWED=NO build
    BUNDLE=build/Build/Products/Release-iphoneos/EmbedderPhone.app
    cp "$PROFILE" "$BUNDLE/embedded.mobileprovision"
    plutil -create xml1 build/entitlements.plist
    plutil -insert application-identifier -string "$TEAM.$APP" build/entitlements.plist
    plutil -insert 'com\.apple\.developer\.team-identifier' -string "$TEAM" build/entitlements.plist
    plutil -insert get-task-allow -bool YES build/entitlements.plist
    codesign --force --sign "Apple Development" --entitlements build/entitlements.plist "$BUNDLE"
    xcrun devicectl device install app --device "$DEVICE" \
        "$BUNDLE"
    ;;
model)
    xcrun devicectl device copy to --device "$DEVICE" --domain-type appDataContainer \
        --domain-identifier "$APP" --source "$2" --destination "Documents/$(basename "$2")"
    ;;
run)
    xcrun devicectl device process launch --device "$DEVICE" --console --terminate-existing \
        -e "{\"MODEL\":\"$2\",\"CONTEXT\":\"$3\",\"PASSES\":\"$4\"}" "$APP"
    ;;
vectors)
    xcrun devicectl device copy from --device "$DEVICE" --domain-type appDataContainer \
        --domain-identifier "$APP" --source "Documents/$2" --destination "$3"
    ;;
remove)
    xcrun devicectl device uninstall app --device "$DEVICE" "$APP"
    ;;
*)
    echo "usage: $0 install|model|run|vectors|remove" >&2
    exit 2
    ;;
esac
