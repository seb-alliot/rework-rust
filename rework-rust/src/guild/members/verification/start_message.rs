//! `POST /api/verify/{guild_id}/deploy`: posts the message whose button starts the
//! verification of who presses it. The bot answers the button.
// Bot: verification.service.ts of `@kotbo/core`, `deployVerificationEmbed`.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base_database::server_part::ServerPart;
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        post,
    },
    server_content::channels,
};
use base_web::{limits::rate_limiter, request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    features::sections,
    language,
};
use guild_moderation::{asked_verifications::Wording, bot_texts::said};

const BLURPLE: u32 = 0x58_65_f2;

/// By member: each message is there to stay.
static POSTED: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(5, 60));

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    deploy(&engine, &member, text(sent.get("channelId"))).await?;
    let message = t("api.verify_message_sent");
    Ok(Json(json!({ "success": true, "message": message })).into_response())
}

/// Posts it in `channel_id`, for the moderators and above.
pub async fn deploy(engine: &AEngine, member: &InGuild, channel_id: &str) -> Result<(), Failure> {
    if !member.access.can_moderate() {
        return Err(sections::admins_only());
    }
    if !POSTED.is_allowed(&member.session.user_id) {
        let why = t("api.too_many_requests_moment");
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why));
    }
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let refused = |why: &str| Failure::wrong(why);
    let Some(wording) = Wording::of_server(db, guild_id).await? else {
        return Err(refused("api.verify_server_missing"));
    };
    let is_on: Option<bool> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::VerificationEnabled)
        .into_tuple()
        .one(db)
        .await?;
    if is_on != Some(true) {
        return Err(refused("api.verify_turned_off"));
    }
    let Some(channel) = channels::to_write_in(guild_id, channel_id).await? else {
        return Err(refused("api.verify_message_refused"));
    };

    let lang = language::spoken_on(db, guild_id).await;
    let color = wording.verification_embed_color.replace('#', "");
    let embed = Embed {
        title: wording.verification_embed_title,
        description: Some(wording.verification_embed_desc),
        color: u32::from_str_radix(&color, 16).unwrap_or(BLURPLE),
        ..Embed::default()
    };
    let start = Button::new(
        Style::Primary,
        format!("secverif_start_{guild_id}"),
        said(lang, "x8_secverif_verify_button", &[]),
    );
    let message = Message::embed(embed).with_components(vec![Component::buttons(vec![start])]);
    if let Err(error) = post(&channel.id, &message).await {
        tracing::warn!(%error, guild_id, channel_id, "message de vérification non posté");
        return Err(refused("api.verify_message_refused"));
    }
    Ok(())
}
