use std::net::Ipv4Addr;

use tauri::State;
use wiz_core::{CoreError, DiscoveredLight, LightInfo, SceneInfo, SetLightRequest};

use crate::state::DesktopState;

type CommandResult<T> = Result<T, String>;

fn describe(error: CoreError) -> String {
    if error.is_network_permission_denied() {
        return "Local network access was denied. Allow \"Nearby devices\" for Glimmer \
                in Android Settings → Apps → Glimmer → Permissions."
            .to_string();
    }
    error.to_string()
}

fn parse_ip(ip: &str) -> CommandResult<Ipv4Addr> {
    ip.trim()
        .parse()
        .map_err(|_| format!("Invalid IPv4 address: {ip}"))
}

#[tauri::command]
pub async fn discover_lights(
    app_state: State<'_, DesktopState>,
) -> CommandResult<Vec<DiscoveredLight>> {
    app_state.registry.discover().await.map_err(describe)
}

#[tauri::command]
pub async fn list_lights(app_state: State<'_, DesktopState>) -> CommandResult<Vec<LightInfo>> {
    Ok(app_state.registry.list().await)
}

#[tauri::command]
pub async fn get_light(app_state: State<'_, DesktopState>, id: String) -> CommandResult<LightInfo> {
    app_state.registry.get(&id).await.map_err(describe)
}

#[tauri::command]
pub async fn set_light(
    app_state: State<'_, DesktopState>,
    id: String,
    request: SetLightRequest,
) -> CommandResult<LightInfo> {
    app_state.registry.set(&id, request).await.map_err(describe)
}

#[tauri::command]
pub async fn add_light(app_state: State<'_, DesktopState>, ip: String) -> CommandResult<LightInfo> {
    let ip = parse_ip(&ip)?;
    app_state.registry.add(ip).await.map_err(describe)
}

#[tauri::command]
pub async fn rename_light(
    app_state: State<'_, DesktopState>,
    id: String,
    name: Option<String>,
) -> CommandResult<LightInfo> {
    app_state.registry.rename(&id, name).await.map_err(describe)
}

#[tauri::command]
pub async fn remove_light(app_state: State<'_, DesktopState>, id: String) -> CommandResult<()> {
    app_state.registry.remove(&id).await.map_err(describe)
}

#[tauri::command]
pub fn list_scenes() -> Vec<SceneInfo> {
    wiz_core::scenes()
}
