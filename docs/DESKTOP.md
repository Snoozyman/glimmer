# Desktop App

The desktop build is a [Tauri v2](https://v2.tauri.app/) app that reuses the
same Vue frontend and the shared `wiz-core` crate as the web server. It does not
start an HTTP server; the UI calls Tauri commands through `invoke()`.

## Requirements

- Rust 1.88+
- Bun 1.0+
- Tauri CLI v2
- Linux system libraries (Debian/Ubuntu):

```bash
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf
```

Windows needs the MSVC build tools and the WebView2 runtime (included with
Windows 11; Windows 10 installers download it automatically). macOS needs the
Xcode command line tools. Installers must be built on their target operating
system — use the release workflow or the matching host.

## Development

```bash
cargo install tauri-cli --version "^2"   # once
cargo tauri dev
```

Tauri starts Vite on `http://localhost:1420` and launches the native window with
hot reload. The Vite dev server is only used as the frontend origin; API calls
go through Tauri IPC.

## Building installers

```bash
cargo tauri build
```

Output depends on the host:

| Host | Files |
|---|---|
| Linux | `target/release/bundle/deb/*.deb`, `target/release/bundle/appimage/*.AppImage` |
| Windows | `target/release/bundle/nsis/*-setup.exe`, `target/release/bundle/msi/*.msi` |
| macOS | `target/release/bundle/dmg/*.dmg`, `target/release/bundle/macos/*.app` |

The base `tauri.conf.json` keeps the Linux targets. The platform configs
`src-tauri/tauri.windows.conf.json` and `src-tauri/tauri.macos.conf.json`
override them with the native bundle types, and Tauri merges them automatically
on those hosts. The CI release workflow (`.github/workflows/release.yml`) builds
all three platforms when a `v*` tag is pushed and attaches the artifacts to a
draft GitHub release.

The Windows installers are unsigned, so SmartScreen shows "Windows protected
your PC" on first run: choose **More info → Run anyway**. The NSIS installer
installs per user without administrator rights; the MSI installs for all users
and prompts for elevation.

The macOS build is unsigned and Apple-silicon-only. Gatekeeper blocks the first
launch, so right-click the app and choose **Open**, or clear the quarantine
flag:

```bash
xattr -dr com.apple.quarantine "/Applications/Glimmer.app"
```

Signing and notarizing needs an Apple Developer ID.

## Data and persistence

Known lights are stored as JSON in the platform app-data directory:

| Platform | Location |
|---|---|
| Linux | `~/.local/share/eu.snoozyman.glimmer/lights.json` |
| macOS | `~/Library/Application Support/eu.snoozyman.glimmer/lights.json` |
| Windows | `%APPDATA%\eu.snoozyman.glimmer\lights.json` |

Builds from before the rename to Glimmer used the id `eu.snoozyman.wizlights`.
On first start, Glimmer copies `lights.json` from that folder if it has none
of its own yet. The old folder is left in place.

The file is versioned:

```json
{
  "version": 1,
  "lights": [
    { "ip": "192.0.2.42", "mac": "aabbccddeeff", "name": "Desk" }
  ]
}
```

Writing uses a temporary file followed by a rename so a crash cannot leave a
half-written state file. If the file is missing or empty, the app starts with no
known lights. If it is corrupt, it is renamed to
`lights.json.corrupt-<unix seconds>` beside it and the app starts empty.

## Networking

- Discovery uses UDP broadcast on port **38899**.
- Bulb control uses UDP unicast to port **38899**.
- Allow the app through the host firewall for both directions. On Windows the
  first discovery triggers a Defender Firewall prompt; allow access for private
  networks, or discovery will silently find nothing.
- Discovery works best when the computer and bulbs are on the same subnet and
  the network does not block broadcast traffic. If discovery fails (common on
  guest/VLAN networks), add bulbs manually by IP; the app still controls them.
- No inbound ports are opened by the desktop app.

## Tauri commands

| Command | Arguments | Equivalent HTTP endpoint |
|---|---|---|
| `discover_lights` | none | `POST /api/discover` |
| `list_lights` | none | `GET /api/lights` |
| `get_light` | `{ id }` | `GET /api/lights/:id` |
| `set_light` | `{ id, request }` | `PUT /api/lights/:id` |
| `add_light` | `{ ip }` | `POST /api/lights` |
| `rename_light` | `{ id, name }` | `PATCH /api/lights/:id` |
| `remove_light` | `{ id }` | `DELETE /api/lights/:id` |

Command errors are returned as strings and surfaced by the UI like API errors.

## Uninstall / reset

Remove the app with your package manager or Windows **Settings → Apps**, then
delete the app-data directory to clear saved lights:

```bash
# Linux
rm -rf ~/.local/share/eu.snoozyman.glimmer
```

```bash
# macOS
rm -rf "$HOME/Library/Application Support/eu.snoozyman.glimmer"
```

```powershell
# Windows
Remove-Item -Recurse "$env:APPDATA\eu.snoozyman.glimmer"
```
