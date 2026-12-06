//! Builds WiZ `setPilot` payloads from [`SetLightRequest`] values.

use wiz_lights_rs::{Brightness, Color, Kelvin, Payload, SceneMode};

use crate::types::SetLightRequest;

fn has_color(request: &SetLightRequest) -> bool {
    request.r.is_some() && request.g.is_some() && request.b.is_some()
}

/// Whether the request changes color, temperature, or scene.
///
/// The registry uses this to preserve the current brightness, which some bulbs
/// otherwise reset when only one of these is sent.
pub(crate) fn changes_light_mode(request: &SetLightRequest) -> bool {
    request.kelvin.is_some() || has_color(request) || request.scene.is_some()
}

/// Builds a payload from the request and an optional brightness.
///
/// Invalid values are skipped rather than rejected, for example a brightness
/// outside 10-100, a temperature outside 1000-8000 K, or an unknown scene id.
/// Color is only included when all of `r`, `g`, and `b` are present. A scene
/// is only included when neither color nor temperature is, since a bulb shows
/// one of them at a time.
pub(crate) fn build_payload(request: &SetLightRequest, dimming: Option<u8>) -> Payload {
    let mut payload = Payload::new();

    if let Some(dimming) = dimming
        && let Some(brightness) = Brightness::create(dimming)
    {
        payload.brightness(&brightness);
    }

    if let (Some(r), Some(g), Some(b)) = (request.r, request.g, request.b) {
        payload.color(&Color::rgb(r, g, b));
    }

    if let Some(kelvin) = request.kelvin
        && let Some(temp) = Kelvin::create(kelvin)
    {
        payload.temp(&temp);
    }

    if let Some(id) = request.scene
        && request.kelvin.is_none()
        && !has_color(request)
        && let Some(scene) = SceneMode::create(id)
    {
        payload.scene(&scene);
    }

    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_request_includes_dimming() {
        let request = SetLightRequest {
            r: Some(10),
            g: Some(20),
            b: Some(30),
            ..Default::default()
        };

        let payload = build_payload(&request, Some(42));
        let value = serde_json::to_value(&payload).unwrap();

        assert_eq!(value["dimming"], 42);
        assert_eq!(value["r"], 10);
        assert_eq!(value["g"], 20);
        assert_eq!(value["b"], 30);
    }

    #[test]
    fn kelvin_request_keeps_current_brightness() {
        let request = SetLightRequest {
            kelvin: Some(4000),
            ..Default::default()
        };

        let payload = build_payload(&request, Some(70));
        let value = serde_json::to_value(&payload).unwrap();

        assert_eq!(value["temp"], 4000);
        assert_eq!(value["dimming"], 70);
    }

    #[test]
    fn power_only_request_has_no_lighting_payload() {
        let request = SetLightRequest {
            on: Some(true),
            ..Default::default()
        };

        let payload = build_payload(&request, None);
        assert!(!payload.is_valid());
    }

    #[test]
    fn detects_color_and_temperature_changes() {
        assert!(changes_light_mode(&SetLightRequest {
            r: Some(1),
            g: Some(2),
            b: Some(3),
            ..Default::default()
        }));
        assert!(changes_light_mode(&SetLightRequest {
            kelvin: Some(2700),
            ..Default::default()
        }));
        assert!(!changes_light_mode(&SetLightRequest {
            dimming: Some(50),
            ..Default::default()
        }));
        assert!(changes_light_mode(&SetLightRequest {
            scene: Some(6),
            ..Default::default()
        }));
    }

    #[test]
    fn scene_request_keeps_current_brightness() {
        let request = SetLightRequest {
            scene: Some(6),
            ..Default::default()
        };

        let value = serde_json::to_value(build_payload(&request, Some(55))).unwrap();
        assert_eq!(value["sceneId"], 6);
        assert_eq!(value["dimming"], 55);
    }

    #[test]
    fn scene_is_dropped_when_color_is_set() {
        let request = SetLightRequest {
            r: Some(1),
            g: Some(2),
            b: Some(3),
            scene: Some(6),
            ..Default::default()
        };

        let value = serde_json::to_value(build_payload(&request, None)).unwrap();
        assert!(value.get("sceneId").is_none());
        assert_eq!(value["r"], 1);
    }

    #[test]
    fn unknown_scene_is_skipped() {
        let request = SetLightRequest {
            scene: Some(999),
            ..Default::default()
        };

        assert!(!build_payload(&request, None).is_valid());
    }
}
