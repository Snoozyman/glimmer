#!/usr/bin/env bash
# Build a release APK and sign it.
#
# Usage: scripts/android-release.sh [--skip-build] [--target <arch>]...
#
# Environment:
#   ANDROID_KEYSTORE           keystore path       (default: ~/.android/glimmer-release.jks)
#   ANDROID_KEY_ALIAS          key alias           (default: glimmer)
#   ANDROID_KEYSTORE_PASSWORD  keystore password   (prompted if unset)
#   ANDROID_KEY_PASSWORD       key password        (defaults to the keystore password)
#   ANDROID_HOME               Android SDK         (default: ~/Android/Sdk)
#
# The signed APK is written to dist-android/Glimmer.apk.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
keystore="${ANDROID_KEYSTORE:-$HOME/.android/glimmer-release.jks}"
alias="${ANDROID_KEY_ALIAS:-glimmer}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"

skip_build=false
targets=()
while [ $# -gt 0 ]; do
  case "$1" in
    --skip-build) skip_build=true ;;
    --target) targets+=(--target "$2"); shift ;;
    -h|--help) sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done
[ ${#targets[@]} -eq 0 ] && targets=(--target aarch64 --target armv7)

if [ ! -f "$keystore" ]; then
  echo "Keystore not found: $keystore" >&2
  echo "Create one (once, and back it up):" >&2
  echo "  mkdir -p \"$(dirname "$keystore")\" && keytool -genkeypair -keystore \"$keystore\" -alias $alias -keyalg RSA -keysize 4096 -validity 10000" >&2
  exit 1
fi

if [ -z "${ANDROID_KEYSTORE_PASSWORD:-}" ]; then
  read -rsp "Keystore password: " ANDROID_KEYSTORE_PASSWORD; echo
fi
export ANDROID_KEYSTORE_PASSWORD
export ANDROID_KEY_PASSWORD="${ANDROID_KEY_PASSWORD:-$ANDROID_KEYSTORE_PASSWORD}"

build_tools="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -n 1)"

if ! $skip_build; then
  if [ -z "${NDK_HOME:-}" ]; then
    NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -n 1)"
    export NDK_HOME
  fi
  cd "$repo/src-tauri"
  [ -d gen/android ] || cargo tauri android init --ci
  cargo tauri android build --apk "${targets[@]}" --ci
fi

unsigned="$repo/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk"
out_dir="$repo/dist-android"
mkdir -p "$out_dir"

"$build_tools/zipalign" -f -p 4 "$unsigned" "$out_dir/aligned.apk"
"$build_tools/apksigner" sign \
  --ks "$keystore" --ks-key-alias "$alias" \
  --ks-pass env:ANDROID_KEYSTORE_PASSWORD --key-pass env:ANDROID_KEY_PASSWORD \
  --out "$out_dir/Glimmer.apk" "$out_dir/aligned.apk"
rm -f "$out_dir/aligned.apk" "$out_dir/Glimmer.apk.idsig"
"$build_tools/apksigner" verify "$out_dir/Glimmer.apk"

echo "Signed APK: $out_dir/Glimmer.apk"
