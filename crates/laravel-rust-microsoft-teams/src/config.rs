use std::{collections::BTreeMap, fmt};

use laravel::config::{Env, Section};
use laravel::time::ExactDuration;
use laravel_rust_microsoft_teams_core::{HostPattern, WebhookUrl};

fn read_webhook(env: &Env) -> Option<String> {
    ["TEAMS_WEBHOOK_URL", "MICROSOFT_TEAMS_WEBHOOK_URL"]
        .into_iter()
        .find_map(|key| env.get::<String>(key).filter(|value| !value.trim().is_empty()))
}

fn read_hosts(env: &Env) -> Option<Vec<String>> {
    env.get::<String>("TEAMS_ALLOWED_HOSTS")
        .filter(|value| !value.trim().is_empty())
        .map(|value| value.split(',').map(|host| host.trim().to_owned()).collect())
}

/// Teams settings corresponding to PHP's `config/services.php` webhook configuration.
///
/// ```
/// use laravel_rust_microsoft_teams::MicrosoftTeamsConfig;
/// let _builder = laravel::Application::configure().with_config(|config, _| {
///     config.section_mut::<MicrosoftTeamsConfig>().allowed_hosts = vec!["*.webhook.office.com".into()];
/// });
/// ```
#[derive(Clone, Section)]
#[non_exhaustive]
pub struct MicrosoftTeamsConfig {
    /// Default URL from `TEAMS_WEBHOOK_URL`, with `MICROSOFT_TEAMS_WEBHOOK_URL` as fallback.
    #[env(with = read_webhook)]
    pub webhook_url: Option<String>,
    /// Named webhook URLs, set in code through the application's configuration callback.
    pub webhooks: BTreeMap<String, String>,
    /// Optional comma-separated host allowlist from `TEAMS_ALLOWED_HOSTS`.
    #[env(with = read_hosts)]
    pub allowed_hosts: Vec<String>,
    /// Total request timeout in seconds from `TEAMS_TIMEOUT` (30 by default).
    #[env("TEAMS_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,
    /// Connection timeout in seconds from `TEAMS_CONNECT_TIMEOUT` (10 by default).
    #[env("TEAMS_CONNECT_TIMEOUT", seconds, default = 10)]
    pub connect_timeout: ExactDuration,
}

impl fmt::Debug for MicrosoftTeamsConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MicrosoftTeamsConfig")
            .field("webhook_url", &self.webhook_url.as_ref().map(|_| "[redacted]"))
            .field("webhooks", &self.webhooks.keys().collect::<Vec<_>>())
            .field("allowed_host_count", &self.allowed_hosts.len())
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .finish()
    }
}

impl MicrosoftTeamsConfig {
    /// Validates the settings for PHP's `MicrosoftTeams` service.
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.validate_timeouts()?;
        self.allowed_host_patterns()?;
        self.default_webhook()?;
        self.named_webhooks()?;
        Ok(())
    }

    /// Parses the default URL used in place of PHP's configured notifiable route.
    pub fn default_webhook(&self) -> Result<Option<WebhookUrl>, ConfigError> {
        self.webhook_url
            .as_ref()
            .map(|url| WebhookUrl::parse(url.as_str()).map_err(|_| ConfigError::DefaultWebhook))
            .transpose()
    }

    /// Parses the URLs from PHP-style named webhook settings.
    pub fn named_webhooks(&self) -> Result<BTreeMap<String, WebhookUrl>, ConfigError> {
        self.webhooks
            .iter()
            .map(|(name, url)| {
                let webhook = WebhookUrl::parse(url.as_str()).map_err(|_| ConfigError::NamedWebhook)?;
                Ok((name.clone(), webhook))
            })
            .collect()
    }

    /// Parses the optional host policy for PHP's `MicrosoftTeams::send()` equivalent.
    pub fn allowed_host_patterns(&self) -> Result<Vec<HostPattern>, ConfigError> {
        self.allowed_hosts
            .iter()
            .map(|host| HostPattern::parse(host).map_err(|_| ConfigError::AllowedHosts))
            .collect()
    }

    pub(crate) fn validate_timeouts(&self) -> Result<(), ConfigError> {
        if self.timeout.is_zero() || self.connect_timeout.is_zero() {
            return Err(ConfigError::Timeout);
        }
        Ok(())
    }
}

/// A configuration failure for PHP's `MicrosoftTeams` service. Messages contain no URL values.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The configured default webhook is invalid.
    #[error("TEAMS_WEBHOOK_URL or MICROSOFT_TEAMS_WEBHOOK_URL is invalid.")]
    DefaultWebhook,
    /// A named webhook is invalid.
    #[error("A configured Microsoft Teams named webhook is invalid.")]
    NamedWebhook,
    /// The requested named webhook is absent.
    #[error("The requested Microsoft Teams named webhook is not configured.")]
    UnknownWebhook,
    /// A host pattern is invalid.
    #[error("TEAMS_ALLOWED_HOSTS contains an invalid host pattern.")]
    AllowedHosts,
    /// A timeout is zero.
    #[error("TEAMS_TIMEOUT and TEAMS_CONNECT_TIMEOUT must be greater than zero.")]
    Timeout,
    /// The HTTP client could not be initialized.
    #[error("Could not build the Microsoft Teams HTTP client.")]
    Transport,
}
