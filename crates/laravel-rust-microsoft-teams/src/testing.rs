//! Test double for PHP's `MicrosoftTeams::send()` equivalent, scoped to one service.

use std::{
    collections::VecDeque,
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use laravel::{Application, config::app::Environment};
use serde_json::Value;

use crate::{Error, MicrosoftTeams, SendResponse, WebhookUrl};

/// Captures a call to PHP's `MicrosoftTeams::send()` equivalent.
#[derive(Clone)]
pub struct RecordedSend {
    /// The JSON card envelope, equivalent to PHP's `toArray()`.
    pub payload: Value,
    /// The profile name when a named webhook selected the destination.
    pub name: Option<String>,
    destination: WebhookUrl,
}

impl RecordedSend {
    /// Compares the recorded destination with a validated URL using [`WebhookUrl`] equality.
    #[must_use]
    pub fn sent_to(&self, webhook: &WebhookUrl) -> bool {
        &self.destination == webhook
    }
}

impl fmt::Debug for RecordedSend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordedSend")
            .field("has_named_webhook", &self.name.is_some())
            .field("destination", &self.destination)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Record {
    sends: Vec<RecordedSend>,
    failures: VecDeque<Error>,
}

#[derive(Default)]
pub(crate) struct FakeState(Mutex<Record>);

impl FakeState {
    pub(crate) fn send(
        &self,
        webhook: &WebhookUrl,
        payload: &Value,
        name: Option<&str>,
    ) -> Result<SendResponse, Error> {
        let mut record = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        record.sends.push(RecordedSend {
            payload: payload.clone(),
            name: name.map(str::to_owned),
            destination: webhook.clone(),
        });
        if let Some(error) = record.failures.pop_front() {
            return Err(error);
        }
        Ok(SendResponse {
            status: 200,
            headers: Vec::new(),
            body: b"1".to_vec(),
        })
    }
}

/// Guard intercepting PHP's `MicrosoftTeams::send()` equivalent until dropped.
pub struct MicrosoftTeamsFake {
    service: MicrosoftTeams,
    state: Arc<FakeState>,
}

impl fmt::Debug for MicrosoftTeamsFake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MicrosoftTeamsFake").finish_non_exhaustive()
    }
}

impl Drop for MicrosoftTeamsFake {
    fn drop(&mut self) {
        let mut current = self.service.fake.lock().unwrap_or_else(PoisonError::into_inner);
        if current
            .as_ref()
            .is_some_and(|state| Arc::ptr_eq(state, &self.state))
        {
            *current = None;
        }
    }
}

impl MicrosoftTeamsFake {
    /// Returns calls to PHP's `MicrosoftTeams::send()` equivalent in recording order.
    #[must_use]
    pub fn recorded(&self) -> Vec<RecordedSend> {
        self.state
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sends
            .clone()
    }

    /// Scripts a failure for the next send attempt. Use synthetic error descriptions.
    pub fn fail_next_with(&self, error: Error) {
        self.state
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .failures
            .push_back(error);
    }

    /// Asserts that at least one recorded send matches the predicate.
    #[track_caller]
    pub fn assert_sent(&self, predicate: impl Fn(&RecordedSend) -> bool) {
        assert!(
            self.recorded().iter().any(predicate),
            "No matching Microsoft Teams send"
        );
    }

    /// Asserts the count of calls to the PHP send equivalent.
    #[track_caller]
    pub fn assert_sent_count(&self, count: usize) {
        let actual = self
            .state
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sends
            .len();
        assert_eq!(actual, count, "Microsoft Teams send count");
    }

    /// Asserts that no calls to the PHP send equivalent were made.
    #[track_caller]
    pub fn assert_nothing_sent(&self) {
        self.assert_sent_count(0);
    }
}

/// Fakes PHP's `MicrosoftTeams::send()` equivalent in a Laravel testing application.
///
/// Requires `APP_ENV=testing`. The app needs [`crate::MicrosoftTeamsServiceProvider`].
pub async fn fake(app: &Application) -> laravel::Result<MicrosoftTeamsFake> {
    app.boot().await?;
    app.scope(async || {
        if laravel::config().app.env != Environment::Testing {
            return Err(laravel::abort_with(
                500,
                "The Microsoft Teams fake requires APP_ENV=testing.",
            ));
        }
        let service = laravel::resolve::<MicrosoftTeams>().await?;
        Ok(fake_for(&service))
    })
    .await
}

/// Installs a fake on an explicitly supplied service instance for tests.
///
/// Replaces any earlier fake on that service. Keep the returned guard alive while sending.
#[must_use]
pub fn fake_for(service: &MicrosoftTeams) -> MicrosoftTeamsFake {
    let state = Arc::new(FakeState::default());
    *service.fake.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&state));
    MicrosoftTeamsFake {
        service: service.clone(),
        state,
    }
}
