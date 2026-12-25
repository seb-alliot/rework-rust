//! `GET /api/dashboard/guilds/{guild_id}/automod`: the filters of the server
//! (spam, links, capitals, mentions…) and whether the reader owns it.
//!
//! Changing them stays with the bot: it copies them to Discord's AutoMod.
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};

use super::check_read;
use base::{
    common::{database::whole_row::whole_row, web::response::Failure},
    discord::server_content::server,
};
use entities_protection::auto_mod_config::{ActiveModel, Column, Entity, Model};
use guild_core::access::InGuild;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_read(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let (filters, server) = tokio::join!(of_server(db, guild_id), server::server(guild_id));
    let filters = filters?;
    // Without Discord, the page opens as for someone who doesn't own it.
    let is_owner = server
        .inspect_err(|error| tracing::warn!(%error, guild_id, "propriétaire du serveur inconnu"))
        .is_ok_and(|server| {
            (*server)
                .as_ref()
                .is_some_and(|server| server.belongs_to(&member.session.user_id))
        });
    let answer = json!({ "config": whole_row(&filters), "isOwner": is_owner });
    Ok(Json(answer).into_response())
}

/// The filters of the server, its own even inside a network. They are written
/// all off the first time the page opens, and Discord's AutoMod is always on:
/// the bot does both when it reads them.
async fn of_server(db: &ADb, guild_id: &str) -> Result<Model, DbErr> {
    if let Some(mut saved) = Entity::find_by_id(guild_id).one(db).await? {
        if !saved.discord_auto_mod_enabled {
            Entity::update_many()
                .col_expr(Column::DiscordAutoModEnabled, Expr::value(true))
                .filter(Column::GuildId.eq(guild_id))
                .exec(db)
                .await?;
            saved.discord_auto_mod_enabled = true;
        }
        return Ok(saved);
    }
    let first = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        ..Default::default()
    };
    Entity::insert_many([first])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    Entity::find_by_id(guild_id)
        .one(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("automod_configs {guild_id}")))
}
