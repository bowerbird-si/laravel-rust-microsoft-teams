#![no_main]

use laravel_rust_microsoft_teams_core::{
    DEFAULT_TEAMS_ALLOWED_HOSTS, HostPattern, WebhookUrl, is_loopback_url,
};
use libfuzzer_sys::fuzz_target;

fn expected(host: &str, pattern: &HostPattern) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host);
    let pattern = pattern.to_string();
    let Some(domain) = pattern.strip_prefix("*.") else {
        return host == pattern;
    };
    let labels: Vec<_> = host.split('.').collect();
    let suffix: Vec<_> = domain.split('.').collect();
    labels.len() > suffix.len()
        && labels.ends_with(&suffix)
        && labels.iter().all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fuzz_target!(|data: &[u8]| {
    let input = String::from_utf8_lossy(data);
    let (raw, pattern) = input.split_once('\n').unwrap_or((&input, &input));
    let pattern = HostPattern::parse(pattern);
    match WebhookUrl::parse(raw) {
        Ok(url) => {
            assert_eq!(url.expose_secret(), raw);
            assert_eq!(format!("{url:?}"), "WebhookUrl([redacted])");
            assert_eq!(url, url.clone());
            assert_eq!(url.is_loopback(), is_loopback_url(raw));
            if raw
                .get(..7)
                .is_some_and(|scheme| scheme.eq_ignore_ascii_case("http://"))
            {
                assert!(url.is_loopback());
            }
            assert_eq!(
                url.matches_allowed_hosts(DEFAULT_TEAMS_ALLOWED_HOSTS),
                DEFAULT_TEAMS_ALLOWED_HOSTS
                    .iter()
                    .any(|p| expected(url.host(), p))
            );
            if let Ok(pattern) = pattern {
                assert_eq!(
                    url.matches_allowed_hosts(std::slice::from_ref(&pattern)),
                    expected(url.host(), &pattern)
                );
            }
        }
        Err(_) => assert!(!is_loopback_url(raw)),
    }
});
