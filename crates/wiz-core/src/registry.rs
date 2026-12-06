use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::time::Duration;

use futures::future::join_all;
use tokio::sync::{Mutex, RwLock};
use wiz_lights_rs::{Light, LightStatus, PowerMode};

use crate::error::CoreError;
use crate::payload::{build_payload, changes_light_mode};
use crate::persistence::{SavedLight, StateStore, StoreError};
use crate::types::{DiscoveredLight, LightInfo, SetLightRequest};

const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(3);
const STATUS_TIMEOUT: Duration = Duration::from_secs(3);
/// Upper bound for one power or lighting command. The library retries a
/// silent bulb with backoff for about nine seconds; this cuts that short so a
/// card never hangs on an offline bulb. Three seconds still fits one full
/// retry (1 s attempt, 750 ms pause, 1 s attempt), so a single dropped packet
/// recovers instead of failing.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(3);

/// One known light.
///
/// Every entry has a MAC, an address, or both. At most one entry holds any
/// given address and at most one holds any given MAC (see [`observe`]).
#[derive(Clone, Debug)]
struct Entry {
    /// Current address. `None` once another bulb has taken it.
    ip: Option<Ipv4Addr>,
    mac: Option<String>,
    name: Option<String>,
}

impl Entry {
    fn new(ip: Option<Ipv4Addr>, mac: Option<String>, name: Option<String>) -> Self {
        Self { ip, mac, name }
    }

    /// The id clients address this light by: its MAC once known, otherwise
    /// its IP.
    fn id(&self) -> String {
        match (&self.mac, self.ip) {
            (Some(mac), _) => mac.clone(),
            (None, Some(ip)) => ip.to_string(),
            (None, None) => String::new(),
        }
    }

    /// A handle for talking to the bulb, if it has an address.
    fn light(&self) -> Option<Light> {
        self.ip.map(|ip| Light::new(ip, self.name.as_deref()))
    }

    /// The light's name, or its id when it has none, for messages.
    fn label(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.id())
    }

    fn info(&self, status: Option<&LightStatus>) -> LightInfo {
        LightInfo::from_status(
            self.id(),
            self.ip,
            self.mac.clone(),
            self.name.clone(),
            status,
        )
    }
}

/// A registry of known lights, with optional persistence.
///
/// Lights are addressed by id: the MAC once known, otherwise the IP (see
/// [`LightInfo::id`]). An IP also resolves to whichever light currently has
/// it, so a client holding an id from before the MAC was learned keeps
/// working. When opened with a [`StateStore`], changes are written back to
/// disk so the list and custom names survive restarts.
///
/// Wrap it in an [`std::sync::Arc`] to share it: every method takes `&self` and
/// internal state is synchronized, so calls can run concurrently.
pub struct LightRegistry {
    inner: RwLock<Vec<Entry>>,
    store: Option<StateStore>,
    /// Held while a snapshot is taken and written, so two saves cannot
    /// interleave on the shared temp file or land out of order.
    save_lock: Mutex<()>,
}

impl LightRegistry {
    /// Creates a registry, loading saved lights from `store` when provided.
    ///
    /// A load failure never costs the saved list:
    /// - a file that is not valid state JSON is renamed aside (see
    ///   [`StateStore::quarantine`]) and the registry starts empty;
    /// - a file that cannot be read is left alone and the registry runs in
    ///   memory only, so a later save cannot overwrite it.
    ///
    /// Pass `None` to keep the light list in memory only.
    pub fn open(store: Option<StateStore>) -> Self {
        let mut lights = Vec::new();
        let mut store = store;

        if let Some(state) = &store {
            match state.load() {
                Ok(saved) => {
                    // Normalized so a MAC saved in another format, or by an
                    // older version, still matches the bulb's reply.
                    lights = saved
                        .into_iter()
                        .map(|light| {
                            let mac = light.mac.as_deref().and_then(normalize_mac);
                            Entry::new(light.ip, mac, light.name)
                        })
                        .filter(|entry| entry.ip.is_some() || entry.mac.is_some())
                        .collect();
                }
                Err(StoreError::Parse(error)) => match state.quarantine() {
                    Ok(moved_to) => tracing::warn!(
                        %error,
                        moved_to = %moved_to.display(),
                        "saved lights were unreadable; moved the file aside and starting empty"
                    ),
                    Err(move_error) => {
                        tracing::error!(
                            %error,
                            %move_error,
                            path = %state.path().display(),
                            "saved lights are unreadable and could not be moved aside; not saving changes"
                        );
                        store = None;
                    }
                },
                Err(error) => {
                    tracing::error!(
                        %error,
                        path = %state.path().display(),
                        "could not read saved lights; not saving changes so the file is kept"
                    );
                    store = None;
                }
            }
        }

        Self {
            inner: RwLock::new(lights),
            store,
            save_lock: Mutex::new(()),
        }
    }

