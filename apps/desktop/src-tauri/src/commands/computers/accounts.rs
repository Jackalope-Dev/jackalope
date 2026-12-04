//! Connections to the compute providers a person brings their own account to.
//!
//! Each provider module implements [`Account`] beside its
//! [`Provider`](super::Provider): how it is connected (an API token, an OAuth
//! sign-in, or the person's GitHub CLI), who is connected, and what it has
//! cost this month. Several providers can be connected and used at once.
//! Everything shared here reads a provider's [`Info`] and trait methods; no
//! code in this file names a provider except [`all`].

use super::{blocking, Size};
use crate::commands::{oauth_loopback, tasks::TaskRuntime};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};

/// How a provider's account is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Connect {
    /// A browser sign-in through [`oauth_loopback`].
    Oauth,
    /// A pasted API key or token, checked with the provider before saving.
    Token,
    /// The person's existing `gh` sign-in; nothing is saved.
    GithubCli,
}

/// The field a token provider's key is pasted into.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TokenField {
    pub label: &'static str,
    pub placeholder: &'static str,
    /// One line on what the token is and what happens to it.
    pub help: &'static str,
    /// Where the person gets a token.
    pub url: &'static str,
    pub url_label: &'static str,
    /// Pasted values refused before anything is sent: tokens for another service.
    pub refuse: Option<TokenRefusal>,
}

/// Prefixes of credentials that look right but belong to another service,
/// with what to tell the person. The app checks them as the token is pasted,
/// and [`Account::set_token`] again before any request.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TokenRefusal {
    pub prefixes: &'static [&'static str],
    pub message: &'static str,
}

impl TokenRefusal {
    /// The message when `token` starts with a refused prefix.
    pub fn check(&self, token: &str) -> Result<(), String> {
        let token = token.trim();
        if self.prefixes.iter().any(|prefix| token.starts_with(prefix)) {
            return Err(self.message.into());
        }
        Ok(())
    }
}

/// What a provider is, before anything is connected.
pub(crate) struct Info {
    pub id: &'static str,
    pub label: &'static str,
    pub connect: Connect,
    /// One line on what its computers are.
    pub pitch: &'static str,
    /// List prices in one line. Static: no provider reports them.
    pub pricing: &'static str,
    pub regions: &'static str,
    pub sizes: &'static [Size],
    /// The size a computer gets when none was chosen.
    pub default_size: Option<&'static str>,
    pub token: Option<TokenField>,
    /// Whether this version can create computers there yet.
    pub creates_computers: bool,
}

/// Who is connected, as a provider module reports it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Connection {
    pub connected: bool,
    /// The account or organization, when the provider names it.
    pub account: Option<String>,
    /// What is missing or wrong, in the person's terms.
    pub detail: Option<String>,
    /// A command that fixes `detail`, for the person to run in a terminal.
    pub command: Option<String>,
}

impl Connection {
    pub fn connected(account: Option<String>) -> Self {
        Self {
            connected: true,
            account,
            ..Default::default()
        }
    }

    pub fn problem(detail: impl Into<String>) -> Self {
        Self {
            detail: Some(detail.into()),
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: &'static str,
    pub label: &'static str,
    pub connect: Connect,
    pub connected: bool,
    pub account: Option<String>,
    pub detail: Option<String>,
    pub command: Option<String>,
    /// How many saved computers use this provider.
    pub computers: u32,
    pub pitch: &'static str,
    pub pricing: &'static str,
    pub regions: &'static str,
    pub sizes: &'static [Size],
    pub default_size: Option<&'static str>,
    pub token: Option<TokenField>,
    pub creates_computers: bool,
    /// Each computer is made from a repository chosen for it ([`Account::repositories`]).
    pub repository: bool,
}

/// A repository a computer can be made from.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    /// `owner/name`.
    pub name: String,
    pub private: bool,
    pub description: Option<String>,
    /// When it was last pushed to, as the provider reports it.
    pub pushed_at: Option<String>,
}

/// This month's spend in US dollars, overall and by computer id.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub total_usd: f64,
    /// The first day the total covers, as `YYYY-MM-DD` (UTC).
    pub period_start: String,
    pub computers: BTreeMap<String, f64>,
}

