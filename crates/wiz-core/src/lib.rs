//! Control WiZ smart lights over the local network.
//!
//! This crate is the shared engine behind the Glimmer web server and desktop
//! app. It discovers bulbs with UDP broadcast, reads and changes their state,
//! and can persist a list of known lights.
//!
//! # Example
//!
//! ```no_run
//! use wiz_core::{LightRegistry, SetLightRequest, StateStore};
//!
//! # async fn example() -> Result<(), wiz_core::CoreError> {
//! let registry = LightRegistry::open(Some(StateStore::new("lights.json")));
//!
//! for bulb in registry.discover().await? {
//!     println!("found {} ({})", bulb.ip, bulb.mac);
//! }
//!
//! for light in registry.list().await {
//!     println!("{}: {}", light.id, light.name.as_deref().unwrap_or("unnamed"));
//! }
//!
//! registry
//!     .set(
//!         "192.0.2.42", // a light id: its MAC, or its IP until the MAC is known
//!         SetLightRequest {
//!             dimming: Some(70),
//!             ..Default::default()
//!         },
//!     )
//!     .await?;
//! # Ok(())
//! # }
//! ```
//!
//! # Persistence
//!
//! Pass [`StateStore`] to [`LightRegistry::open`] to save the known lights as
//! JSON between runs. Pass `None` to keep them in memory only.
//!
//! # Network behavior
//!
//! - Discovery and status reads use UDP port 38899 with a 3 second timeout.
//! - Status failures do not return errors; they surface as
//!   [`LightInfo::reachable`] set to `false`.
//! - Discovery matches bulbs by MAC address, so custom names follow a bulb
//!   when DHCP assigns it a new IP.
//!
//! # Concurrency
//!
//! [`LightRegistry`] is `Send + Sync`. Share it behind a
//! [`std::sync::Arc`] and call methods from multiple tasks; all state is
//! synchronized internally and every method takes `&self`.
//!
//! # License
//!
//! MIT, see the `LICENSE` file.

#![warn(missing_docs)]

mod error;
mod payload;
mod persistence;
mod registry;
mod scenes;
mod types;

pub use error::CoreError;
pub use persistence::{SavedLight, StateStore, StoreError};
pub use registry::LightRegistry;
pub use scenes::{SceneInfo, scenes};
pub use types::{DiscoveredLight, LightInfo, SetLightRequest};

/// Re-exported so callers can name the protocol types used in this crate's
/// public API, such as [`wiz_lights_rs::LightStatus`].
pub use wiz_lights_rs;
