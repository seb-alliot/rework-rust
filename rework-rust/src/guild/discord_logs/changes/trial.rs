//! `POST /logs/event-configs/{event_type}/test`: a message where the events of this kind
//! go. It takes their way, so what arrives proves the channel and the right to write there.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use super::enter;
use crate::{event_channel::channel_for, formulaires::EVENT_TYPES, module_channels};
use base_discord::{
    DiscordError,
    requests::messages::{Embed, Message, post},
    server_content::server,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use guild_core::{
    access::{InGuild, Own},
    language,
};

#[derive(Deserialize)]
pub struct EventInPath {
    event_type: String,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(EventInPath { event_type }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let channel_id = try_out(&engine, &member, &event_type).await?;
    Ok(Json(json!({ "ok": true, "channelId": channel_id })).into_response())
}

/// Posts the message, and gives the channel it is in.
pub async fn try_out(
    engine: &AEngine,
    member: &InGuild,
    event_type: &str,
) -> Result<String, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, member).await?;
    let Some(kind) = EVENT_TYPES.into_iter().find(|kind| *kind == event_type) else {
        let why = t("api.log_event_kind_unknown");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    if server::server(guild_id).await?.is_none() {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let of_modules = json!(module_channels(db, guild_id).await?);
    let of_module = of_modules.get(kind).and_then(|channel| channel.as_str());
    let Some(channel_id) = channel_for(db, guild_id, kind, of_module).await? else {
        let why = json!({ "error": t("api.log_trial_nowhere"), "reason": "no_channel" });
        return Err(Failure::Refused(StatusCode::CONFLICT, why));
    };

    let lang = language::spoken_on(db, guild_id).await;
    let by = member.session.username.as_str();
    let embed = Embed {
        title: lang.get("defaults.log_trial_title").into_owned(),
        description: Some(lang.format("defaults.log_trial_text", &[kind])),
        color: 0x58_65_f2,
        footer: Some(lang.format("defaults.log_trial_footer", &[by])),
        timestamp: iso_date(&Utc::now().naive_utc()),
        ..Embed::default()
    };
    match post(&channel_id, &Message::embed(embed)).await {
        Ok(_) => Ok(channel_id),
        Err(DiscordError::Refused(_)) => {
            let why = json!({
                "error": t("api.log_trial_refused"),
                "reason": "send_failed",
                "channelId": channel_id,
            });
            Err(Failure::Refused(StatusCode::CONFLICT, why))
        }
        Err(error) => Err(error.into()),
    }
}
