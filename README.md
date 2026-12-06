# Glimmer

Control your WiZ smart bulbs from any device on your network, without a cloud
account, an app-store login or an internet connection.

Glimmer talks to the bulbs directly over your local network: it finds them,
remembers their names, and lets you switch, dim and color them from a
browser, a desktop app or an Android phone.

![Glimmer showing five lights: one in color mode with preset swatches, one in warm white, one running the Fireplace scene, one switched off and one offline](docs/screenshot.png)

Glimmer is an independent project. It works with WiZ bulbs but is not
affiliated with or endorsed by WiZ or Signify.

## Features

- **Finds your bulbs** with one click, or add one by its IP address.
- **On, off, brightness, white temperature and color**, with preset swatches
  and a full color picker.
- **Scenes:** the bulbs' built-in presets, such as Cozy, Fireplace and Sunset.
- **All on / All off** for every reachable bulb at once.
- **Names that stick.** A bulb is remembered by its MAC address, so its name
  follows it when your router hands it a new IP. A bulb that goes offline
  keeps its name even if another device takes its address.
- **Stays in sync** with changes made from a wall switch or another app.
- **Runs where you want:** a small web server (also as a Docker image), a
  desktop app for Linux, Windows and macOS, and an Android app.
- **Optional update check.** Switch it on at the bottom of the page and
  Glimmer tells you when a new release is out. It is off until you do.

## How it works

WiZ bulbs accept JSON commands over UDP port 38899 on the local network.
Glimmer's Rust core sends those commands and keeps the list of known bulbs; the
same Vue interface runs on top of it in every form:

| Form | How the UI reaches the core |
|---|---|
| Web app | HTTP API served by an Axum server |
| Desktop and Android | Tauri commands, no HTTP server involved |

### What goes over the network

- **Discover** sends one UDP broadcast to `255.255.255.255:38899` and listens
  for bulbs to answer.
- **Everything else** is UDP straight to each bulb's address on port 38899.
- **No cloud.** Glimmer talks only to the bulbs (and to an address you add by
  hand), has no telemetry and needs no account.
- **The update check, if you switch it on,** asks GitHub for the latest
  release at most once a day: one anonymous request to `api.github.com`, sent
  from your browser or the app, without cookies and with nothing about you or
  your lights. The setting is kept per browser or app install.
- **The web server has no login.** It listens on `0.0.0.0:5174` by default, so
  anyone on your network who can reach that port can control your lights.
  Bind it to `127.0.0.1` with `WIZ_BIND_ADDR`, or put it behind a reverse proxy
  with authentication, if that matters on your network.
- **Other websites can't use it through your browser.** The API refuses
  requests a browser sends on behalf of another site, and answers only to IP
  addresses and local names (`localhost`, single-word names, `.local`, `.lan`,
  `.home.arpa`, `.internal`). That second check stops DNS rebinding. Behind a
  reverse proxy with a public name, list that name in `WIZ_ALLOWED_HOSTS`.

## Quick start

### Docker

```bash
docker build -t glimmer .
docker run -d --name glimmer --network host -v glimmer-state:/data glimmer
```

Open http://localhost:8080. Host networking lets discovery's broadcast reach
your bulbs; see [docs/DEPLOY.md](docs/DEPLOY.md) for other setups.

### From source

You need [Rust](https://rustup.rs/) 1.88+, [Bun](https://bun.sh/) 1.0+, and WiZ
bulbs on the same network.

```bash
cargo run
```

`cargo build` also builds the frontend with `bun run build`. Open
http://localhost:5174. To keep the list of bulbs between runs, set
`WIZ_STATE_PATH`, for example `WIZ_STATE_PATH=lights.json cargo run`.

For frontend work with hot reload, run `cargo run` in one terminal and
`cd ui && bun run dev` in another; Vite proxies `/api` to the server.

### Desktop app

Linux needs WebKitGTK and GTK development packages. On Debian or Ubuntu:

```bash
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf
```

Then:

```bash
cargo install tauri-cli --version "^2"   # once
cargo tauri dev                          # run in development
cargo tauri build                        # installers for the current OS
```

Installers are written to `target/release/bundle/`:

| Host | Files |
|---|---|
| Linux | `.deb`, `.AppImage` |
| Windows | NSIS `-setup.exe`, `.msi` |
| macOS | `.dmg` (Apple silicon) |

The installers are unsigned, so Windows shows a SmartScreen prompt and macOS
needs right-click → **Open** on first launch. See
[docs/DESKTOP.md](docs/DESKTOP.md) for data paths and networking.

### Android and iOS

The Android app builds on Linux, and `scripts/android-release.sh` builds and
signs an APK in one step. The iOS app builds on macOS with Xcode. Both are
covered in [docs/MOBILE.md](docs/MOBILE.md).

## Configuration

### Web server

| Variable | Default | Description |
|---|---|---|
| `WIZ_BIND_ADDR` | `0.0.0.0:5174` | Address and port to listen on |
| `WIZ_STATIC_PATH` | `dist` | Path to the built frontend |
| `WIZ_STATE_PATH` | unset | JSON file for the saved light list; unset keeps it in memory |
| `WIZ_ALLOWED_HOSTS` | unset | Comma-separated host names the API also answers to, such as a reverse proxy's domain |
| `RUST_LOG` | `info` | Log level (`info`, `debug`, `trace`) |

The Docker image sets `WIZ_BIND_ADDR=0.0.0.0:8080` and
`WIZ_STATE_PATH=/data/lights.json`.

### Desktop

The desktop app saves its list in the platform's app-data folder, for example
`~/.local/share/eu.snoozyman.glimmer/lights.json` on Linux.

## API

The web server exposes a small JSON API:

| Method | Path | Description |
|---|---|---|
| `GET` | `/health` | Health check |
| `POST` | `/api/discover` | Scan the network for bulbs |
| `GET` | `/api/scenes` | List the preset scenes |
| `GET` | `/api/lights` | List all known lights with their state |
| `POST` | `/api/lights` | Add a light by IP (`{ "ip": "192.0.2.42" }`) |
| `GET` | `/api/lights/:id` | Get one light |
| `PUT` | `/api/lights/:id` | Change a light's state |
| `PATCH` | `/api/lights/:id` | Rename a light (`{ "name": "Desk" }`) |
| `DELETE` | `/api/lights/:id` | Forget a light |

A light's `id` is its MAC once known, otherwise its IP; its current IP also
works as an id. `ip` is `null` for a bulb whose last address another device
now uses. It keeps its name and gets an address back when Discover finds it;
changing its state returns `409` until then.

A `PUT` body sends only what should change:

```json
{ "on": true, "dimming": 70, "r": 255, "g": 128, "b": 0 }
```

Other fields are `kelvin` (white temperature) and `scene` (an id from
`/api/scenes`).

## Project layout

| Path | Purpose |
|---|---|
| `crates/wiz-core` | Discovery, the light registry, commands and persistence |
| `src/` | Axum web server and HTTP API |
| `src-tauri/` | Tauri shell for desktop and mobile |
| `ui/` | Vue 3 + TypeScript interface shared by every form |

More detail:

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the pieces fit together
- [docs/DESKTOP.md](docs/DESKTOP.md): desktop install, data paths and networking
- [docs/MOBILE.md](docs/MOBILE.md): Android and iOS builds, signing and CI
- [docs/DEPLOY.md](docs/DEPLOY.md): systemd, Docker and production builds

## Security

Please report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
