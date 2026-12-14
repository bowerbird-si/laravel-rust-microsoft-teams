use std::fmt;

use serde::{Serialize, Serializer};
use serde_json::{Value, json};

use crate::{Error, WebhookUrl};

/// PHP's `MicrosoftTeamsAdaptiveCard` builder for an Adaptive Card 1.5 message.
///
/// ```
/// use laravel_rust_microsoft_teams_core::MicrosoftTeamsAdaptiveCard;
/// let card = MicrosoftTeamsAdaptiveCard::create().title("Status").full_width();
/// assert_eq!(card.to_value()["attachments"][0]["content"]["msteams"]["width"], "Full");
/// ```
#[derive(Clone, Default)]
#[must_use]
pub struct MicrosoftTeamsAdaptiveCard {
    body: Vec<Value>,
    actions: Vec<Action>,
    full_width: bool,
    webhook_url: Option<WebhookUrl>,
}

impl MicrosoftTeamsAdaptiveCard {
    /// Creates an empty card, as PHP's `MicrosoftTeamsAdaptiveCard::create()` does.
    pub fn create() -> Self {
        Self::new()
    }

    /// Creates an empty card, equivalent to PHP's `MicrosoftTeamsAdaptiveCard` constructor.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the heading at body index zero, as PHP's `MicrosoftTeamsAdaptiveCard::title()` does.
    ///
    /// Call this before adding content to keep the first content block.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        let heading = json!({
            "type": "TextBlock",
            "wrap": true,
            "style": "heading",
            "text": title.into(),
            "weight": "bolder",
            "size": "large"
        });
        if let Some(first) = self.body.first_mut() {
            *first = heading;
        } else {
            self.body.push(heading);
        }
        self
    }

    /// Sets the destination as PHP's `MicrosoftTeamsAdaptiveCard::to()` does, with URL validation.
    ///
    /// Blank input returns [`Error::WebhookUrlMissing`]. Invalid or disallowed URLs return
    /// [`Error::InvalidWebhookUrl`].
    pub fn to(self, webhook_url: impl AsRef<str>) -> Result<Self, Error> {
        Ok(self.to_webhook(WebhookUrl::parse(webhook_url.as_ref())?))
    }

    /// Sets a validated destination, the typed form of PHP's `MicrosoftTeamsAdaptiveCard::to()`.
    pub fn to_webhook(mut self, webhook_url: WebhookUrl) -> Self {
        self.webhook_url = Some(webhook_url);
        self
    }

    /// Requests full card width, as PHP's `MicrosoftTeamsAdaptiveCard::fullWidth()` does.
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Appends body blocks, as PHP's `MicrosoftTeamsAdaptiveCard::content()` does.
    pub fn content(mut self, blocks: impl IntoIterator<Item = ContentBlock>) -> Self {
        self.body.extend(blocks.into_iter().map(|block| block.to_value()));
        self
    }

    /// Appends a single block using PHP's `MicrosoftTeamsAdaptiveCard::content()` semantics.
    pub fn push_content(self, block: impl Into<ContentBlock>) -> Self {
        self.content([block.into()])
    }

    /// Appends actions, as PHP's `MicrosoftTeamsAdaptiveCard::actions()` does.
    pub fn actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// Appends a single action using PHP's `MicrosoftTeamsAdaptiveCard::actions()` semantics.
    pub fn push_action(self, action: impl Into<Action>) -> Self {
        self.actions([action.into()])
    }

    /// Returns the destination, as PHP's `MicrosoftTeamsAdaptiveCard::getWebhookUrl()` does.
    pub fn webhook_url(&self) -> Option<&WebhookUrl> {
        self.webhook_url.as_ref()
    }

    /// Reports whether a destination is missing, as PHP's `MicrosoftTeamsAdaptiveCard::toNotGiven()` does.
    pub fn to_not_given(&self) -> bool {
        self.webhook_url.is_none()
    }

    /// Returns the message envelope, as PHP's `MicrosoftTeamsAdaptiveCard::toArray()` does.
    pub fn to_value(&self) -> Value {
        let actions: Vec<_> = self.actions.iter().map(Action::to_value).collect();
        let mut content = json!({
            "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
            "type": "AdaptiveCard",
            "version": "1.5",
            "body": self.body,
            "actions": actions,
        });
        if self.full_width {
            content["msteams"] = json!({"width": "Full"});
        }

        json!({
            "type": "message",
            "attachments": [{
                "contentType": "application/vnd.microsoft.card.adaptive",
                "contentUrl": null,
                "content": content,
            }],
        })
    }
}

