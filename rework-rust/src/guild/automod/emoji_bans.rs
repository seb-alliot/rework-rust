//! `DELETE /api/dashboard/guilds/{guild_id}/emoji-bans/{id}`: an emoji, a
//! sticker or a whole server's are allowed again.
//!
//! Listing the rules and adding one stay with the bot: it tells whether the
//! server has a jail, and recognises an emoji as Discord does.
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use serde_json::json;

use crate::guild::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::data_server,
};
use crate::{
    bot::after_write::{self, tell_bot},
    common::response::Failure,
    entities::emoji_ban_rule::{Column, Entity},
};

/// The module the rules belong to, and its section.
const AUTOMOD: &str = "automod";

#[derive(Deserialize)]
pub struct RuleInPath {
    id: String,
}

/// Refuses a server where AutoMod is off, and a member the section doesn't
/// let remove anything.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, AUTOMOD).await?.rights(AUTOMOD);
    if member.access.can_manage_settings() || rights.can_delete {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let rule: Option<(String, Option<String>, String)> = Entity::find()
        .select_only()
        .columns([Column::Kind, Column::Name, Column::Key])
        .filter(Column::Id.eq(id.as_str()))
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some((kind, name, key)) = rule else {
        let why = t("api.emoji_ban_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    Entity::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    // The bot keeps the rules in memory, and tells the pages open.
    tell_bot(&member.guild_id, after_write::EMOJI_BANS);
    let entry = journal::Entry {
        module: "AutoMod",
        action: "Emoji ou sticker autorisé à nouveau",
        details: &format!("{kind} {}", name.unwrap_or(key)),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
