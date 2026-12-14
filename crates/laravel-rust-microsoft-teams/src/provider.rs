use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::{MicrosoftTeams, MicrosoftTeamsConfig};

/// Registers configuration and the Teams singleton, like PHP's `MicrosoftTeamsServiceProvider`.
///
/// ```
/// use laravel_rust_microsoft_teams::MicrosoftTeamsServiceProvider;
/// let _builder = laravel::Application::configure().with_providers(|providers| {
///     providers.add(MicrosoftTeamsServiceProvider::new());
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct MicrosoftTeamsServiceProvider;

impl MicrosoftTeamsServiceProvider {
    /// Creates the equivalent of PHP's `MicrosoftTeamsServiceProvider`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ServiceProvider for MicrosoftTeamsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(|app: Container| async move {
            Ok(MicrosoftTeams::from_config(
                app.config().section::<MicrosoftTeamsConfig>(),
            ))
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        Ok(app.resolve::<MicrosoftTeams>().await?.check()?)
    }
}