impl fmt::Debug for MicrosoftTeamsAdaptiveCard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MicrosoftTeamsAdaptiveCard")
            .field("body_count", &self.body.len())
            .field("action_count", &self.actions.len())
            .field("full_width", &self.full_width)
            .field("webhook_url", &self.webhook_url)
            .finish()
    }
}

impl Serialize for MicrosoftTeamsAdaptiveCard {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

impl ContentBlock {
    /// Returns the wire representation from the PHP content block's `toArray()`.
    #[must_use]
    pub fn to_value(&self) -> Value {
        match self {
            Self::TextBlock(block) => block.to_value(),
            Self::Icon(block) => block.to_value(),
            Self::FactSet(block) => block.to_value(),
        }
    }
}

/// A card action accepted by PHP's `MicrosoftTeamsAdaptiveCard::actions()`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Action {
    /// PHP's `Actions\ActionOpenUrl`.
    OpenUrl(ActionOpenUrl),
}

impl Action {
    /// Returns the wire representation from the PHP action's `toArray()`.
    #[must_use]
    pub fn to_value(&self) -> Value {
        match self {
            Self::OpenUrl(action) => action.to_value(),
        }
    }
}

impl From<ActionOpenUrl> for Action {
    fn from(action: ActionOpenUrl) -> Self {
        Self::OpenUrl(action)
    }
}

/// PHP's `ContentBlocks\TextBlock` builder.
///
/// Example: `TextBlock::create().text("Deployment complete")`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct TextBlock {
    text: Option<String>,
    spacing: Option<String>,
    separator: Option<bool>,
    horizontal_alignment: Option<String>,
    maximum_lines: Option<i64>,
    style: Option<String>,
    font_type: Option<String>,
    size: Option<String>,
    weight: Option<String>,
    is_subtle: Option<bool>,
    color: Option<String>,
    wrap: bool,
}

impl Default for TextBlock {
    fn default() -> Self {
        Self {
            text: None,
            spacing: None,
            separator: None,
            horizontal_alignment: None,
            maximum_lines: None,
            style: None,
            font_type: None,
            size: None,
            weight: None,
            is_subtle: None,
            color: None,
            wrap: true,
        }
    }
}

impl TextBlock {
    /// Creates the PHP `TextBlock::create()` defaults.
    pub fn create() -> Self {
        Self::default()
    }

    /// Sets `text` via PHP's `TextBlock::setText()`, for example `.text("Deployment complete")`.
    pub fn text(mut self, value: impl Into<String>) -> Self {
        self.text = Some(value.into());
        self
    }

    /// Sets `spacing` via PHP's `TextBlock::setSpacing()`, for example `.spacing("Large")`.
    pub fn spacing(mut self, value: impl Into<String>) -> Self {
        self.spacing = Some(value.into());
        self
    }

    /// Sets `separator` via PHP's `TextBlock::setSeparator()`, for example `.separator(true)`.
    pub fn separator(mut self, value: bool) -> Self {
        self.separator = Some(value);
        self
    }

    /// Sets `horizontalAlignment` via PHP's `TextBlock::setHorizontalAlignment()`, for example `.horizontal_alignment("Center")`.
    pub fn horizontal_alignment(mut self, value: impl Into<String>) -> Self {
        self.horizontal_alignment = Some(value.into());
        self
    }

    /// Sets `maxLines` via PHP's `TextBlock::setMaximumLines()`, for example `.maximum_lines(3)`.
    pub fn maximum_lines(mut self, value: i64) -> Self {
        self.maximum_lines = Some(value);
        self
    }

    /// Sets `style` via PHP's `TextBlock::setStyle()`, for example `.style("Heading")`.
    pub fn style(mut self, value: impl Into<String>) -> Self {
        self.style = Some(value.into());
        self
    }

    /// Sets `fontType` via PHP's `TextBlock::setFontType()`, for example `.font_type("Monospace")`.
    pub fn font_type(mut self, value: impl Into<String>) -> Self {
        self.font_type = Some(value.into());
        self
    }

    /// Sets `size` via PHP's `TextBlock::setSize()`, for example `.size("Large")`.
    pub fn size(mut self, value: impl Into<String>) -> Self {
        self.size = Some(value.into());
        self
    }

