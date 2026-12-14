use serde::Deserialize;
use zeroize::Zeroizing;

use crate::WebhookUrl;

/// Replacement for sensitive text from PHP's `MicrosoftTeams::send()` equivalent.
pub const REDACTED: &str = "[redacted]";

/// Description used when PHP's `CouldNotSendNotification` equivalent withholds peer text.
pub const WITHHELD_DESCRIPTION: &str = "details withheld";

const MAX_DIAGNOSTIC_BYTES: usize = 256;
const PEER_MESSAGES: &[&str] = &[
    "Bad Request",
    "Unauthorized",
    "Forbidden",
    "Not Found",
    "Too Many Requests",
    "Internal Server Error",
    "Bad Gateway",
    "Service Unavailable",
    "Gateway Timeout",
    "Bad payload received by generic incoming webhook.",
    "The authentication credentials are not valid.",
];
const TRANSPORT_MESSAGES: &[&str] = &[
    "Connection refused",
    "Connection timed out",
    "Request timed out",
    "Unexpected transport failure",
    "Connection to Microsoft Teams failed",
    "Failed reading Microsoft Teams response body",
];

/// Filters the diagnostic from PHP's `microsoftTeamsRespondedWithAnError()` equivalent.
///
/// Recognizes a fixed list of status phrases, including a known Workflows JSON error message.
/// For example, `sanitize_peer_message("Not Found", None)` returns `"Not Found"`.
#[must_use]
pub fn sanitize_peer_message(raw: &str, webhook: Option<&WebhookUrl>) -> String {
    if !safe_shape(raw) || webhook.is_some_and(|url| credential_overlap(raw, url)) {
        return WITHHELD_DESCRIPTION.to_owned();
    }

    let message = if raw.starts_with('{') {
        serde_json::from_str::<WorkflowError<'_>>(raw)
            .ok()
            .map(|payload| payload.error.message)
    } else {
        Some(raw)
    };

    message
        .and_then(|message| allowed_message(message, PEER_MESSAGES, webhook))
        .unwrap_or(WITHHELD_DESCRIPTION)
        .to_owned()
}

/// Filters the diagnostic from PHP's `couldNotCommunicateWithMicrosoftTeams()` equivalent.
///
/// For example, `sanitize_transport_message("Connection refused")` preserves the known phrase.
#[must_use]
pub fn sanitize_transport_message(raw: &str) -> String {
    allowed_message(raw, TRANSPORT_MESSAGES, None)
        .unwrap_or(WITHHELD_DESCRIPTION)
        .to_owned()
}

/// Redacts a diagnostic associated with PHP's `MicrosoftTeams::send()` equivalent.
///
/// Only fixed safe diagnostics survive. A full destination, query token, or any unknown text
/// returns [`REDACTED`].
#[must_use]
pub fn redact_webhook_url(raw: &str, webhook: &WebhookUrl) -> String {
    allowed_message(raw, PEER_MESSAGES, Some(webhook))
        .or_else(|| allowed_message(raw, TRANSPORT_MESSAGES, Some(webhook)))
        .unwrap_or(REDACTED)
        .to_owned()
}

pub(crate) fn sanitize_transport_for_webhook(raw: &str, webhook: &WebhookUrl) -> String {
    allowed_message(raw, TRANSPORT_MESSAGES, Some(webhook))
        .unwrap_or(WITHHELD_DESCRIPTION)
        .to_owned()
}

#[derive(Deserialize)]
struct WorkflowError<'a> {
    #[serde(borrow)]
    error: WorkflowDiagnostic<'a>,
}

#[derive(Deserialize)]
struct WorkflowDiagnostic<'a> {
    message: &'a str,
}

fn safe_shape(raw: &str) -> bool {
    if raw.is_empty()
        || raw.len() > MAX_DIAGNOSTIC_BYTES
        || raw.chars().any(char::is_control)
        || raw.contains(['%', '\\'])
        || raw.contains("://")
    {
        return false;
    }
    !raw.as_bytes()
        .windows(4)
        .any(|window| window.eq_ignore_ascii_case(b"sig="))
}

fn allowed_message(raw: &str, known: &[&'static str], webhook: Option<&WebhookUrl>) -> Option<&'static str> {
    if !safe_shape(raw) {
        return None;
    }
    let message = known
        .iter()
        .copied()
        .find(|phrase| raw.eq_ignore_ascii_case(phrase))?;
    if webhook.is_some_and(|url| credential_overlap(message, url)) {
        return None;
    }
    Some(message)
}

fn credential_overlap(message: &str, webhook: &WebhookUrl) -> bool {
    let tail = webhook.path_and_query();
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    path.split('/').any(|segment| overlaps(message, segment, false))
        || query.split('&').any(|parameter| {
            let value = parameter.split_once('=').map_or(parameter, |(_, value)| value);
            overlaps(message, value, true)
        })
}

fn overlaps(message: &str, credential: &str, form_encoded: bool) -> bool {
    if credential.is_empty() {
        return false;
    }
    if contains_ascii_case_insensitive(message.as_bytes(), credential.as_bytes()) {
        return true;
    }
    if !credential.contains('%') && !(form_encoded && credential.contains('+')) {
        return false;
    }

    let mut decoded = Zeroizing::new(Vec::with_capacity(credential.len()));
    let mut bytes = credential.bytes();
    while let Some(byte) = bytes.next() {
        // URL validation already checks percent triplets. Keep the decoded credential zeroizing.
        let byte = match byte {
            b'%' => {
                let Some(high) = bytes.next().and_then(|b| char::from(b).to_digit(16)) else {
                    return true;
                };
                let Some(low) = bytes.next().and_then(|b| char::from(b).to_digit(16)) else {
                    return true;
                };
                ((high << 4) | low) as u8
            }
            b'+' if form_encoded => b' ',
            byte => byte,
        };
        decoded.push(byte);
    }
    contains_ascii_case_insensitive(message.as_bytes(), &decoded)
}

fn contains_ascii_case_insensitive(message: &[u8], credential: &[u8]) -> bool {
    let (longer, shorter) = if message.len() >= credential.len() {
        (message, credential)
    } else {
        (credential, message)
    };
    longer
        .windows(shorter.len())
        .any(|window| window.eq_ignore_ascii_case(shorter))
}
