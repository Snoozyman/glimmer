use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use wiz_lights_rs::LightStatus;

/// A bulb found by [`LightRegistry::discover`](crate::LightRegistry::discover).
///
/// Discovery identifies bulbs by MAC address, which stays stable when DHCP
/// assigns a new IP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredLight {
    /// IPv4 address the bulb responded from.
    pub ip: Ipv4Addr,
    /// MAC address reported by the bulb, usually 12 lowercase hex characters
    /// without separators (for example `aabbccddeeff`).
    pub mac: String,
}

/// A partial state update for one light.
///
/// Every field is optional; only fields set to `Some` are sent to the bulb.
/// The default value is a no-op.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetLightRequest {
    /// Turn the bulb on (`true`) or off (`false`).
    ///
    /// Sent as a separate power command before any lighting changes.
    #[serde(default)]
    pub on: Option<bool>,
    /// Brightness as a percentage. Valid values are 10-100; values outside
    /// that range are ignored.
    #[serde(default)]
    pub dimming: Option<u8>,
    /// Red channel, 0-255. Only applied together with `g` and `b`.
    #[serde(default)]
    pub r: Option<u8>,
    /// Green channel, 0-255. Only applied together with `r` and `b`.
    #[serde(default)]
    pub g: Option<u8>,
    /// Blue channel, 0-255. Only applied together with `r` and `g`.
    #[serde(default)]
    pub b: Option<u8>,
    /// Color temperature in Kelvin. Valid values are 1000-8000; values outside
    /// that range are ignored.
    #[serde(default)]
    pub kelvin: Option<u16>,
    /// Preset scene id (see [`scenes`](crate::scenes)). Ignored when color or
    /// temperature is also set, or when the id is not a known scene.
    #[serde(default)]
    pub scene: Option<u16>,
}

/// The current state of a known light.
///
/// Unreachable bulbs still produce a `LightInfo`; they report
/// [`reachable`](Self::reachable) as `false` and leave the state fields empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightInfo {
    /// Stable id used to address the light: its MAC once known, otherwise its
    /// IP address. It changes once, when the MAC is first learned; the IP
    /// keeps resolving to the same light while it has that address.
    pub id: String,
    /// IPv4 address as a string, or `None` when another bulb has taken the
    /// last known address and this one has not been seen since.
    pub ip: Option<String>,
    /// MAC address reported by the bulb, if discovery has seen it.
    pub mac: Option<String>,
    /// Custom name set through [`LightRegistry::rename`](crate::LightRegistry::rename).
    pub name: Option<String>,
    /// Whether the bulb is currently on.
    pub emitting: bool,
    /// Whether the last status request succeeded.
    pub reachable: bool,
    /// Brightness percentage (10-100), if known.
    pub brightness: Option<u8>,
    /// Red channel, 0-255, if the bulb reports a color.
    pub r: Option<u8>,
    /// Green channel, 0-255, if the bulb reports a color.
    pub g: Option<u8>,
    /// Blue channel, 0-255, if the bulb reports a color.
    pub b: Option<u8>,
    /// Color temperature in Kelvin, if the bulb reports one.
    pub kelvin: Option<u16>,
    /// Id of the running preset scene, if any (see [`scenes`](crate::scenes)).
    pub scene: Option<u16>,
    /// Active mode: `scene`, `color`, `temp`, or `unknown` (also used for
    /// unreachable bulbs).
    pub color_mode: String,
}