    /// Discovers bulbs on the local network with a UDP broadcast.
    ///
    /// Each bulb found is merged in by MAC: custom names
    /// follow bulbs across DHCP address changes, and a known bulb whose
    /// address another bulb now answers on keeps its name without an address.
    /// Known bulbs that were not seen in this scan are kept.
    ///
    /// # Errors
    /// Returns [`CoreError::Wiz`] if the broadcast request fails. Individual
    /// bulbs that do not respond are simply absent from the result.
    pub async fn discover(&self) -> Result<Vec<DiscoveredLight>, CoreError> {
        let bulbs = wiz_lights_rs::discover_bulbs(DISCOVERY_TIMEOUT).await?;
        // Replies come from anything on the LAN: keep only well-formed MACs.
        let discovered: Vec<DiscoveredLight> = bulbs
            .iter()
            .filter_map(|bulb| {
                Some(DiscoveredLight {
                    ip: bulb.ip,
                    mac: normalize_mac(&bulb.mac)?,
                })
            })
            .collect();

        {
            let mut lights = self.inner.write().await;
            for bulb in &discovered {
                observe(&mut lights, bulb.ip, &bulb.mac);
            }
        }

        if let Err(error) = self.persist().await {
            tracing::warn!(%error, "failed to save discovered lights");
        }

        Ok(discovered)
    }

    /// Registers the bulb at `ip` and returns its current state.
    ///
    /// The bulb is asked for its MAC so its name can follow it to a new
    /// address later. An unreachable bulb is still registered, by IP, and
    /// returned with [`LightInfo::reachable`] set to `false`.
    ///
    /// # Errors
    /// Returns [`CoreError::Store`] if the updated list cannot be persisted.
    pub async fn add(&self, ip: Ipv4Addr) -> Result<LightInfo, CoreError> {
        let mac = fetch_mac(&Light::new(ip, None)).await;

        let id = {
            let mut lights = self.inner.write().await;
            match mac {
                Some(mac) => {
                    observe(&mut lights, ip, &mac);
                    mac
                }
                None => {
                    if lights.len() < MAX_LIGHTS && !lights.iter().any(|entry| entry.ip == Some(ip))
                    {
                        lights.push(Entry::new(Some(ip), None, None));
                    }
                    ip.to_string()
                }
            }
        };

        self.persist().await?;
        self.get(&id).await
    }

    /// Returns every known light, sorted by IP address, with lights that
    /// have no address last.
    ///
    /// Status requests run concurrently, so the call takes about one timeout in
    /// the worst case. Unreachable lights are included with
    /// [`LightInfo::reachable`] set to `false`.
    ///
    /// Reachable lights saved without a MAC are asked for it once, so their
    /// names can follow them to a new address.
    pub async fn list(&self) -> Vec<LightInfo> {
        let addresses: Vec<Ipv4Addr> = self
            .inner
            .read()
            .await
            .iter()
            .filter_map(|entry| entry.ip)
            .collect();
        let statuses = join_all(
            addresses
                .iter()
                .map(|&ip| async move { fetch_status(&Light::new(ip, None)).await }),
        )
        .await;
        let statuses: HashMap<Ipv4Addr, LightStatus> = addresses
            .into_iter()
            .zip(statuses)
            .filter_map(|(ip, status)| Some((ip, status?)))
            .collect();

        let missing: Vec<Ipv4Addr> = self
            .inner
            .read()
            .await
            .iter()
            .filter(|entry| entry.mac.is_none())
            .filter_map(|entry| entry.ip)
            .filter(|ip| statuses.contains_key(ip))
            .collect();
        if !missing.is_empty() {
            let macs = join_all(
                missing
                    .iter()
                    .map(|&ip| async move { fetch_mac(&Light::new(ip, None)).await }),
            )
            .await;
            let changed = {
                let mut lights = self.inner.write().await;
                missing
                    .iter()
                    .zip(macs)
                    .filter_map(|(ip, mac)| Some((*ip, mac?)))
                    .fold(false, |changed, (ip, mac)| {
                        learn_mac(&mut lights, ip, &mac) | changed
                    })
            };
            if changed && let Err(error) = self.persist().await {
                tracing::warn!(%error, "failed to save learned MAC addresses");
            }
        }

        let mut entries = self.inner.read().await.clone();
        entries.sort_by_key(|entry| (entry.ip.is_none(), entry.ip));
        entries
            .iter()
            .map(|entry| entry.info(entry.ip.and_then(|ip| statuses.get(&ip))))
            .collect()
    }

