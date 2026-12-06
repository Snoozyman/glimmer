//! Axum handlers for the JSON API.
//!
//! Every response uses the [`ApiResponse`] envelope. Failures carry
//! `{ "ok": false, "error": "<message>" }` with an HTTP status:
//! [`CoreError::UnknownLight`] becomes `404`, [`CoreError::NoAddress`] becomes
//! `409`, [`CoreError::Timeout`] becomes `504`, and every other error
//! becomes `500` and is logged.

use std::net::Ipv4Addr;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use tracing::{error, info};
use wiz_core::{CoreError, DiscoveredLight, LightInfo, LightRegistry, SceneInfo, SetLightRequest};

/// Envelope for JSON responses: `{ "ok": true, "data": ... }` on success,
/// `{ "ok": false, "error": "..." }` on failure (see [`ApiError`]).
#[derive(Serialize)]
pub struct ApiResponse<T: Serialize> {
    /// `true` for responses built with [`ApiResponse::ok`], `false` for errors.
    pub ok: bool,
    /// The response payload. Omitted from the JSON when `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    /// Human-readable error message, set only when `ok` is `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl<T: Serialize> ApiResponse<T> {
    /// Creates a successful response.
    pub fn ok(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }
}

/// A failed request: an HTTP status plus `{ "ok": false, "error": "..." }`.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl From<CoreError> for ApiError {
    /// Picks the status for a [`CoreError`] and logs the details.
    fn from(error: CoreError) -> Self {
        let status = match &error {
            CoreError::UnknownLight(id) => {
                info!("Unknown light: {id}");
                StatusCode::NOT_FOUND
            }
            CoreError::NoAddress(label) => {
                info!("Light {label} has no known address");
                StatusCode::CONFLICT
            }
            CoreError::Timeout(ip) => {
                info!("Light {ip} did not respond in time");
                StatusCode::GATEWAY_TIMEOUT
            }
            _ => {
                error!(%error, "WiZ operation failed");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        Self {
            status,
            message: error.to_string(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ApiResponse::<()> {
            ok: false,
            data: None,
            error: Some(self.message),
        };
        (self.status, Json(body)).into_response()
    }
}

/// Returns `{ "status": "ok" }`.
pub async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

/// Lists the preset scenes a light can be set to.
pub async fn list_scenes() -> Json<ApiResponse<Vec<SceneInfo>>> {
    Json(ApiResponse::ok(wiz_core::scenes()))
}

/// Discovers bulbs and merges them into the registry.
pub async fn discover(
    State(state): State<Arc<LightRegistry>>,
) -> Result<Json<ApiResponse<Vec<DiscoveredLight>>>, ApiError> {
    let bulbs = state.discover().await?;
    info!("Discovered {} lights", bulbs.len());
    Ok(Json(ApiResponse::ok(bulbs)))
}

/// Lists every known light with its current state.
///
/// Unreachable bulbs are included and report `reachable: false`.
pub async fn list_lights(
    State(state): State<Arc<LightRegistry>>,
) -> Json<ApiResponse<Vec<LightInfo>>> {
    let lights = state.list().await;
    info!("Listed {} lights", lights.len());
    Json(ApiResponse::ok(lights))
}

/// Returns one light.
///
/// Responds with `404` when no light has this id.
pub async fn get_light(
    State(state): State<Arc<LightRegistry>>,
    Path(id): Path<String>,
) -> Result<Json<ApiResponse<LightInfo>>, ApiError> {
    let light = state.get(&id).await?;
    info!("Retrieved light info for {id}");
    Ok(Json(ApiResponse::ok(light)))
}

/// Request body for `POST /api/lights`.
#[derive(Deserialize)]
pub struct AddLightRequest {
    /// IPv4 address of the bulb to register.
    pub ip: Ipv4Addr,
}

/// Registers a bulb by IP and returns its state.
///
/// The bulb does not need to be reachable; it is added either way.
pub async fn add_light(
    State(state): State<Arc<LightRegistry>>,
    Json(request): Json<AddLightRequest>,
) -> Result<Json<ApiResponse<LightInfo>>, ApiError> {
    let light = state.add(request.ip).await?;
    info!("Added light {}", request.ip);
    Ok(Json(ApiResponse::ok(light)))
}

/// Applies a partial state update and returns the new state.
///
/// Responds with `404` when no light has this id.
pub async fn set_light(
    State(state): State<Arc<LightRegistry>>,
    Path(id): Path<String>,
    Json(request): Json<SetLightRequest>,
) -> Result<Json<ApiResponse<LightInfo>>, ApiError> {
    let light = state.set(&id, request).await?;
    info!("Updated light {id}");
    Ok(Json(ApiResponse::ok(light)))
}

/// Request body for `PATCH /api/lights/{id}`.
#[derive(Deserialize)]
pub struct RenameLightRequest {
    /// New custom name. Omit or send `null` to clear it; whitespace is trimmed.
    #[serde(default)]
    pub name: Option<String>,
}

/// Sets or clears a light's custom name.
///
/// Responds with `404` when no light has this id.
pub async fn rename_light(
    State(state): State<Arc<LightRegistry>>,
    Path(id): Path<String>,
    Json(request): Json<RenameLightRequest>,
) -> Result<Json<ApiResponse<LightInfo>>, ApiError> {
    let light = state.rename(&id, request.name).await?;
    info!("Renamed light {id}");
    Ok(Json(ApiResponse::ok(light)))
}

/// Forgets a light.
///
/// Responds with `404` when no light has this id.
pub async fn remove_light(
    State(state): State<Arc<LightRegistry>>,
    Path(id): Path<String>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state.remove(&id).await?;
    info!("Removed light {id}");
    Ok(Json(ApiResponse::ok(())))
}
