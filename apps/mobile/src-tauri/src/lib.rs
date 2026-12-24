//! Jackalope's companion app: pairs with a desktop host's remote access and relays the
//! companion screens' actions to it. Requests leave from here, not the webview, so the
//! host sees an ordinary authenticated client rather than a cross-site browser request.
//! A host is reached at its HTTPS address, through the end-to-end encrypted relay, or
//! both (see `reach`).

#[path = "../../../desktop/src-tauri/src/commands/remote/pairing.rs"]
mod pairing;
mod reach;

use jackalope_relay::RelayOffer;
use pairing::pairing_code;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Mutex};
use tauri::{Manager, State};

/// A paired host: where it is, the token it issued and how the app names it.
#[derive(Clone, Deserialize, Serialize)]
struct Host {
    id: String,
    /// Its HTTPS address; empty when it was paired through the relay alone.
    origin: String,
    token: String,
    label: String,
    /// Its relay mailbox, when it was paired from a relay code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<reach::RelayRoute>,
}

impl Host {
    /// Whether `other` is the same computer, so pairing it again replaces this entry.
    fn same_computer(&self, other: &Host) -> bool {
        match (&self.relay, &other.relay) {
            (Some(mine), Some(theirs)) => mine.host_id == theirs.host_id,
            _ => !self.origin.is_empty() && self.origin == other.origin,
        }
    }
    fn target(&self) -> reach::Target<'_> {
        reach::Target {
            id: &self.id,
            origin: &self.origin,
            relay: self.relay.as_ref(),
            token: &self.token,
            label: &self.label,
        }
    }
}

/// What the screens see of a host: never its token or keys.
#[derive(Serialize)]
struct PublicHost {
    id: String,
    origin: String,
    label: String,
    /// Reached through the relay, with or without a direct address.
    relay: bool,
    /// Six digits the computer shows too, right after pairing through the relay.
    #[serde(skip_serializing_if = "Option::is_none")]
    verification: Option<String>,
}

impl From<&Host> for PublicHost {
    fn from(host: &Host) -> Self {
        Self {
            id: host.id.clone(),
            origin: host.origin.clone(),
            label: host.label.clone(),
            relay: host.relay.is_some(),
            verification: None,
        }
    }
}

const MAX_HOSTS: usize = 10;

struct Companion {
    path: PathBuf,
    hosts: Mutex<Vec<Host>>,
    sessions: reach::Sessions,
}

impl Companion {
    fn load(path: PathBuf) -> Self {
        let hosts = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<Host>>(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            hosts: Mutex::new(hosts),
            sessions: reach::Sessions::default(),
        }
    }

    /// Writes the host list through a temporary file, so an interrupted write never leaves
    /// a partial list. The app's data folder is private to it on Android and iOS, which
    /// keeps the tokens from other apps; the companion has no keychain plugin.
    fn save(&self, hosts: &[Host]) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec(hosts).map_err(|e| e.to_string())?;
        let temporary = self.path.with_extension("json.tmp");
        std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&temporary, &self.path).map_err(|e| {
            let _ = std::fs::remove_file(&temporary);
            e.to_string()
        })
    }

    fn host(&self, id: &str) -> Result<Host, String> {
        self.hosts
            .lock()
            .map_err(|e| e.to_string())?
            .iter()
            .find(|host| host.id == id)
            .cloned()
            .ok_or_else(|| "This host was removed from the app. Pair it again.".into())
    }
}