    /// Returns the current state of one light.
    ///
    /// A failed status request is not an error; the result then has
    /// [`LightInfo::reachable`] set to `false`. So does a light with no
    /// address.
    ///
    /// # Errors
    /// Returns [`CoreError::UnknownLight`] if no light has this id.
    pub async fn get(&self, id: &str) -> Result<LightInfo, CoreError> {
        let entry = self.entry(id).await?;
        let status = match entry.light() {
            Some(light) => fetch_status(&light).await,
            None => None,
        };
        Ok(entry.info(status.as_ref()))
    }

    /// Applies a partial state update and returns the resulting state.
    ///
    /// `on` is sent as a separate power command before any lighting changes.
    /// For color- or temperature-only updates the current brightness is read
    /// and included, because some bulbs otherwise reset to a default dimming.
    ///
    /// The result reflects a fresh status read. If that read fails, the light is
    /// reported as unreachable even though the command may have been applied.
    ///
    /// Each command is capped at `COMMAND_TIMEOUT` (3 s). A color- or
    /// temperature-only update to a silent bulb also waits out the brightness
    /// read first, so it can take about 6 s before failing.
    ///
    /// # Errors
    /// Returns [`CoreError::UnknownLight`] if no light has this id,
    /// [`CoreError::NoAddress`] if it has no current address,
    /// [`CoreError::Wiz`] if the bulb cannot be reached, or
    /// [`CoreError::Timeout`] if it does not answer a command in time.
    pub async fn set(&self, id: &str, request: SetLightRequest) -> Result<LightInfo, CoreError> {
        let entry = self.entry(id).await?;
        let light = entry
            .light()
            .ok_or_else(|| CoreError::NoAddress(entry.label()))?;
        let ip = light.ip();

        // Some WiZ bulbs fall back to a default dimming when a setPilot command
        // changes only color/temperature. Preserve the current brightness by
        // reading it first and including it in the same command.
        let dimming = match request.dimming {
            Some(dimming) => Some(dimming),
            None if changes_light_mode(&request) => fetch_status(&light)
                .await
                .and_then(|status| status.brightness().map(|brightness| brightness.value())),
            None => None,
        };

        if let Some(on) = request.on {
            let mode = if on { PowerMode::On } else { PowerMode::Off };
            with_command_timeout(ip, light.set_power(&mode)).await?;
        }

        let payload = build_payload(&request, dimming);
        if payload.is_valid() {
            with_command_timeout(ip, light.set(&payload)).await?;
        }

        let status = fetch_status(&light).await;
        Ok(entry.info(status.as_ref()))
    }

    /// Sets or clears the custom name of a light.
    ///
    /// The name is trimmed. An empty or whitespace-only value clears it, which
    /// makes the UI fall back to the IP address.
    ///
    /// # Errors
    /// Returns [`CoreError::UnknownLight`] if no light has this id, or
    /// [`CoreError::Store`] if the new list cannot be persisted.
    pub async fn rename(&self, id: &str, name: Option<String>) -> Result<LightInfo, CoreError> {
        let entry = {
            let mut lights = self.inner.write().await;
            let index = find(&lights, id).ok_or_else(|| CoreError::UnknownLight(id.into()))?;
            lights[index].name = name
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty());
            lights[index].clone()
        };

        self.persist().await?;

