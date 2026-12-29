//! The profiles of a member no server knows yet, opened on those they share
//! with the bot without waiting for a first message.
use runique::{prelude::*, utils::aliases::ADb};

use super::AVATAR;
use crate::{network::data_servers, user::guilds};
use base_auth::session::Session;
use base_database::db::now;
use base_discord::server_content::server::{self, Member};
use base_discord_people::identities::avatar_of;
use base_writing::{format::created_at_of_id, sent_values::date_in};
use entities_servers::{
    guild,
    member_profile::{ActiveModel, Column, Entity},
};

/// Without the list of their servers, or without an answer from Discord,
/// nothing is opened: the caller says there is no profile.
pub async fn open_on_shared_servers(db: &ADb, session: &Session) -> Result<(), DbErr> {
    let user_id = session.user_id.as_str();
    let Some(token) = session.access_token() else {
        return Ok(());
    };
    let asked = tokio::try_join!(guilds::of_member(user_id, &token, false), guilds::of_bot());
    let (mine, present) = match asked {
        Ok(asked) => asked,
        Err(error) => {
            tracing::warn!(%error, user_id, "fiches de membre non ouvertes");
            return Ok(());
        }
    };
    let present: HashSet<&str> = present.iter().map(|guild| guild.id.as_str()).collect();
    let shared: Vec<&str> = mine
        .iter()
        .map(|guild| guild.id.as_str())
        .filter(|id| present.contains(id))
        .collect();
    if shared.is_empty() {
        return Ok(());
    }
    // A profile belongs to a server the database knows.
    let known: Vec<String> = search!(guild::Entity => Id in (shared.clone()))
        .into_select()
        .select_only()
        .column(guild::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    let kept_on = data_servers(db, &shared).await;

    let mut opened: HashMap<&str, ActiveModel> = HashMap::new();
    for guild_id in &known {
        let data_id = kept_on.get(guild_id).unwrap_or(guild_id).as_str();
        if opened.contains_key(data_id) {
            continue;
        }
        match server::ask_member(guild_id, user_id).await {
            Ok(Some(member)) => {
                opened.insert(data_id, profile_of(guild_id, data_id, &member));
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, "membre illisible, fiche non ouverte");
            }
        }
    }
    if opened.is_empty() {
        return Ok(());
    }
    Entity::insert_many(opened.into_values())
        // The bot may have opened one meanwhile.
        .on_conflict_do_nothing_on([Column::GuildId, Column::UserId])
        .exec_without_returning(db)
        .await?;
    Ok(())
}

fn profile_of(guild_id: &str, data_id: &str, member: &Member) -> ActiveModel {
    let user = &member.user;
    let tag = user.server_tag();
    let joined_at = member.joined_at.as_deref().and_then(date_in);
    let opened_at = now();
    ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user.id.clone()),
        user_tag: Set(Some(user.tag())),
        username: Set(Some(user.username.clone())),
        global_name: Set(user.global_name.clone()),
        display_name: Set(Some(member.shown_name().to_string())),
        avatar_url: Set(avatar_of(guild_id, member, AVATAR)),
        is_bot: Set(user.bot),
        account_created_at: Set(created_at_of_id(&user.id)),
        guild_joined_at: Set(joined_at),
        roles_snapshot: Set(Some(member.role_ids().map(str::to_string).collect())),
        primary_guild_id: Set(tag.map(|(guild_id, _, _)| guild_id.to_string())),
        primary_guild_tag: Set(tag.map(|(_, tag, _)| tag.to_string())),
        primary_guild_badge: Set(tag.and_then(|(_, _, badge)| badge.map(str::to_string))),
        primary_guild_updated_at: Set(Some(opened_at)),
        first_seen_at: Set(opened_at),
        last_seen_at: Set(opened_at),
        created_at: Set(opened_at),
        updated_at: Set(opened_at),
        ..Default::default()
    }
}