/// Where to pair and with which one-time code: either a pairing link
/// (`https://host/#pair=CODE`) or a computer's address with the code shown beside it,
/// which is all Remote access offers before an HTTPS address is set up. Hosts are reached
/// over HTTPS; debug builds also accept a loopback address so the app can be tried
/// against a local desktop.
fn pairing_target(address: &str, code: Option<&str>) -> Result<(String, String), String> {
    let invalid = || "Paste the pairing link, or the computer's address and code.".to_string();
    let url = url::Url::parse(address.trim()).map_err(|_| invalid())?;
    let host = url.host_str().ok_or_else(invalid)?;
    let loopback = matches!(host, "127.0.0.1" | "localhost" | "[::1]");
    let allowed = url.scheme() == "https" || (cfg!(debug_assertions) && loopback);
    if !allowed || !url.username().is_empty() || url.password().is_some() {
        return Err("Computers are reached over HTTPS. Use the https:// address.".into());
    }
    let code = match code.map(str::trim).filter(|code| !code.is_empty()) {
        Some(code) => Some(code.to_string()),
        None => url.fragment().and_then(|fragment| {
            url::form_urlencoded::parse(fragment.as_bytes())
                .find(|(key, _)| key == "pair")
                .map(|(_, value)| value.into_owned())
        }),
    }
    .and_then(|code| pairing_code(&code))
    .ok_or("Enter the pairing code from Settings → Remote access, such as ABCDE-FGHJK.")?;
    Ok((url.origin().ascii_serialization(), code))
}

/// A relay offer's first direct address this app would accept for pairing, else empty.
fn direct_origin(offer: &RelayOffer) -> String {
    offer
        .direct
        .iter()
        .flatten()
        .find_map(|address| {
            let url = url::Url::parse(address).ok()?;
            let plain = url.scheme() == "https"
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none();
            plain.then(|| url.origin().ascii_serialization())
        })
        .unwrap_or_default()
}

#[tauri::command]
fn companion_hosts(state: State<'_, Companion>) -> Result<Vec<PublicHost>, String> {
    let hosts = state.hosts.lock().map_err(|e| e.to_string())?;
    Ok(hosts.iter().map(PublicHost::from).collect())
}

/// Names a host after the computer it reports, else its address: an IP stays whole and a
/// domain keeps its first label, like "studio" for studio.tailnet.ts.net. A Mac reports its
/// Bonjour name, so "Studio.local" reads as "Studio".
fn host_label(origin: &str, computer: Option<&str>) -> String {
    let bonjour = |name: &str| {
        let cut = name.len().saturating_sub(".local".len());
        name.get(cut..)
            .filter(|suffix| suffix.eq_ignore_ascii_case(".local"))
            .map_or(name.len(), |_| cut)
    };
    if let Some(name) = computer
        .map(str::trim)
        .map(|name| &name[..bonjour(name)])
        .filter(|name| !name.is_empty())
    {
        return name.chars().take(80).collect();
    }
    match url::Url::parse(origin)
        .ok()
        .and_then(|url| url.host().map(|host| host.to_owned()))
    {
        Some(url::Host::Domain(domain)) => domain.split('.').next().unwrap_or(&domain).into(),
        Some(host) => host.to_string(),
        None => origin.into(),
    }
}