        let status = match entry.light() {
            Some(light) => fetch_status(&light).await,
            None => None,
        };
        Ok(entry.info(status.as_ref()))
    }

    /// Removes a light from the registry.
    ///
    /// # Errors
    /// Returns [`CoreError::UnknownLight`] if no light has this id, or
    /// [`CoreError::Store`] if the updated list cannot be persisted.
    pub async fn remove(&self, id: &str) -> Result<(), CoreError> {
        {
            let mut lights = self.inner.write().await;
            let index = find(&lights, id).ok_or_else(|| CoreError::UnknownLight(id.into()))?;
            lights.remove(index);
        }
        self.persist().await
    }

    async fn entry(&self, id: &str) -> Result<Entry, CoreError> {
        let lights = self.inner.read().await;
        find(&lights, id)
            .map(|index| lights[index].clone())
            .ok_or_else(|| CoreError::UnknownLight(id.into()))
    }

    async fn persist(&self) -> Result<(), CoreError> {
        let Some(store) = &self.store else {
            return Ok(());
        };
        let _guard = self.save_lock.lock().await;

        let saved: Vec<SavedLight> = self
            .inner
            .read()
            .await
            .iter()
            .map(|entry| SavedLight {
                ip: entry.ip,
                mac: entry.mac.clone(),
                name: entry.name.clone(),
            })
            .collect();

        store.save(&saved)?;
        Ok(())
    }
}

/// Finds the light with this id: by MAC first, then by current address.
fn find(lights: &[Entry], id: &str) -> Option<usize> {
    let id = id.trim();
    lights
        .iter()
        .position(|entry| {
            entry
                .mac
                .as_deref()
                .is_some_and(|mac| mac.eq_ignore_ascii_case(id))
        })
        .or_else(|| {
            let ip: Ipv4Addr = id.parse().ok()?;
            lights.iter().position(|entry| entry.ip == Some(ip))
        })
}

/// Records that the bulb with `mac` answers at `ip`. Returns whether anything
/// changed.
///
/// - The entry with that MAC moves to `ip`, so its name follows it.
/// - An entry already at `ip` with a different MAC belongs to a bulb that has
///   moved or gone offline. It keeps its name and MAC but loses the address,
///   so it is no longer polled or commanded there, until it is seen again.
/// - An entry at `ip` with no MAC is this same bulb, added before its MAC was
///   known. It takes the MAC, or merges into the entry that already has it;
///   its own name wins if it has one.
fn observe(lights: &mut Vec<Entry>, ip: Ipv4Addr, mac: &str) -> bool {
    let has_mac = |entry: &Entry| entry.mac.as_deref() == Some(mac);
    let by_mac = lights.iter().position(has_mac);
    let at_ip = lights.iter().position(|entry| entry.ip == Some(ip));
    if by_mac.is_some() && by_mac == at_ip {
        return false;
    }

    let mut name_here = None;
    if let Some(index) = at_ip {
        if lights[index].mac.is_some() {
            lights[index].ip = None;
        } else if by_mac.is_none() {
            lights[index].mac = Some(mac.to_string());
            return true;
        } else {
            name_here = lights.remove(index).name;
        }
    }

    match lights.iter().position(has_mac) {
        Some(index) => {
            let entry = &mut lights[index];
            entry.ip = Some(ip);
            if name_here.is_some() {
                entry.name = name_here;
            }
        }
        None if lights.len() >= MAX_LIGHTS => {
            tracing::warn!(%ip, "ignoring a new light: the list already holds {MAX_LIGHTS}");
        }
        None => lights.push(Entry::new(Some(ip), Some(mac.to_string()), None)),
    }
    true
}

/// The most lights the registry keeps. Anything on the LAN can answer a
/// discovery broadcast, so this bounds what a flood of fake replies can add.
const MAX_LIGHTS: usize = 256;

/// Returns `raw` as 12 lowercase hex digits, or `None` if it is not a MAC.
/// Colons and dashes between the digits are accepted and dropped.
fn normalize_mac(raw: &str) -> Option<String> {
    let digits: String = raw
        .chars()
        .filter(|c| *c != ':' && *c != '-')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    (digits.len() == 12 && digits.chars().all(|c| c.is_ascii_hexdigit())).then_some(digits)
}

/// Records a MAC read from the light at `ip`, if that light has none yet.
///
/// Guards against a refresh racing another change: if the entry at `ip`
/// already has a MAC by now, nothing is changed.
fn learn_mac(lights: &mut Vec<Entry>, ip: Ipv4Addr, mac: &str) -> bool {
    let unlearned = lights
        .iter()
        .any(|entry| entry.ip == Some(ip) && entry.mac.is_none());
    unlearned && observe(lights, ip, mac)
}

