//! Build a Teams card and verify the delivery payload using the Laravel adapter fake.

use laravel::{Application, config::Env};
use laravel_rust_microsoft_teams::{
    ActionOpenUrl, Fact, FactSet, MicrosoftTeams, MicrosoftTeamsAdaptiveCard, MicrosoftTeamsServiceProvider,
    TextBlock, testing,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "testing")]))
        .with_providers(|providers| {
            providers.add(MicrosoftTeamsServiceProvider::new());
        })
        .try_create()?;
    let fake = testing::fake(&app).await.map_err(|error| error.to_string())?;

    let card = MicrosoftTeamsAdaptiveCard::create()
        .title("Deployment complete")
        .full_width()
        .push_content(TextBlock::create().text("All checks passed."))
        .push_content(FactSet::create().facts([Fact::create().title("Environment").value("Staging")]))
        .push_action(
            ActionOpenUrl::create()
                .title("View report")
                .url("https://example.test/report"),
        )
        .to("https://example.test/webhook/synthetic")?;

    app.resolve::<MicrosoftTeams>()
        .await
        .send(&card)
        .await
        .map_err(|error| error.to_string())?;
    fake.assert_sent_count(1);
    fake.assert_sent(|send| send.payload == card.to_value());
    assert_eq!(
        card.to_value()["attachments"][0]["content"]["msteams"]["width"],
        "Full"
    );

    Ok(())
}
