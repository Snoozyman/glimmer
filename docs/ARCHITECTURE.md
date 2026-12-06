# Architecture

```
┌──────────────────────────────┐   ┌──────────────────────────────┐
│ Browser (Vue SPA)            │   │ Desktop window (Vue SPA)     │
│                              │   │                              │
│  fetch()                     │   │  invoke()                    │
└──────────────┬───────────────┘   └──────────────┬───────────────┘
               │ HTTP                             │ Tauri IPC
               ▼                                  ▼
┌──────────────────────────────┐   ┌──────────────────────────────┐
│ Axum HTTP server             │   │ Tauri v2 shell               │
│ (src/)                       │   │ (src-tauri/)                 │
└──────────────┬───────────────┘   └──────────────┬───────────────┘
               │                                  │
               └───────────────┬──────────────────┘
                               ▼
                    ┌─────────────────────┐
                    │ wiz-core            │
                    │ shared registry +   │
                    │ persistence         │
                    └──────────┬──────────┘
                               │ UDP (port 38899)
                               ▼
                    ┌─────────────────────┐
                    │ WiZ Bulbs (on LAN)  │
                    └─────────────────────┘
```

## Components

### `crates/wiz-core/`

Shared by both applications:

- `registry.rs` — `LightRegistry` owns the known lights behind an `RwLock`, runs
  discovery, and merges results. Discovered bulbs are matched by MAC first so
  custom names survive DHCP address changes.
- `payload.rs` — builds `wiz-lights-rs` payloads from a `SetLightRequest`.
- `persistence.rs` — `StateStore` reads/writes the saved light list as JSON,
  using a temp file plus rename for atomic updates.
- `types.rs` — shared DTOs (`DiscoveredLight`, `LightInfo`, `SetLightRequest`).
- `error.rs` — `CoreError` shared error type.

### Frontend (`ui/`)

- **Vue 3 + TypeScript** SPA used by both apps.
- **Pinia** store manages light state, sorting, and CRUD actions.
- `src/api.ts` selects the transport at runtime: `invoke()` inside Tauri,
  `fetch()` in a browser.
- Vite dev server proxies `/api` to the Axum server.

### Web server (`src/`)

- **Axum** HTTP server exposing the JSON API and serving the built SPA.
- Constructs an `Arc<LightRegistry>` at startup, optionally backed by
  `WIZ_STATE_PATH`.
- Serves built assets via `tower-http::ServeDir`.

### Desktop shell (`src-tauri/`)

- **Tauri v2** window hosting the same built SPA.
- Tauri commands in `src-tauri/src/commands.rs` map 1:1 to the HTTP API.
- Constructs an `Arc<LightRegistry>` at startup, backed by
  `app_data_dir()/lights.json`.
- No embedded HTTP server; the frontend calls Tauri commands directly.

## Data Flow

### Discover

1. UI calls `POST /api/discover` (web) or `discover_lights` (desktop).
2. `LightRegistry` broadcasts a UDP discovery packet.
3. Bulbs respond with IP + MAC.
4. The registry merges them with saved lights by MAC. A saved bulb with a
   different MAC at a rediscovered address keeps its name and loses the
   address until it is seen again, so an offline bulb is never dropped.
5. The merged list is persisted (best effort) and returned to the frontend.

### List State

1. UI calls `GET /api/lights` or `list_lights`.
2. The registry queries every known bulb concurrently, with a timeout.
3. Bulbs that do not answer are returned with `reachable: false`.

### Set State

1. UI calls `PUT /api/lights/:id` or `set_light` with a `SetLightRequest`.
2. The registry builds a `Payload` from request fields.
3. If only color/temperature changed, it reads the current brightness first and
   includes it so bulbs do not reset to a default dimming level.
4. Sends the UDP command via `wiz-lights-rs`.
5. Queries the bulb for updated status and returns it.

### Rename / Forget

- `PATCH /api/lights/:id` (or `rename_light`) updates the custom name and
  persists the list.
- `DELETE /api/lights/:id` (or `remove_light`) removes the bulb and persists.

## Persistence

Both apps use the same versioned JSON format:

```json
{
  "version": 1,
  "lights": [
    { "ip": "192.0.2.42", "mac": "aabbccddeeff", "name": "Desk" },
    { "ip": null, "mac": "112233445566", "name": "Hallway" }
  ]
}
```

Web location is controlled by `WIZ_STATE_PATH`. Desktop location is the OS
app-data directory (for example
`~/.local/share/eu.snoozyman.glimmer/lights.json` on Linux).
