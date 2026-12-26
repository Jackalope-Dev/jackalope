//! Pairing without network setup: this host's attachment to the end-to-end encrypted
//! relay (`apps/relay`). Relay clients' requests run through the HTTP routes' own
//! handlers (`api::relay_request`), so a relay client can do nothing a direct one cannot.
//! Nothing is sent to the relay unless the build names one, remote access is on and the
//! person left the switch on.

use super::*;
use jackalope_relay::{HostControl, HostKeys, HostOptions, HostState, RelayOffer};

/// This host's relay identity, a protected record beside the remote settings.
const IDENTITY_FILE: &str = "remote-relay.bin";
/// How long a relay pairing's verification code stays on the Devices page.
const VERIFICATION_SHOWN: Duration = Duration::from_secs(600);

#[derive(Default)]
pub(super) struct Runtime {
    /// The relay this build is configured with. `None` hides the feature.
    url: Option<String>,
    keys: Option<Arc<HostKeys>>,
    /// The running attachment; dropping it disconnects.
    control: Option<HostControl>,
    error: Option<String>,
    verified: Option<Verified>,
}
/// The last device that paired through the relay and the code its session showed.
struct Verified {
    device: String,
    code: String,
    at: Instant,
}
impl Runtime {
    pub(super) fn new(url: Option<String>) -> Self {
        Self {
            url,
            ..Default::default()
        }
    }
    /// Whether a phone can pair through the relay right now.
    pub(super) fn ready(&self) -> bool {
        self.control.is_some() && self.keys.is_some()
    }
    pub(super) fn stop(&mut self) {
        self.control = None;
    }
}

