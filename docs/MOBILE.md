# Mobile (iOS and Android)

The UI is shared between the web, desktop, and mobile builds. On mobile the app
uses Tauri `invoke()` commands through the same `wiz-core` crate — there is no
embedded HTTP server.

- [Android](#android) builds on Linux, macOS, or Windows.
- [iOS](#ios) needs macOS + Xcode to build.

## Android

### Requirements

- Android SDK + NDK (Android Studio's SDK Manager, or `sdkmanager "ndk;28.2.13676358"`)
- JDK 17 or 21
- Rust Android targets:

  ```bash
  rustup target add aarch64-linux-android armv7-linux-androideabi \
    i686-linux-android x86_64-linux-android
  ```

- Tauri CLI v2 (`cargo install tauri-cli --version "^2"`)
- Environment:

  ```bash
  export ANDROID_HOME=$HOME/Android/Sdk
  export NDK_HOME=$ANDROID_HOME/ndk/<version>
  export JAVA_HOME=/usr/lib/jvm/java-21-openjdk
  ```

### Building and running

```bash
cd src-tauri
cargo tauri android dev                      # run on a USB device or emulator with hot reload
cargo tauri android build --apk --target aarch64
```

`cargo tauri android build` writes an **unsigned** APK, which Android refuses to
install. `scripts/android-release.sh` builds the APK and signs it in one step:

```bash
# once: create a signing key and back it up (needed for every future update)
mkdir -p ~/.android
keytool -genkeypair -keystore ~/.android/glimmer-release.jks -alias glimmer \
  -keyalg RSA -keysize 4096 -validity 10000

# every release
scripts/android-release.sh                 # prompts for the keystore password
adb install -r dist-android/Glimmer.apk
```

Options: `--target aarch64` (repeatable; defaults to aarch64 + armv7) and
`--skip-build` (only sign the existing APK). Override the key with
`ANDROID_KEYSTORE`, `ANDROID_KEY_ALIAS`, `ANDROID_KEYSTORE_PASSWORD`, and
`ANDROID_KEY_PASSWORD`. CI uses the same script.

`minSdkVersion` is 24 (Android 7.0), set in `bundle.android` in
`tauri.conf.json` and mirrored as `minSdk` in
`src-tauri/gen/android/app/build.gradle.kts`; change both together.

### CI

The `android-apk` job in `.github/workflows/mobile.yml` builds an arm64 + armv7
APK on Ubuntu, signs it, and uploads it as the `glimmer-android` artifact (and
to the draft release on `v*` tags).

To sign with a stable key, so updates install over the previous version, add these
repository secrets:

| Secret | Value |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | `base64 -w0 ~/.android/glimmer-release.jks` |
| `ANDROID_KEYSTORE_PASSWORD` | keystore password |
| `ANDROID_KEY_ALIAS` | key alias (`glimmer`) |
| `ANDROID_KEY_PASSWORD` | key password |

Without them, the job signs with a throwaway key. That APK installs fine, but you
must uninstall the old version before installing a newer build.

### Networking

- `INTERNET` is enough on Android 16 and older.
- Android 17+ (apps targeting SDK 37) also needs the runtime permission
  `ACCESS_LOCAL_NETWORK`, shown to users as **Nearby devices**. Without it every
  LAN packet is blocked and discovery fails with a socket send error.
  `AndroidManifest.xml` declares it and `MainActivity.kt` requests it at startup.
  If it was denied, enable it under Settings → Apps → Glimmer → Permissions.
- The phone must be on the same Wi-Fi as the bulbs. Guest networks or "AP
  isolation" can block broadcast; add the bulb by IP in that case.

`src-tauri/gen/android/` is committed (unlike `gen/apple/`) because it holds
these changes. Don't delete it and re-run `cargo tauri android init`, or the
permission request is lost.

## iOS

> **Status:** iOS support is set up in the repository, but building the app
> requires macOS + Xcode. Linux can install and run the built `.ipa` on a
> physical device with [`xtool`](https://xtool.sh/).

### What is already configured

| File | Purpose |
|---|---|
| `src-tauri/src/lib.rs` | `#[cfg_attr(mobile, tauri::mobile_entry_point)]` entry point |
| `src-tauri/Info.ios.plist` | `NSLocalNetworkUsageDescription` for LAN access |
| `src-tauri/tauri.conf.json` | `bundle.iOS.minimumSystemVersion` (15.0) |
| `src-tauri/icons/ios/` | iOS app icon set (generated with `cargo tauri icon`) |
| `.github/workflows/mobile.yml` | macOS job that produces an unsigned IPA (plus the Android job) |
| `ui/index.html`, `ui/src/**` | Safe-area padding and touch-sized controls |

### Building with Xcode (macOS)

Requirements:

- macOS with Xcode and command line tools
- XcodeGen (`brew install xcodegen`)
- Rust iOS targets:

  ```bash
  rustup target add aarch64-apple-ios aarch64-apple-ios-sim
  ```

- Tauri CLI v2 (`cargo install tauri-cli --version "^2"`)
- An Apple developer team for signing (set `APPLE_DEVELOPMENT_TEAM`, or put
  `bundle.iOS.developmentTeam` in `tauri.conf.json`)

Generate the project once, then run:

```bash
cd src-tauri
cargo tauri ios init
cargo tauri ios dev --device     # build, sign, install, and stream logs
cargo tauri ios build            # signed .ipa
```

The generated Xcode project lives in `src-tauri/gen/apple/` and is ignored by
git. Re-run `cargo tauri ios init` after changing `bundle.iOS` settings such as
frameworks or the minimum system version.

### Building on CI and installing from Linux

`.github/workflows/mobile.yml` builds an **unsigned** IPA on a macOS runner.
Signing happens on the device side. On a `v*` tag the IPA is also attached to the
draft GitHub release.

1. Run the **Mobile** workflow (`workflow_dispatch`, or push a `v*` tag):

   ```bash
   gh workflow run mobile.yml
   gh run watch
   ```

2. Download the artifact:

   ```bash
   gh run download <run-id> -n glimmer-ios-unsigned
   ```

3. Sign and install it on a USB-connected iPhone from Linux:

   ```bash
   xtool auth login          # once
   xtool devices             # confirm the phone is visible
   xtool install Glimmer.ipa
   xtool launch <bundle-id>
   ```

`xtool install` unpacks the app, signs it in place with your Apple ID, and
installs it. `cargo tauri ios build --no-sign` intentionally leaves the app
unsigned so this works.

#### Bundle identifier

`xtool` prefixes the bundle identifier when signing with a free Apple account:

```text
eu.snoozyman.glimmer -> XTL-<TEAM-ID>.eu.snoozyman.glimmer
```

Use the prefixed identifier with `xtool launch` / `xtool uninstall`. It is shown
by the installer and can also be found in the app's provisioning profile.

### Free Apple account limits

- Only **3 sideloaded apps** can be installed at once per device. Uninstall one
  with `xtool uninstall <bundle-id>` before installing another.
- Provisioning profiles expire after about **7 days**; reinstall to refresh.
- Broadcast/multicast entitlements are not available to free accounts, so
  on-device discovery may not work (see below).

### Networking and local-network permission

- The first LAN request triggers iOS's local network permission prompt. It is
  described by `NSLocalNetworkUsageDescription` in `src-tauri/Info.ios.plist`.
- Unicast control (add by IP, on/off, brightness, color, rename) works after the
  prompt is accepted.
- Discovery sends a UDP broadcast to `255.255.255.255:38899`. Apple requires the
  `com.apple.developer.networking.multicast` entitlement for broadcast traffic.
  Without it, discovery may return no bulbs even though manual control works.
- The entitlement requires a **paid** Apple Developer account and approval from
  Apple. Once granted, add it to the generated entitlements file:

  ```text
  src-tauri/gen/apple/<app>_iOS/<app>_iOS.entitlements
  ```

  ```xml
  <key>com.apple.developer.networking.multicast</key>
  <true/>
  ```

  Because `gen/` is regenerated, persist custom project settings with
  `bundle.iOS.template` if you need this long-term.
- Manual add-by-IP is the reliable fallback on iOS and is worth testing first.

### Quick UI check without Xcode

To exercise the mobile layout and the HTTP API on a real device without a Tauri
iOS build, use a throwaway `WKWebView` SwiftPM app:

```bash
xtool new wiz-ios-shell --skip-setup
cd wiz-ios-shell
```

Replace `ContentView.swift` with a `WKWebView` that loads the Vite dev server
(`http://<linux-lan-ip>:1420/`), add `NSLocalNetworkUsageDescription` and
`NSAllowsArbitraryLoads` (dev only) to an `Info.plist`, then:

```bash
xtool dev
```

Because the UI falls back to `fetch()` outside Tauri, it talks to the Axum server
through Vite's `/api` proxy. This validates layout, touch targets, safe areas,
and API calls, but not `invoke()` or on-device UDP.

Start both servers first:

```bash
cargo run                 # Axum on :5174
cd ui && bun run dev      # Vite on :1420
```

## Troubleshooting

| Symptom | Fix |
|---|---|
| Android: `INSTALL_FAILED_UPDATE_INCOMPATIBLE` | The APK was signed with a different key; `adb uninstall eu.snoozyman.glimmer` first |
| Android: two apps after updating | Builds before the rename used the id `eu.snoozyman.wizlights` (shown as "WiZ Lights"). Glimmer installs as a separate app and starts with an empty list; run Discover, then remove the old app with `adb uninstall eu.snoozyman.wizlights` |
| Android: `NDK_HOME` / NDK not found | Install the NDK and export `NDK_HOME` |
| Android: "socket send error" on discover | Grant **Nearby devices** (Settings → Apps → Glimmer → Permissions) |
| `ApplicationVerificationFailed` / "maximum number of installed apps" | Uninstall another sideloaded app (`xtool uninstall <bundle-id>`) |
| "Untrusted Developer" on first launch | Settings → General → VPN & Device Management → trust your Apple ID |
| App installs but `xtool launch` fails | Launch it from the home screen; `xtool launch` needs a debugserver connection |
| Discovery finds nothing | Accept the local network prompt, check the phone is on the same Wi-Fi, add the bulb by IP |
| Icon or splash not updated | Re-run `cargo tauri ios init` and rebuild |
