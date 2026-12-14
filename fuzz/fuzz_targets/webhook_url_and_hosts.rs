#![no_main]

use laravel_rust_microsoft_teams_core::{
    DEFAULT_TEAMS_ALLOWED_HOSTS, HostPattern, WebhookUrl, is_loopback_url,
};
use libfuzzer_sys::fuzz_target;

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
            let _ = url.matches_allowed_hosts(DEFAULT_TEAMS_ALLOWED_HOSTS);
            if let Ok(pattern) = pattern {
                let _ = url.matches_allowed_hosts(&[pattern]);
            }
        }
        Err(_) => assert!(!is_loopback_url(raw)),
    }
});