pub(crate) fn month_start() -> String {
    chrono::Utc::now().format("%Y-%m-01").to_string()
}

/// A provider's account. Methods block and are bounded, like [`super::Provider`]'s.
pub(crate) trait Account: Send + Sync {
    fn info(&self) -> &'static Info;
    /// The connection as saved on this device. It may ask the provider when
    /// that is the only way to know, and then remembers the answer briefly.
    fn view(&self, root: &Path) -> ProviderView;
    /// [`Account::view`] asked of the provider again, after the person changed
    /// something outside Jackalope.
    fn check(&self, root: &Path) -> ProviderView {
        self.view(root)
    }
    /// Forgets the connection, revoking it where the provider allows. Called
    /// only when no saved computer uses the provider.
    fn disconnect(&self, root: &Path) -> Result<(), String>;
    /// This month's spend; `None` when the provider has no billing API.
    fn usage(&self, root: &Path) -> Result<Option<Usage>, String>;
    /// Saves a pasted token after the provider accepts it ([`Connect::Token`]).
    fn set_token(&self, _root: &Path, _token: &str) -> Result<(), String> {
        Err(format!(
            "{} does not connect with a token.",
            self.info().label
        ))
    }
    /// Whether each computer is made from one of the person's repositories,
    /// chosen when it is created.
    fn chooses_repository(&self) -> bool {
        false
    }
    /// The repositories a computer can be made from, most recently pushed first.
    fn repositories(&self, _root: &Path) -> Result<Vec<Repository>, String> {
        Err(format!(
            "{} computers are not made from a repository.",
            self.info().label
        ))
    }
    /// The OAuth client to sign in through ([`Connect::Oauth`]).
    fn oauth(&self) -> Option<&'static oauth_loopback::Client> {
        None
    }
    /// Saves a finished sign-in's grant ([`Connect::Oauth`]).
    fn signed_in(&self, _root: &Path, _tokens: oauth_loopback::Tokens) -> Result<(), String> {
        Err(format!(
            "{} does not connect with a sign-in.",
            self.info().label
        ))
    }
}

/// Every provider with an account, in the order people see them.
pub(crate) fn all() -> [&'static dyn Account; 4] {
    [
        &super::agent37::Agent37,
        &super::boat::Boat,
        &super::codespaces::Codespaces,
        &super::sprites::Sprites,
    ]
}

pub(crate) fn account(id: &str) -> Result<&'static dyn Account, String> {
    all()
        .into_iter()
        .find(|account| account.info().id == id)
        .ok_or_else(|| "This compute provider needs a newer Jackalope.".into())
}

fn computers(root: &Path, id: &str) -> u32 {
    super::list(root)
        .map(|computers| computers.iter().filter(|c| c.provider == id).count() as u32)
        .unwrap_or_default()
}

/// A provider's view from its static description and its connection.
pub(crate) fn view(info: &'static Info, root: &Path, connection: Connection) -> ProviderView {
    ProviderView {
        id: info.id,
        label: info.label,
        connect: info.connect,
        connected: connection.connected,
        account: connection.account,
        detail: connection.detail,
        command: connection.command,
        computers: computers(root, info.id),
        pitch: info.pitch,
        pricing: info.pricing,
        regions: info.regions,
        sizes: info.sizes,
        default_size: info.default_size,
        token: info.token,
        creates_computers: info.creates_computers,
        repository: account(info.id).is_ok_and(|account| account.chooses_repository()),
    }
}

/// What a disconnected provider answers to anything that needs its account.
pub(crate) fn connect_first(info: &Info) -> String {
    format!("Connect {} in Settings → Computers.", info.label)
}

/// What a connected provider answers until this version can create its computers.
pub(crate) fn not_available_yet(info: &Info) -> String {
    format!(
        "{} computers are not available in this version of Jackalope yet.",
        info.label
    )
}

