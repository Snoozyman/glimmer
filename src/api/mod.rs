//! HTTP routes for the web app.
//!
//! The API speaks JSON and falls through to static files for everything else,
//! so the SPA can own client-side routing.

use std::net::IpAddr;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use tower_http::services::ServeDir;
use wiz_core::LightRegistry;

pub mod handlers;

/// Builds the application router.
///
/// API routes:
///
/// | Method | Path | Handler |
/// |---|---|---|
/// | `GET` | `/health` | [`handlers::health`] |
/// | `POST` | `/api/discover` | [`handlers::discover`] |
/// | `GET` | `/api/scenes` | [`handlers::list_scenes`] |
/// | `GET` | `/api/lights` | [`handlers::list_lights`] |
/// | `POST` | `/api/lights` | [`handlers::add_light`] |
/// | `GET` | `/api/lights/{id}` | [`handlers::get_light`] |
/// | `PUT` | `/api/lights/{id}` | [`handlers::set_light`] |
/// | `PATCH` | `/api/lights/{id}` | [`handlers::rename_light`] |
/// | `DELETE` | `/api/lights/{id}` | [`handlers::remove_light`] |
///
/// Requests outside `/api` are served from `static_path` with `index.html` for
/// directories.
///
/// No CORS headers are sent, so pages from other origins cannot read the API
/// from a browser. Requests a browser sends on behalf of another site are
/// refused outright, and so are requests for a host name that is neither an
/// address, a local name nor in `allowed_hosts` (see [`guard`]). The Vite dev
/// server needs neither: it proxies `/api` and `/health` to this server (see
/// `ui/vite.config.ts`).
pub fn routes(state: Arc<LightRegistry>, static_path: &str, allowed_hosts: Vec<String>) -> Router {
    let allowed_hosts: Arc<[String]> = allowed_hosts.into();
    let api = Router::new()
        .route("/api/discover", axum::routing::post(handlers::discover))
        .route("/api/scenes", axum::routing::get(handlers::list_scenes))
        .route(
            "/api/lights",
            axum::routing::get(handlers::list_lights).post(handlers::add_light),
        )
        .route(
            "/api/lights/{id}",
            axum::routing::get(handlers::get_light)
                .put(handlers::set_light)
                .patch(handlers::rename_light)
                .delete(handlers::remove_light),
        )
        .route("/health", axum::routing::get(handlers::health))
        .route_layer(middleware::from_fn_with_state(allowed_hosts, guard))
        .with_state(state);

    let static_service = ServeDir::new(static_path).append_index_html_on_directories(true);

    Router::new().merge(api).fallback_service(static_service)
}

/// Refuses API requests that a browser sent on behalf of another site.
///
/// A page on another origin cannot read the responses (no CORS headers), but
/// without this it could still fire requests that act, such as a form post
/// that starts discovery. Browsers mark those with `Sec-Fetch-Site`; older
/// ones are caught by an `Origin` that does not match `Host`. Requests without
/// either header, such as `curl` or a typed URL, are let through.
///
/// That check alone does not stop DNS rebinding, where a site's own name is
/// pointed at this server so its requests look same-origin. Those carry the
/// site's public name in `Host`, so the API also refuses any host that is not
/// an address, a local name or listed in `allowed` (see [`is_allowed_host`]).
async fn guard(State(allowed): State<Arc<[String]>>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let refusal = if is_cross_site(headers) {
        Some("cross-site requests are not allowed")
    } else if !is_allowed_host(headers, &allowed) {
        Some("unknown host name; add it to WIZ_ALLOWED_HOSTS")
    } else {
        None
    };
    if let Some(message) = refusal {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(handlers::ApiResponse::<()> {
                ok: false,
                data: None,
                error: Some(message.into()),
            }),
        )
            .into_response();
    }
    next.run(request).await
}

/// Whether the `Host` header names this server in a way an outside website
/// cannot borrow: an IP address, `localhost`, a single-label name, a name
/// under a local-only suffix, or one of `allowed`. A missing `Host` (not
/// something a browser sends) is let through.
fn is_allowed_host(headers: &HeaderMap, allowed: &[String]) -> bool {
    let Some(host) = headers.get(header::HOST) else {
        return true;
    };
    let Ok(host) = host.to_str() else {
        return false;
    };
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or(rest, |(inside, _)| inside),
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    let name = name.trim_end_matches('.').to_ascii_lowercase();

    const LOCAL_SUFFIXES: [&str; 5] = [".localhost", ".local", ".lan", ".home.arpa", ".internal"];
    name.parse::<IpAddr>().is_ok()
        || name == "localhost"
        || (!name.is_empty() && !name.contains('.'))
        || LOCAL_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
        || allowed.contains(&name)
}

fn is_cross_site(headers: &HeaderMap) -> bool {
    if let Some(site) = headers.get("sec-fetch-site") {
        return !matches!(site.as_bytes(), b"same-origin" | b"none");
    }
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let origin_host = origin.split_once("://").map_or(origin, |(_, rest)| rest);
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    host != Some(origin_host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(*name, HeaderValue::from_static(value));
        }
        map
    }

    #[test]
    fn same_origin_and_direct_requests_pass() {
        assert!(!is_cross_site(&headers(&[])));
        assert!(!is_cross_site(&headers(&[(
            "sec-fetch-site",
            "same-origin"
        )])));
        assert!(!is_cross_site(&headers(&[("sec-fetch-site", "none")])));
        assert!(!is_cross_site(&headers(&[
            ("origin", "http://192.0.2.5:8080"),
            ("host", "192.0.2.5:8080"),
        ])));
    }

    #[test]
    fn other_sites_are_refused() {
        assert!(is_cross_site(&headers(&[("sec-fetch-site", "cross-site")])));
        // Another port on the same host is "same-site" but a different origin.
        assert!(is_cross_site(&headers(&[("sec-fetch-site", "same-site")])));
        assert!(is_cross_site(&headers(&[
            ("origin", "https://evil.example"),
            ("host", "192.0.2.5:8080"),
        ])));
        assert!(is_cross_site(&headers(&[("origin", "null")])));
    }

    fn host_ok(host: &'static str, allowed: &[&str]) -> bool {
        let allowed: Vec<String> = allowed.iter().map(|s| s.to_string()).collect();
        is_allowed_host(&headers(&[("host", host)]), &allowed)
    }

    #[test]
    fn local_hosts_are_allowed() {
        assert!(is_allowed_host(&headers(&[]), &[]));
        assert!(host_ok("192.0.2.5:8080", &[]));
        assert!(host_ok("192.0.2.5", &[]));
        assert!(host_ok("[::1]:5174", &[]));
        assert!(host_ok("localhost:5174", &[]));
        assert!(host_ok("homeserver:5174", &[]));
        assert!(host_ok("glimmer.local", &[]));
        assert!(host_ok("Glimmer.Home.Arpa.:80", &[]));
    }

    #[test]
    fn public_names_need_the_allowlist() {
        // A DNS-rebinding page arrives with its own public name in Host.
        assert!(!host_ok("evil.example:5174", &[]));
        assert!(!host_ok("lights.example.com", &[]));
        assert!(host_ok("lights.example.com", &["lights.example.com"]));
        assert!(host_ok("LIGHTS.example.com:443", &["lights.example.com"]));
        assert!(!host_ok("evil.lights.example.com", &["lights.example.com"]));
    }
}