/// Runs one bulb command, failing with [`CoreError::Timeout`] after
/// [`COMMAND_TIMEOUT`].
async fn with_command_timeout<T, F>(ip: Ipv4Addr, command: F) -> Result<T, CoreError>
where
    F: std::future::Future<Output = Result<T, wiz_lights_rs::Error>>,
{
    match tokio::time::timeout(COMMAND_TIMEOUT, command).await {
        Ok(result) => Ok(result?),
        Err(_) => Err(CoreError::Timeout(ip)),
    }
}

/// Asks a bulb for its MAC address, returning `None` on error or timeout.
async fn fetch_mac(light: &Light) -> Option<String> {
    match tokio::time::timeout(STATUS_TIMEOUT, light.get_system_config()).await {
        Ok(Ok(config)) => {
            let mac = normalize_mac(&config.mac);
            if mac.is_none() {
                tracing::debug!(ip = %light.ip(), "light replied with a malformed MAC");
            }
            mac
        }
        Ok(Err(error)) => {
            tracing::debug!(ip = %light.ip(), %error, "failed to get light MAC");
            None
        }
        Err(_) => {
            tracing::debug!(ip = %light.ip(), "timed out getting light MAC");
            None
        }
    }
}

/// Reads a bulb's status, returning `None` on error or timeout.
///
/// Failures are logged at debug level; callers turn `None` into an unreachable
/// [`LightInfo`] instead of propagating an error.
async fn fetch_status(light: &Light) -> Option<LightStatus> {
    match tokio::time::timeout(STATUS_TIMEOUT, light.get_status()).await {
        Ok(Ok(status)) => Some(status),
        Ok(Err(error)) => {
            tracing::debug!(ip = %light.ip(), %error, "failed to get light status");
            None
        }
        Err(_) => {
            tracing::debug!(ip = %light.ip(), "timed out getting light status");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(value: &str) -> Ipv4Addr {
        value.parse().unwrap()
    }

    fn entry(address: Option<&str>, mac: Option<&str>, name: Option<&str>) -> Entry {
        Entry::new(
            address.map(ip),
            mac.map(String::from),
            name.map(String::from),
        )
    }

    fn named<'a>(lights: &'a [Entry], name: &str) -> &'a Entry {
        lights
            .iter()
            .find(|entry| entry.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("no light named {name}"))
    }

    fn at<'a>(lights: &'a [Entry], address: &str) -> &'a Entry {
        lights
            .iter()
            .find(|entry| entry.ip == Some(ip(address)))
            .unwrap_or_else(|| panic!("no light at {address}"))
    }

    #[test]
    fn macs_from_the_network_are_normalized_or_dropped() {
        assert_eq!(
            normalize_mac("A0B1C2D3E4F1").as_deref(),
            Some("a0b1c2d3e4f1")
        );
        assert_eq!(
            normalize_mac("a0:b1:c2:d3:e4:f1").as_deref(),
            Some("a0b1c2d3e4f1")
        );
        assert_eq!(
            normalize_mac("a0-b1-c2-d3-e4-f1").as_deref(),
            Some("a0b1c2d3e4f1")
        );
        assert_eq!(normalize_mac(""), None);
        assert_eq!(normalize_mac("a0b1c2d3e4f"), None);
        assert_eq!(normalize_mac("a0b1c2d3e4f1a0"), None);
        assert_eq!(normalize_mac("<script>xyz1"), None);
    }

    #[test]
    fn new_lights_stop_at_the_cap() {
        let mut lights: Vec<Entry> = (0..MAX_LIGHTS)
            .map(|n| entry(None, Some(&format!("{n:012x}")), None))
            .collect();
        observe(&mut lights, ip("192.0.2.1"), "ffffffffffff");
        assert_eq!(lights.len(), MAX_LIGHTS);
        // A known bulb still moves to its new address.
        assert!(observe(&mut lights, ip("192.0.2.2"), "000000000000"));
        assert_eq!(lights[0].ip, Some(ip("192.0.2.2")));
    }

    #[test]
    fn name_follows_mac_to_new_address() {
        let mut lights = vec![entry(Some("192.0.2.10"), Some("aa"), Some("Desk"))];

        assert!(observe(&mut lights, ip("192.0.2.20"), "aa"));

        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].ip, Some(ip("192.0.2.20")));
        assert_eq!(lights[0].name.as_deref(), Some("Desk"));
    }

    #[test]
    fn bulb_added_by_ip_takes_its_mac_and_keeps_its_name() {
        let mut lights = vec![entry(Some("192.0.2.10"), None, Some("Hallway"))];

        assert!(observe(&mut lights, ip("192.0.2.10"), "bb"));

        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].mac.as_deref(), Some("bb"));
        assert_eq!(lights[0].name.as_deref(), Some("Hallway"));
    }

    #[test]
    fn seeing_a_bulb_where_it_already_is_changes_nothing() {
        let mut lights = vec![entry(Some("192.0.2.10"), Some("aa"), Some("Desk"))];
        assert!(!observe(&mut lights, ip("192.0.2.10"), "aa"));
    }

    /// The case MAC-keyed ids exist for: an offline named bulb must not be
    /// dropped when DHCP gives its address to another bulb.
    #[test]
    fn offline_bulb_keeps_its_name_when_another_takes_its_address() {
        let mut lights = vec![entry(Some("192.0.2.10"), Some("aa"), Some("Desk"))];

        observe(&mut lights, ip("192.0.2.10"), "bb");

        assert_eq!(lights.len(), 2);
        let desk = named(&lights, "Desk");
        assert_eq!(desk.ip, None);
        assert_eq!(desk.id(), "aa");
        assert_eq!(at(&lights, "192.0.2.10").mac.as_deref(), Some("bb"));
    }

    #[test]
    fn displaced_bulb_gets_an_address_back_when_seen_again() {
        let mut lights = vec![entry(Some("192.0.2.10"), Some("aa"), Some("Desk"))];
        observe(&mut lights, ip("192.0.2.10"), "bb");

        observe(&mut lights, ip("192.0.2.30"), "aa");

        assert_eq!(named(&lights, "Desk").ip, Some(ip("192.0.2.30")));
        assert_eq!(lights.len(), 2);
    }

    #[test]
    fn two_bulbs_can_swap_addresses() {
        let mut lights = vec![
            entry(Some("192.0.2.10"), Some("aa"), Some("Desk")),
            entry(Some("192.0.2.20"), Some("bb"), Some("Lamp")),
        ];

        observe(&mut lights, ip("192.0.2.20"), "aa");
        observe(&mut lights, ip("192.0.2.10"), "bb");

        assert_eq!(lights.len(), 2);
        assert_eq!(named(&lights, "Desk").ip, Some(ip("192.0.2.20")));
        assert_eq!(named(&lights, "Lamp").ip, Some(ip("192.0.2.10")));
    }

    #[test]
    fn learned_mac_moves_name_from_stale_entry() {
        let mut lights = vec![
            entry(Some("192.0.2.10"), Some("aa"), Some("Desk")),
            entry(Some("192.0.2.20"), None, None),
        ];

        assert!(learn_mac(&mut lights, ip("192.0.2.20"), "aa"));

        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].ip, Some(ip("192.0.2.20")));
        assert_eq!(lights[0].name.as_deref(), Some("Desk"));
    }

    #[test]
    fn learned_mac_keeps_the_name_given_at_the_new_address() {
        let mut lights = vec![
            entry(Some("192.0.2.10"), Some("aa"), Some("Old")),
            entry(Some("192.0.2.20"), None, Some("New")),
        ];

        learn_mac(&mut lights, ip("192.0.2.20"), "aa");

        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].name.as_deref(), Some("New"));
    }

    #[test]
    fn learning_never_replaces_a_known_mac() {
        let mut lights = vec![entry(Some("192.0.2.10"), Some("aa"), None)];

        assert!(!learn_mac(&mut lights, ip("192.0.2.10"), "bb"));
        assert_eq!(lights[0].mac.as_deref(), Some("aa"));
    }

    #[test]
    fn ids_resolve_by_mac_then_by_address() {
        let lights = vec![
            entry(Some("192.0.2.10"), Some("aabbcc"), None),
            entry(Some("192.0.2.20"), None, None),
            entry(None, Some("ddeeff"), Some("Away")),
        ];

        assert_eq!(find(&lights, "aabbcc"), Some(0));
        assert_eq!(find(&lights, "AABBCC"), Some(0));
        // An id from before the MAC was learned still works.
        assert_eq!(find(&lights, "192.0.2.10"), Some(0));
        assert_eq!(find(&lights, "192.0.2.20"), Some(1));
        assert_eq!(find(&lights, "ddeeff"), Some(2));
        assert_eq!(find(&lights, "192.0.2.99"), None);
        assert_eq!(lights[1].id(), "192.0.2.20");
    }

    fn registry_with(entries: Vec<Entry>) -> LightRegistry {
        let registry = LightRegistry::open(None);
        *registry.inner.try_write().unwrap() = entries;
        registry
    }

    #[tokio::test]
    async fn light_without_address_can_be_shown_renamed_and_forgotten_but_not_set() {
        let registry = registry_with(vec![entry(None, Some("aa"), Some("Desk"))]);

        let info = registry.get("aa").await.unwrap();
        assert_eq!(info.ip, None);
        assert!(!info.reachable);

        let renamed = registry.rename("aa", Some("Study".into())).await.unwrap();
        assert_eq!(renamed.name.as_deref(), Some("Study"));

        let set = registry.set("aa", SetLightRequest::default()).await;
        assert!(matches!(set, Err(CoreError::NoAddress(label)) if label == "Study"));

        registry.remove("aa").await.unwrap();
        assert!(matches!(
            registry.get("aa").await,
            Err(CoreError::UnknownLight(_))
        ));
    }

    #[test]
    fn saved_lights_without_address_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lights.json");
        std::fs::write(
            &path,
            r#"{"version":1,"lights":[
                {"ip":"192.0.2.10","mac":"a0b1c2d3e4f2","name":null},
                {"ip":null,"mac":"a0b1c2d3e4f1","name":"Desk"}
            ]}"#,
        )
        .unwrap();

        let registry = LightRegistry::open(Some(StateStore::new(&path)));

        let lights = registry.inner.try_read().unwrap();
        assert_eq!(lights.len(), 2);
        assert_eq!(named(&lights, "Desk").ip, None);
    }

    #[test]
    fn saved_macs_are_normalized_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lights.json");
        std::fs::write(
            &path,
            r#"{"version":1,"lights":[
                {"ip":"192.0.2.10","mac":"A0:B1:C2:D3:E4:F1","name":"Desk"},
                {"ip":"192.0.2.11","mac":"junk","name":"Hall"},
                {"ip":null,"mac":"junk","name":"Lost"}
            ]}"#,
        )
        .unwrap();

        let registry = LightRegistry::open(Some(StateStore::new(&path)));

        let lights = registry.inner.try_read().unwrap();
        assert_eq!(named(&lights, "Desk").mac.as_deref(), Some("a0b1c2d3e4f1"));
        // A bad MAC is dropped; the light stays known by its address.
        assert_eq!(named(&lights, "Hall").mac, None);
        // With neither a valid MAC nor an address there is nothing to keep.
        assert_eq!(lights.len(), 2);
    }

    /// A bulb that receives commands but never answers must fail fast with
    /// `Timeout`, not wait out the library's multi-second retry loop.
    /// Linux only: it binds a silent socket on 127.0.0.2, which other
    /// platforms may not route.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn silent_bulb_command_times_out() {
        let ip: Ipv4Addr = "127.0.0.2".parse().unwrap();
        let _silent = std::net::UdpSocket::bind((ip, 38899)).expect("bind silent bulb");
        let light = Light::new(ip, None);

        let started = std::time::Instant::now();
        let result = with_command_timeout(ip, light.set_power(&PowerMode::On)).await;

        assert!(matches!(result, Err(CoreError::Timeout(got)) if got == ip));
        assert!(started.elapsed() < COMMAND_TIMEOUT + Duration::from_millis(500));
    }

    #[test]
    fn corrupt_state_file_is_moved_aside_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lights.json");
        std::fs::write(&path, "{ not json").unwrap();

        let registry = LightRegistry::open(Some(StateStore::new(&path)));

        assert!(registry.inner.try_read().unwrap().is_empty());
        assert!(registry.store.is_some(), "a fresh file can still be saved");
        let kept: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|item| item.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(kept.len(), 1);
        assert!(kept[0].starts_with("lights.json.corrupt-"), "{kept:?}");
    }
}
