//! Rust port of laravel-notification-channels/microsoft-teams: Microsoft Teams notification channel using Adaptive Cards over incoming webhooks.
//!
//! Community package, not affiliated with Laravel.
//!
//! Upstream: <https://github.com/laravel-notification-channels/microsoft-teams>
//!
//! ```
//! assert_eq!(laravel_rust_microsoft_teams::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod channel;
mod config;
mod provider;
mod service;
pub mod testing;
mod transport;

pub use channel::{MicrosoftTeamsChannel, MicrosoftTeamsDelivery, MicrosoftTeamsRoute, MicrosoftTeamsTarget};
pub use config::{ConfigError, MicrosoftTeamsConfig};
pub use laravel_rust_microsoft_teams_core::*;
pub use provider::MicrosoftTeamsServiceProvider;
pub use service::{MicrosoftTeams, MicrosoftTeamsClient};
pub use transport::MicrosoftTeamsTransport;

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_microsoft_teams::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
