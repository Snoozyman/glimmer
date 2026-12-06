# Deployment

## Systemd Service

Build the release binary and frontend, then copy them to your server:

```bash
cargo build --release --package wiz-web-ctrl
# Binary: target/release/wiz-web-ctrl
# Frontend: dist/
```

Create `/etc/systemd/system/wiz-web-ctrl.service`:

```ini
[Unit]
Description=Glimmer (WiZ light control)
After=network.target

[Service]
Type=simple
User=wiz
Group=wiz
WorkingDirectory=/opt/wiz-web-ctrl
Environment=RUST_LOG=info
Environment=WIZ_BIND_ADDR=0.0.0.0:8080
Environment=WIZ_STATIC_PATH=/opt/wiz-web-ctrl/dist
Environment=WIZ_STATE_PATH=/var/lib/wiz-web-ctrl/lights.json
ExecStart=/opt/wiz-web-ctrl/wiz-web-ctrl
Restart=on-failure
RestartSec=5

[Install]
WantedBy=multi-user.target
```

Create the state directory before starting:

```bash
sudo install -d -o wiz -g wiz /var/lib/wiz-web-ctrl
sudo systemctl daemon-reload
sudo systemctl enable --now wiz-web-ctrl
```

If `WIZ_STATE_PATH` is unset, the server keeps the light list in memory only.

The API answers only to IP addresses and local host names, as a guard against
DNS rebinding. If you reach the server through a reverse proxy under a public
name, add it: `Environment=WIZ_ALLOWED_HOSTS=lights.example.com`.

## Docker

A single container serves both the UI at `/` and the API at `/api`.

```bash
docker build -t wiz-web-ctrl .
docker run --rm -p 8080:8080 wiz-web-ctrl
```

Then open http://localhost:8080.

The image saves the light list to `/data/lights.json` (`WIZ_STATE_PATH`). To
keep it when the container is re-created, mount a named volume at `/data`:

```bash
docker run --rm -p 8080:8080 \
  -v wiz-state:/data \
  wiz-web-ctrl
```

### Docker Compose

```yaml
services:
  app:
    build:
      context: .
      dockerfile: Dockerfile
    ports:
      - "8080:8080"
    environment:
      - RUST_LOG=info
      - WIZ_BIND_ADDR=0.0.0.0:8080
      - WIZ_STATE_PATH=/data/lights.json
    volumes:
      - wiz-state:/data
    # Host networking required for UDP broadcast discovery
    # network_mode: host

volumes:
  wiz-state:
```

Without host networking, UDP broadcast discovery may not reach bulbs; adding
lights manually by IP still works.

## Building for Production

```bash
# Builds the binary and the frontend (via build.rs) into ./dist
cargo build --release --package wiz-web-ctrl

# Binary at: target/release/wiz-web-ctrl
# Frontend at: dist/
```

Copy the binary and `dist/` to your server. Set `WIZ_STATIC_PATH` to the dist
directory location.

The desktop app has its own build flow; see [DESKTOP.md](DESKTOP.md).

## Firewall

Ensure UDP port **38899** is open for WiZ bulb communication, and TCP port
**8080** (or your configured port) is open for the web interface.
