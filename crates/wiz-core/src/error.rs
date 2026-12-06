use std::net::Ipv4Addr;

use crate::persistence::StoreError;

/// Errors returned by [`LightRegistry`](crate::LightRegistry) operations.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// No registered light has this id (see [`LightInfo::id`](crate::LightInfo::id)).
    ///
    /// Add it with [`LightRegistry::add`](crate::LightRegistry::add) or
    /// [`LightRegistry::discover`](crate::LightRegistry::discover) first.
    #[error("unknown light: {0}")]
    UnknownLight(String),

    /// The light is known but has no current address: another bulb took its
    /// last one. Discovery finds it again by MAC once it is back online.
    #[error("{0} has no known address; run Discover to find it")]
    NoAddress(String),

    /// The bulb could not be reached or rejected the request.
    #[error(transparent)]
    Wiz(#[from] wiz_lights_rs::Error),

    /// The bulb did not answer a command in time.
    ///
    /// The command may still have been applied; read the state again to know.
    #[error("light {0} did not respond in time")]
    Timeout(Ipv4Addr),

    /// Reading or writing the persisted light list failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl CoreError {
    /// Returns `true` if the OS refused network access.
    ///
    /// On Android 17+ this means the app lacks the local network ("Nearby
    /// devices") permission.
    pub fn is_network_permission_denied(&self) -> bool {
        matches!(
            self,
            CoreError::Wiz(wiz_lights_rs::Error::Socket { err, .. })
                if err.kind() == std::io::ErrorKind::PermissionDenied
        )
    }
}
