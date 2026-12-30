//! `POST /wellbeing/report-panel`: the message that stays in a channel, from which a
//! member writes to the cell. The bot answers its buttons.
// Bot: commands/utility/wellbeing.ts, `wellbeingPanelMessage`.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::Lang};

use super::{customization::trimmed, help::PANELS};
use crate::{Cell, refused};
use base_discord::{
    requests::messages::{
        self, Message,
        components::{Button, Component, Style},
    },
    server_content::channels,
};
use base_redis::server_language;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::is_discord_id,
    sent_values::{cut_text, text},
};
use guild_core::{access::Own, language};

const LONGEST_TEXT: usize = 1500;

/// `{ channelId, template?, text? }`: a text of the cell takes the place of the model.
pub async fn publish(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team(&engine.db, member).await?;
    let bad_request = |why| refused(StatusCode::BAD_REQUEST, why);
    let is_open = cell.config.as_ref();
    if !is_open.is_some_and(|config| config.report_enabled) {
        return Err(bad_request("api.wellbeing_reports_closed"));
    }
    let channel_id = cut_text(text(sent.get("channelId")), 20);
    let channel = if is_discord_id(channel_id) {
        channels::to_write_in(cell.guild_id(), channel_id).await?
    } else {
        None
    };
    let channel = channel.ok_or_else(|| bad_request("api.wellbeing_channel_closed"))?;

    let chosen = server_language::chosen(&engine, cell.guild_id()).await;
    let lang = language::spoken(cell.guild_id(), chosen.as_deref()).await;
    let own_text = trimmed(sent.get("text"), LONGEST_TEXT);
    let written = own_text.map_or_else(|| model(&lang, text(sent.get("template"))), str::to_owned);
    let button = |style, id: &str, label: &str| Button::new(style, id, lang.get(label));
    let buttons = vec![
        button(Style::Primary, "wellbeing:open:0", "bot.wbc_panel_write"),
        button(
            Style::Secondary,
            "wellbeing:open:1",
            "bot.wbc_panel_write_anonymous",
        ),
        button(
            Style::Secondary,
            "wellbeing:resources",
            "bot.wbc_panel_resources",
        ),
    ];
    let message = Message::text(written).with_components(vec![Component::buttons(buttons)]);
    messages::post(&channel.id, &message).await?;

    let own = if own_text.is_some() {
        " (texte de la cellule)"
    } else {
        ""
    };
    let details = format!("Message permanent publié dans #{}{own}.", channel.name);
    let action = "Message Cellule de suivi";
    cell.noted(&engine, "Manuel", action, &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// The text of the model `id`, the first one for an unknown name.
fn model(lang: &Lang, id: &str) -> String {
    let found = PANELS.iter().find(|(known, _)| *known == id);
    let (_, text) = found.unwrap_or(&PANELS[0]);
    lang.get(text).into_owned()
}
