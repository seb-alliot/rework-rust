//! `POST /confessions/panel`: the message whose button opens the form where the
//! members confide. The bot answers the button.
use runique::prelude::*;

use super::{CONFESSIONS, refused, settings::Settings, unknown_server};
use base_database::server_part::ServerPart;
use base_discord::{
    requests::messages::{
        self, Mentions, Message,
        components::{Button, Component, Style},
    },
    server_content::channels,
};
use base_web::{
    limits::rate_limiter,
    response::{Failure, done},
};
use guild_core::{access::InGuild, features::sections::Sections, journal, language};

const PANEL_BUTTON: &str = "confess:new";
const COLOR: u32 = 0x5865f2;

/// It may not flood a channel.
static PANELS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(3, 60));

pub async fn post_panel(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, CONFESSIONS).await?;
    if !PANELS.is_allowed(guild_id) {
        return Err(refused(StatusCode::TOO_MANY_REQUESTS, "conf_rate_limited"));
    }
    let saved = Settings::of_server(db, guild_id).await?;
    let saved = saved.ok_or_else(unknown_server)?;
    let channel = match &saved.channel_id {
        Some(channel_id) => channels::to_write_in(guild_id, channel_id).await?,
        None => None,
    };
    let Some(channel) = channel else {
        return Err(refused(StatusCode::BAD_REQUEST, "conf_channel_unavailable"));
    };

    let lang = language::spoken_on(db, guild_id).await;
    let title = format!("### {}", lang.get("bot.conf_form_title"));
    let button = Button::new(Style::Primary, PANEL_BUTTON, lang.get("bot.conf_btn_new"));
    let panel = Message::components(vec![Component::container(
        Some(COLOR),
        vec![
            Component::text(title),
            Component::text(lang.get("bot.conf_panel_text")),
            Component::buttons(vec![button]),
        ],
    )])
    .notifying(Mentions::default());
    messages::post(&channel.id, &panel).await?;

    let details = format!("Message permanent publié dans #{}.", channel.name);
    let entry = journal::Entry {
        module: "Confessions",
        action: "Message permanent Confessions",
        details: &details,
        kind: "Manuel",
        channel_id: Some(&channel.id),
    };
    journal::note(db, &member, entry).await;
    Ok(done())
}
