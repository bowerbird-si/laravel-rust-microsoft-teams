//! Rust port of laravel-notification-channels/microsoft-teams: microsoft Teams notification channel using Adaptive Cards over incoming webhooks.
//!
//! Upstream: <https://github.com/laravel-notification-channels/microsoft-teams>
//!
//! ```
//! assert_eq!(laravel_rust_microsoft_teams::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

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