/// Forgets a provider's connection unless a saved computer still uses it.
pub(crate) fn disconnect(root: &Path, account: &dyn Account) -> Result<(), String> {
    let info = account.info();
    // An unreadable index must not let a connection its computers need be removed.
    let using = super::list(root)?
        .iter()
        .filter(|computer| computer.provider == info.id)
        .count();
    if using > 0 {
        return Err(format!(
            "Delete your {} {} before disconnecting.",
            info.label,
            if using == 1 { "computer" } else { "computers" }
        ));
    }
    account.disconnect(root)
}

#[tauri::command]
pub async fn computer_providers(
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Vec<ProviderView>, String> {
    let root = state.computers_root();
    blocking(move || Ok(all().iter().map(|account| account.view(&root)).collect())).await
}

/// Asks the provider about the connection again.
#[tauri::command]
pub async fn computer_provider_check(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ProviderView, String> {
    let root = state.computers_root();
    blocking(move || Ok(account(&id)?.check(&root))).await
}

#[tauri::command]
pub async fn computer_provider_usage(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Option<Usage>, String> {
    let root = state.computers_root();
    blocking(move || account(&id)?.usage(&root)).await
}

/// The repositories a computer on this provider can be made from.
#[tauri::command]
pub async fn computer_provider_repositories(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Vec<Repository>, String> {
    let root = state.computers_root();
    blocking(move || account(&id)?.repositories(&root)).await
}

/// Saves a pasted token after the provider accepts it, or disconnects when
/// `token` is empty.
#[tauri::command]
pub async fn computer_provider_token(
    id: String,
    token: Option<String>,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ProviderView, String> {
    let root = state.computers_root();
    blocking(move || {
        let account = account(&id)?;
        match token.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(token) => account.set_token(&root, token)?,
            None => disconnect(&root, account)?,
        }
        Ok(account.view(&root))
    })
    .await
}

fn oauth_client(id: &str) -> Result<&'static oauth_loopback::Client, String> {
    let account = account(id)?;
    account
        .oauth()
        .ok_or_else(|| format!("{} does not connect with a sign-in.", account.info().label))
}

/// Prepares a sign-in and returns the consent page address to open.
#[tauri::command]
pub async fn computer_provider_oauth_begin(id: String) -> Result<String, String> {
    oauth_loopback::begin(oauth_client(&id)?).await
}

/// Waits for the browser to return, then saves the grant.
#[tauri::command]
pub async fn computer_provider_oauth_complete(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ProviderView, String> {
    let tokens = oauth_loopback::complete(oauth_client(&id)?).await?;
    let root = state.computers_root();
    blocking(move || {
        let account = account(&id)?;
        account.signed_in(&root, tokens)?;
        Ok(account.view(&root))
    })
    .await
}

#[tauri::command]
pub async fn computer_provider_oauth_cancel(id: String) -> Result<(), String> {
    oauth_loopback::cancel(oauth_client(&id)?);
    Ok(())
}

#[tauri::command]
pub async fn computer_provider_disconnect(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ProviderView, String> {
    let root = state.computers_root();
    blocking(move || {
        let account = account(&id)?;
        disconnect(&root, account)?;
        Ok(account.view(&root))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::computers::{provider, Computer, ComputerSettings};
    use std::path::PathBuf;

    fn root() -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("jackalope-accounts-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn save(root: &Path, providers: &[&str]) {
        let computers: Vec<Computer> = providers
            .iter()
            .enumerate()
            .map(|(index, provider)| Computer {
                id: format!("c{index}"),
                name: format!("Computer {index}"),
                owner_kind: "bot".into(),
                owner_id: format!("b{index}"),
                provider: (*provider).into(),
                machine_id: None,
                decisions: String::new(),
                created_at: String::new(),
                last_used_at: None,
                settings: ComputerSettings::default(),
            })
            .collect();
        std::fs::write(
            root.join("computers.json"),
            serde_json::to_vec(&serde_json::json!({ "computers": computers })).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn every_account_is_a_registered_provider_with_complete_details() {
        let ids: Vec<&str> = all().iter().map(|account| account.info().id).collect();
        assert_eq!(ids, ["agent37", "boat", "github-codespaces", "fly-sprites"]);
        for each in all() {
            let info = each.info();
            let provider = provider(info.id).expect(info.id);
            assert_eq!(provider.label(), info.label);
            assert_eq!(provider.capabilities().resources, info.sizes);
            assert!(!info.pitch.is_empty() && !info.pricing.is_empty() && !info.regions.is_empty());
            assert_eq!(info.token.is_some(), info.connect == Connect::Token);
            assert_eq!(each.oauth().is_some(), info.connect == Connect::Oauth);
            if let Some(default) = info.default_size {
                assert!(info.sizes.iter().any(|size| size.id == default));
            }
            for size in info.sizes {
                assert!(size.usd_per_hour > 0.0 && size.cpus > 0 && size.memory_gb > 0);
            }
            assert_eq!(account(info.id).unwrap().info().id, info.id);
        }
        assert!(account("local-docker").is_err());
        assert!(account("some-cloud")
            .err()
            .unwrap()
            .contains("newer Jackalope"));
    }

    #[test]
    fn views_count_the_computers_using_each_provider() {
        let root = root();
        save(&root, &["agent37", "agent37", "boat", "local-docker"]);
        let agent37 = account("agent37").unwrap().view(&root);
        assert_eq!(agent37.computers, 2);
        assert!(!agent37.connected);
        assert_eq!(agent37.connect, Connect::Token);
        assert_eq!(account("boat").unwrap().view(&root).computers, 1);
        assert_eq!(account("fly-sprites").unwrap().view(&root).computers, 0);
        let json = serde_json::to_value(&agent37).unwrap();
        assert_eq!(json["connect"], "token");
        assert_eq!(json["sizes"][0]["usdPerHour"], 0.0068);
        assert_eq!(json["sizes"][0]["memoryGb"], 4);
        assert_eq!(json["defaultSize"], "2x4");
        assert_eq!(json["createsComputers"], true);
        assert_eq!(json["token"]["urlLabel"], "Get a key from Agent37");
    }

    #[test]
    fn a_provider_in_use_cannot_be_disconnected() {
        let root = root();
        save(&root, &["boat", "fly-sprites", "fly-sprites"]);
        assert_eq!(
            disconnect(&root, account("boat").unwrap()).unwrap_err(),
            "Delete your Boat computer before disconnecting."
        );
        assert_eq!(
            disconnect(&root, account("fly-sprites").unwrap()).unwrap_err(),
            "Delete your Fly.io Sprites computers before disconnecting."
        );
        // An unreadable index is left alone and blocks the disconnect.
        std::fs::write(root.join("computers.json"), b"{not json").unwrap();
        assert!(disconnect(&root, account("boat").unwrap()).is_err());
    }

    #[test]
    fn accounts_refuse_connections_of_another_kind() {
        let root = root();
        assert_eq!(
            account("boat").unwrap().set_token(&root, "x").unwrap_err(),
            "Boat does not connect with a token."
        );
        assert_eq!(
            oauth_client("fly-sprites").err().unwrap(),
            "Fly.io Sprites does not connect with a sign-in."
        );
        assert_eq!(oauth_client("boat").unwrap().name, "boat");
    }

    #[test]
    fn disconnected_providers_say_where_to_connect() {
        let root = root();
        for id in ["boat", "fly-sprites"] {
            let account = account(id).unwrap();
            let view = account.view(&root);
            assert!(!view.connected && view.account.is_none());
            assert!(!view.creates_computers);
            let computer = Computer {
                id: "c".into(),
                name: "C".into(),
                owner_kind: "bot".into(),
                owner_id: "b".into(),
                provider: id.into(),
                machine_id: None,
                decisions: String::new(),
                created_at: String::new(),
                last_used_at: None,
                settings: ComputerSettings::default(),
            };
            let provider = provider(id).unwrap();
            let expected = format!("Connect {} in Settings → Computers.", view.label);
            assert_eq!(provider.available(&root, &computer).unwrap_err(), expected);
            assert_eq!(provider.check(&root, None).unwrap_err(), expected);
            assert_eq!(account.usage(&root), Ok(None));
        }
    }
}