    /// Sets `weight` via PHP's `TextBlock::setWeight()`, for example `.weight("Bolder")`.
    pub fn weight(mut self, value: impl Into<String>) -> Self {
        self.weight = Some(value.into());
        self
    }

    /// Sets `isSubtle` via PHP's `TextBlock::setIsSubtle()`, for example `.is_subtle(true)`.
    pub fn is_subtle(mut self, value: bool) -> Self {
        self.is_subtle = Some(value);
        self
    }

    /// Sets `color` via PHP's `TextBlock::setColor()`, for example `.color("Good")`.
    pub fn color(mut self, value: impl Into<String>) -> Self {
        self.color = Some(value.into());
        self
    }

    /// Sets `wrap` via PHP's `TextBlock::setWrap()`, for example `.wrap(false)`.
    pub fn wrap(mut self, value: bool) -> Self {
        self.wrap = value;
        self
    }

    /// Returns the fields emitted by PHP's `TextBlock::toArray()`, including unset fields.
    #[must_use]
    pub fn to_value(&self) -> Value {
        json!({
            "type": "TextBlock",
            "text": self.text,
            "spacing": self.spacing,
            "separator": self.separator,
            "horizontalAlignment": self.horizontal_alignment,
            "maxLines": self.maximum_lines,
            "style": self.style,
            "fontType": self.font_type,
            "size": self.size,
            "weight": self.weight,
            "isSubtle": self.is_subtle,
            "color": self.color,
            "wrap": self.wrap,
        })
    }
}

/// PHP's `ContentBlocks\Icon` builder.
///
/// Example: `Icon::create().name("Alert")`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[must_use]
pub struct Icon {
    name: Option<String>,
    spacing: Option<String>,
    separator: Option<bool>,
    horizontal_alignment: Option<String>,
    style: Option<String>,
    color: Option<String>,
    size: Option<String>,
}

impl Icon {
    /// Creates the PHP `Icon::create()` defaults.
    pub fn create() -> Self {
        Self::default()
    }

    /// Sets `name` via PHP's `Icon::setName()`, for example `.name("Alert")`.
    pub fn name(mut self, value: impl Into<String>) -> Self {
        self.name = Some(value.into());
        self
    }

    /// Sets `spacing` via PHP's `Icon::setSpacing()`, for example `.spacing("Medium")`.
    pub fn spacing(mut self, value: impl Into<String>) -> Self {
        self.spacing = Some(value.into());
        self
    }

    /// Sets `separator` via PHP's `Icon::setSeparator()`, for example `.separator(true)`.
    pub fn separator(mut self, value: bool) -> Self {
        self.separator = Some(value);
        self
    }

    /// Sets `horizontalAlignment` via PHP's `Icon::setHorizontalAlignment()`, for example `.horizontal_alignment("Right")`.
    pub fn horizontal_alignment(mut self, value: impl Into<String>) -> Self {
        self.horizontal_alignment = Some(value.into());
        self
    }

    /// Sets `style` via PHP's `Icon::setStyle()`, for example `.style("Filled")`.
    pub fn style(mut self, value: impl Into<String>) -> Self {
        self.style = Some(value.into());
        self
    }

    /// Sets `color` via PHP's `Icon::setColor()`, for example `.color("Good")`.
    pub fn color(mut self, value: impl Into<String>) -> Self {
        self.color = Some(value.into());
        self
    }

    /// Sets `size` via PHP's `Icon::setSize()`, for example `.size("Large")`.
    pub fn size(mut self, value: impl Into<String>) -> Self {
        self.size = Some(value.into());
        self
    }

    /// Returns the fields emitted by PHP's `Icon::toArray()`, including unset fields.
    #[must_use]
    pub fn to_value(&self) -> Value {
        json!({
            "type": "Icon",
            "name": self.name,
            "spacing": self.spacing,
            "separator": self.separator,
            "horizontalAlignment": self.horizontal_alignment,
            "style": self.style,
            "color": self.color,
            "size": self.size,
        })
    }
}

/// PHP's `ContentBlocks\Fact` builder.
///
/// Example: `Fact::create().title("Environment")`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[must_use]
pub struct Fact {
    title: Option<String>,
    value: Option<String>,
}

impl Fact {
    /// Creates the PHP `Fact::create()` defaults.
    pub fn create() -> Self {
        Self::default()
    }

    /// Sets `title` via PHP's `Fact::setTitle()`, for example `.title("Environment")`.
    pub fn title(mut self, value: impl Into<String>) -> Self {
        self.title = Some(value.into());
        self
    }

