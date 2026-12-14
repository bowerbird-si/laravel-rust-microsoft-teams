use std::borrow::Cow;
use std::fmt;
use std::net::IpAddr;

use subtle::ConstantTimeEq;
use url::{Host, Url};
use zeroize::Zeroizing;

use crate::Error;

const MAX_URL_BYTES: usize = 4096;

/// The bearer URL supplied to PHP's `MicrosoftTeamsAdaptiveCard::to()`, with validation.
///
/// ```
/// use laravel_rust_microsoft_teams_core::WebhookUrl;
/// let url = WebhookUrl::parse("https://example.test/workflows/demo?sig=synthetic")?;
/// assert_eq!(format!("{url:?}"), "WebhookUrl([redacted])");
/// # Ok::<(), laravel_rust_microsoft_teams_core::Error>(())
/// ```
#[derive(Clone)]
pub struct WebhookUrl {
    raw: Zeroizing<String>,
    host: String,
    loopback: bool,
    tail_start: usize,
}

impl WebhookUrl {
    /// Validates a URL for PHP's `MicrosoftTeamsAdaptiveCard::to()` equivalent.
    ///
    /// HTTPS is accepted, as is HTTP on a numeric loopback address. Blank input produces
    /// [`Error::WebhookUrlMissing`]. Malformed or disallowed URLs produce [`Error::InvalidWebhookUrl`].
    pub fn parse(raw: impl Into<String>) -> Result<Self, Error> {
        let raw = Zeroizing::new(raw.into());
        if raw.trim().is_empty() {
            return Err(Error::WebhookUrlMissing);
        }
        if raw.len() > MAX_URL_BYTES {
            return Err(Error::InvalidWebhookUrl("URL exceeds 4096 bytes"));
        }
        if raw.chars().any(|c| c.is_whitespace() || c.is_control()) || raw.contains(['#', '\\']) {
            return Err(Error::InvalidWebhookUrl("URL contains an invalid character"));
        }

        let Some((scheme, rest)) = raw.split_once("://") else {
            return Err(Error::InvalidWebhookUrl(
                "URL must have an explicit scheme and host",
            ));
        };
        let https = scheme.eq_ignore_ascii_case("https");
        if !https && !scheme.eq_ignore_ascii_case("http") {
            return Err(Error::InvalidWebhookUrl(
                "URL scheme must be HTTPS or loopback HTTP",
            ));
        }

        let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(authority_end);
        if authority.is_empty() || authority.contains('@') {
            return Err(Error::InvalidWebhookUrl("URL requires a host without userinfo"));
        }
        if !valid_percent_escapes(tail) {
            return Err(Error::InvalidWebhookUrl("URL contains an invalid percent escape"));
        }
        let path = tail.split_once('?').map_or(tail, |(path, _)| path);
        if path.split('/').any(is_dot_segment) {
            return Err(Error::InvalidWebhookUrl("URL contains a dot path segment"));
        }

        // Parse just the origin. Path and query carry credentials and remain in zeroizing storage.
        let tail_start = scheme.len() + 3 + authority_end;
        let origin =
            Url::parse(&raw[..tail_start]).map_err(|_| Error::InvalidWebhookUrl("invalid URL origin"))?;
        let parsed_host = origin
            .host()
            .ok_or(Error::InvalidWebhookUrl("missing URL host"))?;
        let loopback = match parsed_host {
            Host::Ipv4(ip) => ip.is_loopback(),
            Host::Ipv6(ip) => ip.is_loopback(),
            Host::Domain(_) => false,
        };
        if !https && (!loopback || !numeric_loopback_authority(authority)) {
            return Err(Error::InvalidWebhookUrl(
                "HTTP requires a numeric loopback address",
            ));
        }

        Ok(Self {
            host: parsed_host.to_string(),
            raw,
            loopback,
            tail_start,
        })
    }

    /// Exposes the original URL for PHP's `MicrosoftTeams::send()` equivalent.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        &self.raw
    }

    /// Returns only the parsed host from PHP's webhook URL, with brackets around IPv6.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Reports whether PHP's webhook destination uses a numeric loopback address.
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        self.loopback
    }

    /// Checks the host against the opt-in policy for PHP's `MicrosoftTeams::send()` equivalent.
    #[must_use]
    pub fn matches_allowed_hosts(&self, allowed: &[HostPattern]) -> bool {
        let host = self.host.strip_suffix('.').unwrap_or(&self.host);
        allowed.iter().any(|pattern| pattern.matches(host))
    }

    pub(crate) fn path_and_query(&self) -> &str {
        &self.raw[self.tail_start..]
    }
}

impl fmt::Debug for WebhookUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WebhookUrl([redacted])")
    }
}