/// The relay origin from `plugins.jackalope.relayUrl`. Debug builds read
/// `JACKALOPE_RELAY_URL` first, so a local relay needs no configuration edit. Release
/// builds accept `wss://` only.
pub(super) fn configured(app: &AppHandle) -> Option<String> {
    let built = app
        .config()
        .plugins
        .0
        .get("jackalope")
        .and_then(|config| config.get("relayUrl"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let value = if cfg!(debug_assertions) {
        std::env::var("JACKALOPE_RELAY_URL").ok().or(built)
    } else {
        built
    };
    value.and_then(|value| jackalope_relay::relay_base(value.trim()).ok())
}

fn identity(settings: &std::path::Path) -> Result<Arc<HostKeys>, String> {
    let path = settings.with_file_name(IDENTITY_FILE);
    if let Some(record) = account_storage::read(&path)? {
        let keys = HostKeys::from_stored(&record);
        // The record holds both private keys; it is not left in freed memory.
        let mut record = record;
        record.fill(0);
        // A record that no longer parses cannot serve the phones paired through it
        // either, so a new identity replaces it.
        if let Ok(keys) = keys {
            return Ok(Arc::new(keys));
        }
    }
    let keys = HostKeys::generate()
        .map_err(|_| "A relay identity could not be created. Try again.".to_string())?;
    account_storage::write(&path, &keys.to_stored())?;
    Ok(Arc::new(keys))
}

/// Starts or stops the attachment to match the settings. Called whenever they change.
pub(super) fn sync(service: &RemoteAccess) {
    let mut inner = service.inner.lock().unwrap();
    let Some(url) = inner.relay.url.clone() else {
        return;
    };
    // A setup that has not shared this computer yet starts with the relay on; one that
    // already pairs another way keeps doing so until the person turns it on.
    if inner.config.relay_enabled.is_none() && inner.error.is_none() {
        let mut config = inner.config.clone();
        config.relay_enabled = Some(!config.enabled);
        if service.save(&config).is_ok() {
            inner.config = config;
        }
    }
    if !inner.config.enabled || inner.config.relay_enabled != Some(true) {
        inner.relay.stop();
        return;
    }
    if inner.relay.control.is_some() {
        return;
    }
    let keys = match inner.relay.keys.clone() {
        Some(keys) => keys,
        None => match identity(&service.path) {
            Ok(keys) => keys,
            Err(error) => {
                inner.relay.error = Some(error);
                return;
            }
        },
    };
    inner.relay.keys = Some(keys.clone());
    inner.relay.error = None;
    let handler = service.clone();
    let (control, attachment) = jackalope_relay::host(
        HostOptions::new(url, keys),
        Arc::new(move |request| Box::pin(api::relay_request(handler.clone(), request))),
    );
    tauri::async_runtime::spawn(attachment);
    inner.relay.control = Some(control);
}

/// The `relay` part of `remote_status`: null when this build has no relay.
pub(super) fn status(inner: &Inner) -> Value {
    let relay = &inner.relay;
    if relay.url.is_none() {
        return Value::Null;
    }
    let enabled = inner.config.relay_enabled == Some(true);
    let (state, detail) = match relay.control.as_ref().map(HostControl::state) {
        _ if !enabled => ("off", None),
        Some(HostState::Connected) => ("connected", None),
        Some(HostState::Connecting) => ("connecting", None),
        Some(HostState::Reconnecting { reason }) => ("reconnecting", Some(reason)),
        Some(HostState::Stopped) | None => ("off", relay.error.clone()),
    };
    let verified = relay
        .verified
        .as_ref()
        .filter(|verified| verified.at.elapsed() < VERIFICATION_SHOWN)
        .map(|verified| json!({"device": verified.device, "code": verified.code}));
    json!({"enabled": enabled, "state": state, "detail": detail, "verified": verified})
}

/// A pairing link carrying a relay offer: the relay, this host's id and Noise key, and
/// the one-time code, all in the fragment.
pub(super) fn pairing_link(inner: &Inner, code: &str, valid_for: Duration) -> Option<String> {
    let relay = &inner.relay;
    if !relay.ready() {
        return None;
    }
    let keys = relay.keys.as_ref()?;
    let origin = &inner.config.public_origin;
    let expires = chrono::Utc::now().timestamp_millis() + valid_for.as_millis() as i64;
    let offer = RelayOffer {
        v: 1,
        relay: relay.url.clone()?,
        host_id: keys.host_id().to_owned(),
        host_key: jackalope_relay::proto::to_base64url(keys.noise_public_key()),
        code: Some(code.to_owned()),
        name: None,
        direct: (!origin.is_empty()).then(|| vec![origin.clone()]),
        expires_at: Some(expires),
    };
    let encoded = offer.encode().ok()?;
    Some(format!("jackalope://pair#p={encoded}"))
}

/// Records the code a relay session showed when it paired `device_id`, for the person to
/// compare with their phone.
pub(super) fn paired(service: &RemoteAccess, device_id: &str, code: &str) {
    let mut inner = service.inner.lock().unwrap();
    let Some(device) = inner.config.devices.iter().find(|d| d.id == device_id) else {
        return;
    };
    inner.relay.verified = Some(Verified {
        device: device.name.clone(),
        code: code.to_owned(),
        at: Instant::now(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_without_a_relay_reports_none_and_offers_no_relay_link() {
        let inner = Inner {
            config: Config::default(),
            pairing: None,
            error: None,
            stop: None,
            listener: None,
            relay: Runtime::default(),
        };
        assert!(status(&inner).is_null());
        assert!(pairing_link(&inner, "code", Duration::from_secs(300)).is_none());
    }

    #[test]
    fn a_configured_relay_is_off_until_enabled_and_never_reports_keys() {
        let mut inner = Inner {
            config: Config::default(),
            pairing: None,
            error: None,
            stop: None,
            listener: None,
            relay: Runtime::new(Some("wss://relay.example".into())),
        };
        assert_eq!(status(&inner)["state"], "off");
        assert_eq!(status(&inner)["enabled"], false);
        inner.config.relay_enabled = Some(true);
        inner.relay.keys = Some(Arc::new(HostKeys::generate().unwrap()));
        let reported = status(&inner);
        assert_eq!(reported["enabled"], true);
        assert_eq!(
            reported["state"], "off",
            "not attached without remote access"
        );
        assert_eq!(
            reported.as_object().unwrap().len(),
            4,
            "only enabled, state, detail and verified"
        );
        assert!(
            pairing_link(&inner, "code", Duration::from_secs(300)).is_none(),
            "no relay link while the host is not attached"
        );
    }
}
