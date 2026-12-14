use std::time::Duration;

/// Failure producing or delivering a Teams notification, corresponding to PHP's
/// `CouldNotSendNotification`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// PHP's missing-webhook exception from `MicrosoftTeamsAdaptiveCard::to()` or `MicrosoftTeams::send()`.
    #[error("Microsoft Teams webhook URL is required.")]
    WebhookUrlMissing,

    /// Rust URL validation for PHP's `MicrosoftTeamsAdaptiveCard::to()` rejected the destination.
    #[error("Invalid Microsoft Teams webhook URL: {0}")]
    InvalidWebhookUrl(&'static str),

    /// Rust's opt-in host policy for PHP's `MicrosoftTeams::send()` denied the destination.
    #[error("Microsoft Teams webhook host is disallowed.")]
    DisallowedHost,

    /// PHP's `microsoftTeamsRespondedWithAnError()` outcome with a filtered description.
    #[error("Microsoft Teams responded with HTTP {status}: {description}")]
    Http {
        /// The HTTP code reported by PHP's `microsoftTeamsRespondedWithAnError()` equivalent.
        status: u16,
        /// The filtered diagnostic for PHP's `microsoftTeamsRespondedWithAnError()` equivalent.
        description: String,
        /// A bounded retry delay from the response to PHP's `MicrosoftTeams::send()` equivalent.
        retry_after: Option<Duration>,
    },

    /// PHP's `couldNotCommunicateWithMicrosoftTeams()` outcome with a filtered description.
    #[error("The communication with Microsoft Teams failed: {0}")]
    Communication(String),

    /// Rust's size cap for the response to PHP's `MicrosoftTeams::send()` equivalent.
    #[error("Microsoft Teams response exceeded the size limit.")]
    ResponseTooLarge,

    /// JSON encoding failed before the POST corresponding to PHP's `MicrosoftTeams::send()`.
    #[error("Could not serialize the Microsoft Teams payload: {0}")]
    Serialization(String),
}
