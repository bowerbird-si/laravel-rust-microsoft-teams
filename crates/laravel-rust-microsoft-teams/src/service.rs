use std::{
    collections::BTreeMap,
    fmt,
    sync::{Arc, Mutex},
};

use laravel_rust_microsoft_teams_core::{
    Client, Error, HostPattern, MicrosoftTeamsAdaptiveCard, SendResponse, WebhookUrl,
};
use serde_json::Value;

use crate::{ConfigError, MicrosoftTeamsConfig, MicrosoftTeamsTransport, testing::FakeState};

/// The concrete client behind PHP's `MicrosoftTeams` service equivalent.
pub type MicrosoftTeamsClient = Client<MicrosoftTeamsTransport>;

struct Settings {
    client: MicrosoftTeamsClient,
    default: Option<WebhookUrl>,
    named: BTreeMap<String, WebhookUrl>,
    allowed_hosts: Vec<HostPattern>,
}

impl Settings {
    fn new(config: &MicrosoftTeamsConfig) -> Result<Self, ConfigError> {
        let default = config.default_webhook()?;
        let named = config.named_webhooks()?;
        let allowed_hosts = config.allowed_host_patterns()?;
        let mut client = Client::new(MicrosoftTeamsTransport::new(config)?);
        if !allowed_hosts.is_empty() {
            client = client.with_allowed_hosts(allowed_hosts.clone());
        }
        Ok(Self {
            client,
            default,
            named,
            allowed_hosts,
        })
    }
}

/// Laravel singleton corresponding to PHP's `MicrosoftTeams` webhook service.
///
/// ```no_run
/// use laravel_rust_microsoft_teams::{MicrosoftTeams, MicrosoftTeamsAdaptiveCard};
/// # async fn example() -> laravel::Result<()> {
/// let teams = laravel::resolve::<MicrosoftTeams>().await?;
/// teams.send_named("alerts", &MicrosoftTeamsAdaptiveCard::create().title("Deployment")).await?;
/// # Ok(()) }
/// ```
#[derive(Clone)]
pub struct MicrosoftTeams {
    settings: Arc<Result<Settings, ConfigError>>,
    pub(crate) fake: Arc<Mutex<Option<Arc<FakeState>>>>,
}

impl fmt::Debug for MicrosoftTeams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MicrosoftTeams")
            .field("config_error", &self.config_error())
            .finish_non_exhaustive()
    }
}

impl MicrosoftTeams {
    /// Constructs the service from its PHP-style webhook configuration.
    pub fn from_config(config: &MicrosoftTeamsConfig) -> Self {
        Self {
            settings: Arc::new(Settings::new(config)),
            fake: Arc::default(),
        }
    }

    /// Returns the live client for PHP's `MicrosoftTeams::send()` equivalent.
    ///
    /// Direct calls on this client always use the live transport.
    pub fn client(&self) -> Result<&MicrosoftTeamsClient, ConfigError> {
        Ok(&self.settings()?.client)
    }

    /// Returns any failure initializing the PHP-style webhook settings.
    pub fn config_error(&self) -> Option<&ConfigError> {
        self.settings.as_ref().as_ref().err()
    }

    /// Checks the PHP-style webhook settings at boot. The default webhook is optional.
    pub fn check(&self) -> Result<(), ConfigError> {
        self.settings().map(|_| ())
    }

    /// Returns the default webhook for the PHP-style configured route, when present.
    pub fn default_webhook(&self) -> Result<Option<WebhookUrl>, ConfigError> {
        Ok(self.settings()?.default.clone())
    }

    /// Looks up a webhook in the PHP-style named configuration.
    pub fn named_webhook(&self, name: &str) -> Result<WebhookUrl, ConfigError> {
        self.settings()?
            .named
            .get(name)
            .cloned()
            .ok_or(ConfigError::UnknownWebhook)
    }

    /// Sends to the destination on the card, as set by PHP's `MicrosoftTeamsAdaptiveCard::to()`.
    ///
    /// A card without a destination returns [`Error::WebhookUrlMissing`].
    pub async fn send(&self, card: &MicrosoftTeamsAdaptiveCard) -> laravel::Result<SendResponse> {
        self.send_to(card.webhook_url().ok_or(Error::WebhookUrlMissing)?, card)
            .await
    }

    /// Sends to an explicit destination, like PHP's `MicrosoftTeams::send($url, $data)`.
    pub async fn send_to(
        &self,
        webhook: &WebhookUrl,
        card: &MicrosoftTeamsAdaptiveCard,
    ) -> laravel::Result<SendResponse> {
        self.send_payload(webhook, &card.to_value(), None).await
    }

    /// Sends to a named destination from PHP-style webhook configuration.
    pub async fn send_named(
        &self,
        name: &str,
        card: &MicrosoftTeamsAdaptiveCard,
    ) -> laravel::Result<SendResponse> {
        let webhook = self.named_webhook(name)?;
        self.send_payload(&webhook, &card.to_value(), Some(name)).await
    }

    fn settings(&self) -> Result<&Settings, ConfigError> {
        self.settings.as_ref().as_ref().map_err(Clone::clone)
    }

    pub(crate) async fn send_payload(
        &self,
        webhook: &WebhookUrl,
        payload: &Value,
        name: Option<&str>,
    ) -> laravel::Result<SendResponse> {
        let settings = self.settings()?;
        let fake = self
            .fake
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(fake) = fake {
            if !settings.allowed_hosts.is_empty() && !webhook.matches_allowed_hosts(&settings.allowed_hosts) {
                return Err(Error::DisallowedHost.into());
            }
            return Ok(fake.send(webhook, payload, name)?);
        }
        Ok(settings.client.send_payload(webhook, payload).await?)
    }
}
