//! Environment-based configuration for the web server.

use std::net::SocketAddr;
use std::path::PathBuf;

/// Runtime configuration for the web server.
pub struct Config {
    /// Address for the HTTP listener (`WIZ_BIND_ADDR`, default `0.0.0.0:5174`).
    pub bind_addr: SocketAddr,
    /// Directory of built frontend assets (`WIZ_STATIC_PATH`, default `dist`).
    pub static_path: String,
    /// Optional JSON file for the persisted light list (`WIZ_STATE_PATH`).
    ///
    /// When unset, the list is kept in memory and is lost on restart.
    pub state_path: Option<PathBuf>,
    /// Extra host names the API answers to (`WIZ_ALLOWED_HOSTS`, comma
    /// separated), on top of IP addresses and local names. Needed when the
    /// server sits behind a public name, such as a reverse proxy's domain.
    pub allowed_hosts: Vec<String>,
}

impl Config {
    /// Reads configuration from the process environment.
    ///
    /// | Variable | Default | Purpose |
    /// |---|---|---|
    /// | `WIZ_BIND_ADDR` | `0.0.0.0:5174` | HTTP listen address |
    /// | `WIZ_STATIC_PATH` | `dist` | Built frontend directory |
    /// | `WIZ_STATE_PATH` | unset | JSON file for persisted lights |
    /// | `WIZ_ALLOWED_HOSTS` | unset | Extra host names the API answers to |
    ///
    /// Empty values for `WIZ_STATE_PATH` are treated as unset.
    ///
    /// # Panics
    /// Panics if `WIZ_BIND_ADDR` is set but is not a valid socket address.
    pub fn from_env() -> Self {
        let bind_addr = std::env::var("WIZ_BIND_ADDR")
            .unwrap_or_else(|_| "0.0.0.0:5174".to_string())
            .parse()
            .expect("WIZ_BIND_ADDR must be a valid socket address");

        let static_path = std::env::var("WIZ_STATIC_PATH").unwrap_or_else(|_| "dist".to_string());

        let state_path = std::env::var("WIZ_STATE_PATH")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from);

        let allowed_hosts = std::env::var("WIZ_ALLOWED_HOSTS")
            .unwrap_or_default()
            .split(',')
            .map(allowed_host_name)
            .filter(|name| !name.is_empty())
            .collect();

        Self {
            bind_addr,
            static_path,
            state_path,
            allowed_hosts,
        }
    }
}

/// An allowed host name in the form the API compares against: lowercase, with
/// any port and trailing dot removed, so `Lights.Example.com.:443` still works.
fn allowed_host_name(entry: &str) -> String {
    let entry = entry.trim();
    let name = entry.rsplit_once(':').map_or(entry, |(name, _)| name);
    name.trim_end_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::allowed_host_name;

    #[test]
    fn allowed_hosts_drop_port_dot_and_case() {
        assert_eq!(
            allowed_host_name(" Lights.Example.com.:443 "),
            "lights.example.com"
        );
        assert_eq!(
            allowed_host_name("lights.example.com"),
            "lights.example.com"
        );
        assert_eq!(allowed_host_name(""), "");
    }
}
