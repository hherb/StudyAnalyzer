#!/bin/bash
# Two test apps that share one paper library: `phone.sh install`, then
# `phone.sh launch a|b`, `phone.sh log a|b`, and `phone.sh remove`.
# Needs Xcode, xcodegen and Rust's aarch64-apple-ios target. DEVICE, TEAM and
# PROFILE are as in ../embedder-phone/phone.sh.
set -euo pipefail
cd "$(dirname "$0")"
APP=com.bmlibrarian.studyanalyzer.libraryspike
case "${1:-}" in
install)
    IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build --release --lib \
        --target aarch64-apple-ios --target-dir target/ios
    xcodegen --quiet
    xcodebuild -quiet -project LibraryPhone.xcodeproj -scheme Both \
        -configuration Release -destination "generic/platform=iOS" -derivedDataPath build \
        CODE_SIGNING_ALLOWED=NO build
    for one in A B; do
        BUNDLE=build/Build/Products/Release-iphoneos/Library$one.app
        ID=$TEAM.$APP.$(tr AB ab <<<"$one")
        cp "$PROFILE" "$BUNDLE/embedded.mobileprovision"
        plutil -create xml1 build/entitlements.plist
        plutil -insert application-identifier -string "$ID" build/entitlements.plist
        plutil -insert 'com\.apple\.developer\.team-identifier' -string "$TEAM" build/entitlements.plist
        plutil -insert get-task-allow -bool YES build/entitlements.plist
        codesign --force --sign "Apple Development" --entitlements build/entitlements.plist "$BUNDLE"
        xcrun devicectl device install app --device "$DEVICE" "$BUNDLE"
    done
    ;;
launch)
    xcrun devicectl device process launch --device "$DEVICE" --terminate-existing "$APP.$2"
    ;;
log)
    xcrun devicectl device copy from --device "$DEVICE" --domain-type appDataContainer \
        --domain-identifier "$APP.$2" --source Documents/log.jsonl --destination "build/log-$2.jsonl"
    ;;
remove)
    for one in a b; do xcrun devicectl device uninstall app --device "$DEVICE" "$APP.$one"; done
    ;;
*)
    echo "usage: $0 install|launch a|b|log a|b|remove" >&2
    exit 2
    ;;
esac