    /// Sets `value` via PHP's `Fact::setValue()`, for example `.value("Staging")`.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Returns the fields emitted by PHP's `Fact::toArray()`, including unset fields.
    #[must_use]
    pub fn to_value(&self) -> Value {
        json!({
            "title": self.title,
            "value": self.value,
        })
    }
}

/// PHP's `ContentBlocks\FactSet` builder.
///
/// Example: `FactSet::create().spacing("Large")`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[must_use]
pub struct FactSet {
    spacing: Option<String>,
    facts: Vec<Fact>,
    separator: Option<bool>,
}

impl FactSet {
    /// Creates the PHP `FactSet::create()` defaults.
    pub fn create() -> Self {
        Self::default()
    }

    /// Sets `spacing` via PHP's `FactSet::setSpacing()`, for example `.spacing("Large")`.
    pub fn spacing(mut self, value: impl Into<String>) -> Self {
        self.spacing = Some(value.into());
        self
    }

    /// Replaces `facts` via PHP's `FactSet::setFacts()`, for example `.facts([Fact::create().title("Region").value("EU")])`.
    pub fn facts(mut self, value: impl IntoIterator<Item = Fact>) -> Self {
        self.facts = value.into_iter().collect();
        self
    }

    /// Sets `separator` via PHP's `FactSet::setSeparator()`, for example `.separator(true)`.
    pub fn separator(mut self, value: bool) -> Self {
        self.separator = Some(value);
        self
    }

    /// Returns the fields emitted by PHP's `FactSet::toArray()`, including unset fields.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let facts: Vec<_> = self.facts.iter().map(Fact::to_value).collect();
        json!({
            "type": "FactSet",
            "spacing": self.spacing,
            "facts": facts,
            "separator": self.separator,
        })
    }
}

/// PHP's `Actions\ActionOpenUrl` builder.
///
/// Example: `ActionOpenUrl::create().title("Open Dashboard")`.
///
/// Validate links from untrusted sources before presenting them to recipients.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[must_use]
pub struct ActionOpenUrl {
    title: Option<String>,
    mode: Option<String>,
    style: Option<String>,
    url: Option<String>,
}

impl ActionOpenUrl {
    /// Creates the PHP `ActionOpenUrl::create()` defaults.
    pub fn create() -> Self {
        Self::default()
    }

    /// Sets `title` via PHP's `ActionOpenUrl::setTitle()`, for example `.title("Open Dashboard")`.
    pub fn title(mut self, value: impl Into<String>) -> Self {
        self.title = Some(value.into());
        self
    }

    /// Sets `mode` via PHP's `ActionOpenUrl::setMode()`, for example `.mode("Primary")`.
    pub fn mode(mut self, value: impl Into<String>) -> Self {
        self.mode = Some(value.into());
        self
    }

    /// Sets `style` via PHP's `ActionOpenUrl::setStyle()`, for example `.style("Positive")`.
    pub fn style(mut self, value: impl Into<String>) -> Self {
        self.style = Some(value.into());
        self
    }

    /// Sets `url` via PHP's `ActionOpenUrl::setUrl()`, for example `.url("https://example.test/dashboard")`.
    pub fn url(mut self, value: impl Into<String>) -> Self {
        self.url = Some(value.into());
        self
    }

    /// Returns the fields emitted by PHP's `ActionOpenUrl::toArray()`, including unset fields.
    #[must_use]
    pub fn to_value(&self) -> Value {
        json!({
            "type": "Action.OpenUrl",
            "title": self.title,
            "mode": self.mode,
            "style": self.style,
            "url": self.url,
        })
    }
}

/// A body item accepted by PHP's `MicrosoftTeamsAdaptiveCard::content()`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContentBlock {
    /// PHP's `ContentBlocks\TextBlock`.
    TextBlock(TextBlock),
    /// PHP's `ContentBlocks\Icon`.
    Icon(Icon),
    /// PHP's `ContentBlocks\FactSet`.
    FactSet(FactSet),
}

impl From<TextBlock> for ContentBlock {
    fn from(block: TextBlock) -> Self {
        Self::TextBlock(block)
    }
}

impl From<Icon> for ContentBlock {
    fn from(block: Icon) -> Self {
        Self::Icon(block)
    }
}

impl From<FactSet> for ContentBlock {
    fn from(block: FactSet) -> Self {
        Self::FactSet(block)
    }
}
