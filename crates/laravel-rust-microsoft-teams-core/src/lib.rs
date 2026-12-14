//! Framework-free port of the PHP Microsoft Teams card builder and webhook client.
//!
//! ```
//! use laravel_rust_microsoft_teams_core::{MicrosoftTeamsAdaptiveCard, TextBlock};
//!
//! let card = MicrosoftTeamsAdaptiveCard::create()
//!     .title("Deployment complete")
//!     .push_content(TextBlock::create().text("All checks passed."));
//! assert_eq!(card.to_value()["type"], "message");
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod card;
mod client;
mod diagnostic;
mod error;
mod transport;
mod webhook;

pub use card::{
    Action, ActionOpenUrl, ContentBlock, Fact, FactSet, Icon, MicrosoftTeamsAdaptiveCard, TextBlock,
};
pub use client::{
    Client, DEFAULT_CONNECT_TIMEOUT, DEFAULT_TIMEOUT, MAX_RESPONSE_BYTES, SendResponse, parse_retry_after,
};
pub use diagnostic::{
    REDACTED, WITHHELD_DESCRIPTION, redact_webhook_url, sanitize_peer_message, sanitize_transport_message,
};
pub use error::Error;
pub use transport::{HttpMethod, HttpRequest, HttpResponse, Transport, TransportError};
pub use webhook::{DEFAULT_TEAMS_ALLOWED_HOSTS, HostPattern, WebhookUrl, is_loopback_url};