impl PartialEq for WebhookUrl {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.raw.as_bytes().ct_eq(other.raw.as_bytes()))
    }
}

impl Eq for WebhookUrl {}

/// A host policy for PHP's `MicrosoftTeams::send()` equivalent.
///
/// ```
/// use laravel_rust_microsoft_teams_core::{HostPattern, WebhookUrl};
/// let allowed = HostPattern::parse("*.webhook.office.com")?;
/// let url = WebhookUrl::parse("https://tenant.webhook.office.com/webhookb2/demo")?;
/// assert!(url.matches_allowed_hosts(&[allowed]));
/// # Ok::<(), laravel_rust_microsoft_teams_core::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPattern {
    host: Cow<'static, str>,
    wildcard: bool,
}

impl HostPattern {
    /// Parses an exact host or a `*.suffix` for PHP's `MicrosoftTeams::send()` equivalent.
    ///
    /// Patterns contain only a host. Wildcards require a DNS suffix with at least two labels
    /// and match one or more subdomain labels. IPv6 literals use URL brackets.
    pub fn parse(pattern: impl AsRef<str>) -> Result<Self, Error> {
        let pattern = pattern.as_ref();
        let (host, wildcard) = pattern
            .strip_prefix("*.")
            .map_or((pattern, false), |host| (host, true));
        let invalid = Error::InvalidWebhookUrl("invalid allowed host pattern");
        if host.is_empty()
            || host.len() > 254
            || host.contains(['*', '%', '/', '\\', '?', '#', '@'])
            || host.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(invalid);
        }
        let parsed = Host::parse(host).map_err(|_| invalid.clone())?;
        let host = match parsed {
            Host::Domain(domain) => {
                let domain = domain.strip_suffix('.').unwrap_or(&domain);
                if domain.len() > 253
                    || !domain.split('.').all(valid_dns_label)
                    || (wildcard && !domain.contains('.'))
                {
                    return Err(invalid);
                }
                domain.to_owned()
            }
            ip if !wildcard => ip.to_string(),
            _ => return Err(invalid),
        };

        Ok(Self {
            host: Cow::Owned(host),
            wildcard,
        })
    }

    fn matches(&self, host: &str) -> bool {
        if self.wildcard {
            host.strip_suffix(self.host.as_ref())
                .and_then(|prefix| prefix.strip_suffix('.'))
                .is_some_and(|subdomain| subdomain.split('.').all(valid_dns_label))
        } else {
            host == self.host
        }
    }
}

impl fmt::Display for HostPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.wildcard {
            write!(f, "*.{}", self.host)
        } else {
            f.write_str(&self.host)
        }
    }
}

/// Opt-in Microsoft host patterns for PHP's `MicrosoftTeams::send()` equivalent.
///
/// Pass `DEFAULT_TEAMS_ALLOWED_HOSTS.to_vec()` to [`crate::Client::with_allowed_hosts`].
pub const DEFAULT_TEAMS_ALLOWED_HOSTS: &[HostPattern] = &[
    HostPattern {
        host: Cow::Borrowed("webhook.office.com"),
        wildcard: true,
    },
    HostPattern {
        host: Cow::Borrowed("outlook.office.com"),
        wildcard: false,
    },
    HostPattern {
        host: Cow::Borrowed("outlook.office365.com"),
        wildcard: false,
    },
    HostPattern {
        host: Cow::Borrowed("logic.azure.com"),
        wildcard: true,
    },
    HostPattern {
        host: Cow::Borrowed("api.powerplatform.com"),
        wildcard: true,
    },
];

/// Tests for a validated loopback destination for PHP's `MicrosoftTeams::send()` equivalent.
#[must_use]
pub fn is_loopback_url(raw: &str) -> bool {
    WebhookUrl::parse(raw).is_ok_and(|url| url.is_loopback())
}

fn valid_dns_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn numeric_loopback_authority(authority: &str) -> bool {
    let literal = if let Some(ipv6) = authority.strip_prefix('[') {
        let Some((literal, _)) = ipv6.split_once(']') else {
            return false;
        };
        literal
    } else {
        authority.split_once(':').map_or(authority, |(host, _)| host)
    };
    literal.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn is_dot_segment(segment: &str) -> bool {
    [".", "..", "%2e", ".%2e", "%2e.", "%2e%2e"]
        .iter()
        .any(|dot| segment.eq_ignore_ascii_case(dot))
}

fn valid_percent_escapes(tail: &str) -> bool {
    let mut bytes = tail.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%'
            && !(bytes.next().is_some_and(|b| b.is_ascii_hexdigit())
                && bytes.next().is_some_and(|b| b.is_ascii_hexdigit()))
        {
            return false;
        }
    }
    true
}