#[tauri::command]
async fn companion_pair(
    link: String,
    code: Option<String>,
    name: String,
    state: State<'_, Companion>,
) -> Result<PublicHost, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err("Use a device name up to 80 characters.".into());
    }
    // A code that carries a relay offer pairs through the relay; anything else is a
    // computer's own address.
    let offer = RelayOffer::decode(&link).ok();
    let (origin, relay, code) = match &offer {
        Some(offer) => (
            direct_origin(offer),
            Some(reach::RelayRoute::from_offer(offer)),
            String::new(),
        ),
        None => {
            let (origin, code) = pairing_target(&link, code.as_deref())?;
            (origin, None, code)
        }
    };
    let mut host = Host {
        id: String::new(),
        origin,
        token: String::new(),
        label: String::new(),
        relay,
    };
    {
        let hosts = state.hosts.lock().map_err(|e| e.to_string())?;
        if hosts.len() >= MAX_HOSTS && !hosts.iter().any(|saved| saved.same_computer(&host)) {
            return Err("Remove a host before pairing another.".into());
        }
    }
    let (response, verification) = match &offer {
        Some(offer) => {
            let (response, shown) = state.sessions.pair(offer, &name).await?;
            (response, Some(shown))
        }
        None => {
            let response = reach::direct(
                &host.origin,
                &host_label(&host.origin, None),
                pairing::PAIR_ROUTE,
                None,
                &json!({"code": code, "name": name}),
                None,
            )
            .await
            .map_err(|error| match error {
                reach::DirectError::NotSent => pairing::UNREACHABLE.to_string(),
                reach::DirectError::Failed(message) => message,
            })?;
            (response, None)
        }
    };
    let token = pairing::device_token(&response)?;
    let computer = response["computer"]
        .as_str()
        .or(offer.as_ref().and_then(|offer| offer.name.as_deref()));
    // A relay-only computer has no address to fall back on for a name.
    let label = host_label(&host.origin, computer);
    host.label = if label.is_empty() {
        "Computer".into()
    } else {
        label
    };
    host.id = response["id"]
        .as_str()
        .unwrap_or(token)
        .chars()
        .take(64)
        .collect();
    host.token = token.into();
    let mut hosts = state.hosts.lock().map_err(|e| e.to_string())?;
    let mut next = hosts.clone();
    // Pairing the same host again replaces its old entry rather than listing it twice.
    next.retain(|saved| !saved.same_computer(&host));
    next.push(host.clone());
    state.save(&next).map_err(|error| {
        format!("{error} Pair again with a new link; remove the unused device on the host.")
    })?;
    *hosts = next;
    Ok(PublicHost {
        verification,
        ..PublicHost::from(&host)
    })
}

#[tauri::command]
async fn companion_request(
    host: String,
    action: Value,
    state: State<'_, Companion>,
) -> Result<Value, String> {
    let host = state.host(&host)?;
    // A photo is larger than the host accepts on its request route.
    let route = if action["action"] == "attach" {
        pairing::ATTACH_ROUTE
    } else {
        pairing::REQUEST_ROUTE
    };
    state.sessions.send(&host.target(), route, &action).await
}

/// Tells the native layer whether the app is on screen. Relay sessions are kept only
/// while it is; each computer's next request after a return opens a new one.
#[tauri::command]
fn companion_foreground(visible: bool, state: State<'_, Companion>) {
    if !visible {
        state.sessions.close_all();
    }
}