impl LightInfo {
    /// Builds a `LightInfo` from a bulb status response.
    ///
    /// `status` is `None` when the bulb did not answer; the result is then
    /// marked unreachable and its state fields are left empty. `mac` and
    /// `id`, `ip`, `mac` and `name` come from the registry rather than the
    /// status payload.
    pub fn from_status(
        id: String,
        ip: Option<Ipv4Addr>,
        mac: Option<String>,
        name: Option<String>,
        status: Option<&LightStatus>,
    ) -> Self {
        let (emitting, brightness, r, g, b, kelvin, scene, color_mode) = match status {
            Some(status) => {
                // The mode is read from the reported values. LightStatus also
                // has `last()`, but the library clears it on every status
                // read, so it never says anything here.
                let scene = status.scene().map(|scene| scene.id());
                let color = status.color();
                let kelvin = status.temp().map(|t| t.kelvin());

                // A running scene can also report the color or temperature
                // it is showing, so it wins.
                let mode = if scene.is_some() {
                    "scene"
                } else if kelvin.is_some() {
                    "temp"
                } else if color.is_some() {
                    "color"
                } else {
                    "unknown"
                };

                let (r, g, b) = color
                    .map(|c| (Some(c.red()), Some(c.green()), Some(c.blue())))
                    .unwrap_or((None, None, None));

                (
                    status.emitting(),
                    status.brightness().map(|b| b.value()),
                    r,
                    g,
                    b,
                    kelvin,
                    scene,
                    mode.to_string(),
                )
            }
            None => (
                false,
                None,
                None,
                None,
                None,
                None,
                None,
                "unknown".to_string(),
            ),
        };

        Self {
            id,
            ip: ip.map(|ip| ip.to_string()),
            mac,
            name,
            emitting,
            reachable: status.is_some(),
            brightness,
            r,
            g,
            b,
            kelvin,
            scene,
            color_mode,
        }
    }
}

#[cfg(test)]
mod tests {
    use wiz_lights_rs::{Brightness, Color, Kelvin, Payload, SceneMode};

    use super::*;

    const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 20);

    fn info(payload: &Payload) -> LightInfo {
        let status = LightStatus::from(payload);
        LightInfo::from_status(IP.to_string(), Some(IP), None, None, Some(&status))
    }

    #[test]
    fn running_scene_is_reported_as_scene() {
        let mut payload = Payload::new();
        payload.scene(&SceneMode::Fireplace);
        payload.brightness(&Brightness::create(60).unwrap());

        let light = info(&payload);
        assert_eq!(light.color_mode, "scene");
        assert_eq!(light.scene, Some(5));
        assert_eq!(light.brightness, Some(60));
    }

    #[test]
    fn scene_wins_over_the_color_it_shows() {
        let mut payload = Payload::new();
        payload.scene(&SceneMode::Ocean);
        payload.color(&Color::rgb(0, 80, 255));

        let light = info(&payload);
        assert_eq!(light.color_mode, "scene");
        assert_eq!((light.r, light.g, light.b), (Some(0), Some(80), Some(255)));
    }

    #[test]
    fn temperature_only_is_temp() {
        let mut payload = Payload::new();
        payload.temp(&Kelvin::create(2700).unwrap());

        let light = info(&payload);
        assert_eq!(light.color_mode, "temp");
        assert_eq!(light.kelvin, Some(2700));
        assert_eq!(light.scene, None);
    }

    #[test]
    fn color_only_is_color() {
        let mut payload = Payload::new();
        payload.color(&Color::rgb(255, 0, 0));

        let light = info(&payload);
        assert_eq!(light.color_mode, "color");
        assert_eq!((light.r, light.g, light.b), (Some(255), Some(0), Some(0)));
    }

    #[test]
    fn no_color_temperature_or_scene_is_unknown() {
        let mut payload = Payload::new();
        payload.brightness(&Brightness::create(40).unwrap());

        assert_eq!(info(&payload).color_mode, "unknown");
    }

    #[test]
    fn unreachable_bulb_has_no_state() {
        let light =
            LightInfo::from_status(IP.to_string(), Some(IP), None, Some("Desk".into()), None);
        assert!(!light.reachable);
        assert!(!light.emitting);
        assert_eq!(light.color_mode, "unknown");
        assert_eq!(light.scene, None);
        assert_eq!(light.name.as_deref(), Some("Desk"));
    }
}
