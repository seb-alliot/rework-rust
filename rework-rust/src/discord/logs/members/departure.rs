//! A member who leaves: how long they stayed, and by which invitation they had come.
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use super::{
    days, described, first_fields, inviter_named,
    profiles::{self, Added, of_account},
    text,
};
use crate::{
    journal::{self, Entry},
    messages::{case_button, lang_of},
};
use base_database::db::now;
use base_discord::{requests::messages::Embed, server_content::server::User};
use base_writing::format::iso_date;
use discord_shared::{failures::Failed, module::Heard};
use entities_measures::member_invite::{Column, Entity, Model};
use entities_servers::member_profile as profile;
use guild_core::network::data_server;

const LEFT: u32 = 0x8d_99ae;

pub async fn on_departure(heard: &Heard) -> Result<(), Failed> {
    let (Event::MemberRemove(left), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let Some(user) = described::<User>(&left.user) else {
        return Ok(());
    };
    let db = &heard.engine.db;
    let (arrival, joined_at) = match arrival_of(db, guild_id, &user.id).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, guild_id, member = user.id, "arrivée du membre illisible");
            (None, None)
        }
    };
    let row = profiles::ActiveModel {
        guild_left_at: Set(Some(now())),
        ..of_account(&user)
    };
    let saved = profiles::save(db, guild_id, row, Added::default()).await;
    let closed = close_arrivals(db, guild_id, &user.id).await;

    let (db, guild) = (db.clone(), left.guild_id.get());
    tokio::spawn(async move { tell(&db, guild, &user, arrival, joined_at).await });
    saved?;
    Ok(closed?)
}

/// Their last arrival, when it was seen, and since when they were there. The profile, which
/// the servers of a network share, only tells it without an arrival.
async fn arrival_of(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<(Option<Model>, Option<NaiveDateTime>), DbErr> {
    let arrivals = search!(Entity =>
        GuildId eq guild_id, UserId eq user_id, LeftAt isnull, desc JoinedAt);
    if let Some(arrival) = arrivals.first(db).await? {
        let joined_at = arrival.joined_at;
        return Ok((Some(arrival), Some(joined_at)));
    }
    let data_id = data_server(db, guild_id).await;
    let known = search!(profile::Entity => GuildId eq data_id.as_str(), UserId eq user_id);
    let known = known.first(db).await?;
    Ok((None, known.and_then(|known| known.guild_joined_at)))
}

async fn close_arrivals(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::LeftAt, Expr::value(now()))
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .filter(Column::LeftAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}

async fn tell(
    db: &ADb,
    guild: u64,
    user: &User,
    arrival: Option<Model>,
    joined_at: Option<NaiveDateTime>,
) {
    let lang = lang_of(db, guild).await;
    let unknown = || text(lang, "unknown");
    let stay = joined_at.map(|joined_at| days(lang, now() - joined_at));
    // An arrival nothing was found of names no invitation.
    let invited = arrival.filter(|arrival| arrival.invite_code.is_some());
    let inviter_id = invited.as_ref().and_then(|by| by.inviter_id.clone());
    let inviter_tag = invited.as_ref().and_then(|by| by.inviter_tag.clone());
    let creator = inviter_named(lang, inviter_id.as_deref(), inviter_tag.as_deref());
    let code = invited.and_then(|by| by.invite_code);

    let mut fields = first_fields(lang, &guild.to_string(), &user.id).await;
    fields.extend([
        (
            text(lang, "join_invite"),
            code.unwrap_or_else(|| text(lang, "join_invite_unknown")),
            true,
        ),
        (text(lang, "invite_creator"), creator, true),
        (text(lang, "stay"), stay.unwrap_or_else(unknown), true),
        (
            text(lang, "creator_id"),
            inviter_id.unwrap_or_else(unknown),
            true,
        ),
    ]);
    let button = match user.id.parse() {
        Ok(user) => Some(case_button(user, lang).await),
        Err(_) => None,
    };
    let entry = Entry {
        guild,
        channel: None,
        kind: "member_leave",
        embed: Embed {
            title: text(lang, "left_title"),
            color: LEFT,
            description: Some(format!("{} (<@{}>)", user.tag(), user.id)),
            fields,
            timestamp: iso_date(&now()),
            ..Embed::default()
        },
        by: None,
        buttons: button.into_iter().collect(),
        files: Vec::new(),
    };
    journal::tell(db, lang, entry).await;
}
