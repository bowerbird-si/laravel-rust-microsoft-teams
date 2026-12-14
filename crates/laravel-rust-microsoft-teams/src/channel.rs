use std::fmt;

use laravel::notification::{self, Receives};
use laravel_rust_microsoft_teams_core::{Error, MicrosoftTeamsAdaptiveCard, WebhookUrl};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::MicrosoftTeams;

/// A notifiable's Teams destination, corresponding to PHP's `routeNotificationFor('microsoftTeams')`.
///
/// Return `Some(MicrosoftTeamsRoute::FromCard)` to allow a card without a notifiable route.
/// Returning `None` from [`Receives::route`] skips message construction entirely.
/// Named and default routes can be queued when the card carries no explicit URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum MicrosoftTeamsRoute {
    /// Use a validated webhook URL for immediate delivery. Serialization rejects this variant.
    #[serde(skip)]
    Webhook(WebhookUrl),
    /// Look up a profile from [`crate::MicrosoftTeamsConfig::webhooks`].
    Named(String),
    /// Use the configured default URL.
    Default,
    /// Use the destination on the card. A card without a destination returns an error.
    FromCard,
}

/// A card or a skipped delivery, corresponding to PHP's `toMicrosoftTeams()` result.
///
/// Pass a [`MicrosoftTeamsAdaptiveCard`] directly, or an `Option<MicrosoftTeamsAdaptiveCard>`
/// when a notification can skip Teams delivery. Serialization rejects cards with an explicit URL.
#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct MicrosoftTeamsDelivery {
    payload: Option<Value>,
    #[serde(skip)]
    webhook: Option<WebhookUrl>,
}

impl From<MicrosoftTeamsAdaptiveCard> for MicrosoftTeamsDelivery {
    fn from(card: MicrosoftTeamsAdaptiveCard) -> Self {
        Self {
            payload: Some(card.to_value()),
            webhook: card.webhook_url().cloned(),
        }
    }
}

impl From<Option<MicrosoftTeamsAdaptiveCard>> for MicrosoftTeamsDelivery {
    fn from(card: Option<MicrosoftTeamsAdaptiveCard>) -> Self {
        card.map_or(
            Self {
                payload: None,
                webhook: None,
            },
            Self::from,
        )
    }
}

impl Serialize for MicrosoftTeamsDelivery {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.webhook.is_some() {
            return Err(serde::ser::Error::custom(
                "Use a named or default Microsoft Teams route for queued delivery.",
            ));
        }
        self.payload.serialize(serializer)
    }
}

impl fmt::Debug for MicrosoftTeamsDelivery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MicrosoftTeamsDelivery")
            .field("has_card", &self.payload.is_some())
            .field("webhook", &self.webhook)
            .finish()
    }
}

/// An anonymous Teams notifiable, equivalent to PHP's `Notification::route()`.
///
/// ```
/// use laravel_rust_microsoft_teams::MicrosoftTeamsTarget;
/// let target = MicrosoftTeamsTarget::named("alerts");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicrosoftTeamsTarget(MicrosoftTeamsRoute);

impl MicrosoftTeamsTarget {
    /// Routes immediately to a webhook URL, as with PHP's `Notification::route()`.
    pub fn webhook(url: impl Into<String>) -> Result<Self, Error> {
        WebhookUrl::parse(url).map(Self::from_webhook)
    }

    /// Routes immediately to an already validated PHP-style webhook URL.
    #[must_use]
    pub fn from_webhook(url: WebhookUrl) -> Self {
        Self(MicrosoftTeamsRoute::Webhook(url))
    }

    /// Routes to a named webhook from PHP-style service configuration.
    #[must_use]
    pub fn named(name: impl Into<String>) -> Self {
        Self(MicrosoftTeamsRoute::Named(name.into()))
    }

    /// Routes to the default webhook from PHP-style service configuration.
    #[must_use]
    pub const fn default_webhook() -> Self {
        Self(MicrosoftTeamsRoute::Default)
    }

    /// Routes to the card's `to()` destination, as PHP does for an absent route.
    #[must_use]
    pub const fn from_card() -> Self {
        Self(MicrosoftTeamsRoute::FromCard)
    }
}

impl Receives<MicrosoftTeamsChannel> for MicrosoftTeamsTarget {
    fn route(&self) -> Option<MicrosoftTeamsRoute> {
        Some(self.0.clone())
    }
}

/// Sends a card through PHP's `MicrosoftTeamsChannel::send()` equivalent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MicrosoftTeamsChannel;

#[notification::channel(name = "microsoftTeams")]
impl MicrosoftTeamsChannel {
    async fn send(route: MicrosoftTeamsRoute, message: MicrosoftTeamsDelivery) -> laravel::Result<()> {
        let Some(payload) = message.payload else {
            return Ok(());
        };

        let teams = laravel::resolve::<MicrosoftTeams>().await?;
        let (webhook, name) = match (message.webhook, route) {
            (Some(webhook), _) | (None, MicrosoftTeamsRoute::Webhook(webhook)) => (webhook, None),
            (None, MicrosoftTeamsRoute::Named(name)) => (teams.named_webhook(&name)?, Some(name)),
            (None, MicrosoftTeamsRoute::Default) => {
                (teams.default_webhook()?.ok_or(Error::WebhookUrlMissing)?, None)
            }
            (None, MicrosoftTeamsRoute::FromCard) => return Err(Error::WebhookUrlMissing.into()),
        };
        teams.send_payload(&webhook, &payload, name.as_deref()).await?;
        Ok(())
    }
}
