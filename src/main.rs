//! Glimmer web server.
//!
//! Serves the built Vue frontend from `WIZ_STATIC_PATH` and exposes a JSON API
//! under `/api`, backed by [`wiz_core::LightRegistry`]. Run it on a machine on
//! the same LAN as the bulbs.
//!
//! Configuration comes from the environment; see [`config::Config`].

mod api;
mod config;

use std::sync::Arc;

use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use wiz_core::{LightRegistry, StateStore};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = config::Config::from_env();
    let store = config.state_path.clone().map(StateStore::new);

    if let Some(path) = &config.state_path {
        tracing::info!("Persisting lights to {}", path.display());
    }

    let state = Arc::new(LightRegistry::open(store));
    let app = api::routes(state, &config.static_path, config.allowed_hosts.clone());

    tracing::info!("Starting server on {}", config.bind_addr);

    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .expect("Failed to bind");

    axum::serve(listener, app).await.expect("Server failed");
}