/// Forgets a host on this phone. The host keeps the device until it is removed there.
#[tauri::command]
fn companion_forget(host: String, state: State<'_, Companion>) -> Result<(), String> {
    let mut hosts = state.hosts.lock().map_err(|e| e.to_string())?;
    let next: Vec<Host> = hosts
        .iter()
        .filter(|saved| saved.id != host)
        .cloned()
        .collect();
    state.save(&next)?;
    for removed in hosts.iter().filter(|saved| saved.id == host) {
        if let Some(route) = &removed.relay {
            state.sessions.close(&route.host_id);
        }
    }
    *hosts = next;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
    builder
        .setup(|app| {
            let path = app.path().app_data_dir()?.join("hosts.json");
            app.manage(Companion::load(path));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            companion_hosts,
            companion_pair,
            companion_request,
            companion_forget,
            companion_foreground
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Jackalope companion");
}

#[cfg(test)]
mod tests {
    use super::{direct_origin, host_label, pairing_target, Host};
    use jackalope_relay::RelayOffer;

    fn offer(direct: Option<Vec<&str>>) -> RelayOffer {
        RelayOffer {
            v: 1,
            relay: "wss://relay.example".into(),
            host_id: "nEWxV7Xsxw67PWwZA3TM6w".into(),
            host_key: "ZLEBsdC-WocEvQePmJUAH8A-jp-VIvGI3RKNmEbUhGY".into(), // gitleaks:allow (public key from the relay test vectors)
            code: Some("ABCDEFGHJK".into()),
            name: None,
            direct: direct.map(|list| list.into_iter().map(Into::into).collect()),
            expires_at: None,
        }
    }

    #[test]
    fn a_relay_offer_is_told_apart_from_a_direct_link() {
        let encoded = offer(None).encode().unwrap();
        assert!(RelayOffer::decode(&format!("jackalope://pair#p={encoded}")).is_ok());
        assert!(RelayOffer::decode(&format!("https://host.example/#pair={CODE}")).is_err());
        assert!(RelayOffer::decode("https://host.example/").is_err());
    }

    #[test]
    fn an_offer_gives_only_an_https_direct_address() {
        assert_eq!(direct_origin(&offer(None)), "");
        assert_eq!(
            direct_origin(&offer(Some(vec![
                "http://plain.example",
                "https://desk.example:8443/"
            ]))),
            "https://desk.example:8443"
        );
    }

    #[test]
    fn hosts_saved_before_the_relay_still_load_and_match_by_address() {
        let saved: Vec<Host> = serde_json::from_str(
            r#"[{"id":"a","origin":"https://desk.example","token":"t","label":"Desk"}]"#,
        )
        .unwrap();
        assert!(saved[0].relay.is_none());
        let mut again = saved[0].clone();
        again.id = "b".into();
        assert!(saved[0].same_computer(&again));
        let mut relayed = again.clone();
        relayed.origin = String::new();
        relayed.relay = Some(crate::reach::RelayRoute::from_offer(&offer(None)));
        assert!(!saved[0].same_computer(&relayed));
        let mut other = relayed.clone();
        other.id = "c".into();
        assert!(relayed.same_computer(&other));
        assert!(!serde_json::to_string(&saved).unwrap().contains("relay"));
    }

    const CODE: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn pairing_links_give_the_origin_and_code() {
        let (origin, code) =
            pairing_target(&format!("https://host.example:8443/#pair={CODE}"), None).unwrap();
        assert_eq!(origin, "https://host.example:8443");
        assert_eq!(code, CODE);
    }

    #[test]
    fn an_address_pairs_with_a_separate_code() {
        let (origin, code) = pairing_target("https://host.example/", Some(CODE)).unwrap();
        assert_eq!(origin, "https://host.example");
        assert_eq!(code, CODE);
        let (_, short) = pairing_target("https://host.example/", Some(" abcde-fghjk ")).unwrap();
        assert_eq!(short, "ABCDEFGHJK");
        let (_, misread) = pairing_target("https://host.example/", Some("O1LI2 ABCDE")).unwrap();
        assert_eq!(misread, "01112ABCDE");
    }

    #[test]
    fn pairing_needs_https_and_a_whole_code() {
        assert!(pairing_target("https://host.example/", Some("ABCDE-FGHJ")).is_err());
        assert!(pairing_target("https://host.example/", Some("ABCDE-FGHJU")).is_err());
        assert!(pairing_target(&format!("http://host.example/#pair={CODE}"), None).is_err());
        assert!(pairing_target("https://host.example/#pair=short", None).is_err());
        assert!(pairing_target("https://host.example/", None).is_err());
        assert!(pairing_target("https://host.example/", Some("short")).is_err());
        assert!(pairing_target(&format!("https://user@host.example/#pair={CODE}"), None).is_err());
        assert!(pairing_target("not a link", Some(CODE)).is_err());
    }

    #[test]
    fn host_labels_prefer_the_computer_name() {
        assert_eq!(
            host_label("https://studio.tailnet.ts.net", Some(" DESKTOP-7 ")),
            "DESKTOP-7"
        );
        assert_eq!(
            host_label("http://127.0.0.1:9473", Some("Reindeer.local")),
            "Reindeer"
        );
        assert_eq!(
            host_label("http://127.0.0.1:9473", Some("Reindeer.LOCAL")),
            "Reindeer"
        );
        assert_eq!(
            host_label("http://127.0.0.1:9473", Some("local.example")),
            "local.example"
        );
        assert_eq!(
            host_label("http://127.0.0.1:9473", Some(".local")),
            "127.0.0.1"
        );
        assert_eq!(host_label("https://studio.tailnet.ts.net", None), "studio");
        assert_eq!(host_label("http://127.0.0.1:9472", Some("")), "127.0.0.1");
    }
}
