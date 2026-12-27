//! What a reward of the game may be made of: an item players can own, a title
//! of the server, a role the bot may give.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue, Condition};

use crate::{refused, refused_by_bot};
use base_discord::{
    rights::{bot_rights, permissions::ADMINISTRATOR},
    server_content::server,
};
use base_web::response::Failure;
use entities_games::{rpg_item as item, rpg_title as title};
use guild_core::access::InGuild;

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

/// The items a server plays with: its own and the shipped ones.
pub(crate) fn items_of(data_id: &str) -> Condition {
    Condition::any()
        .add(item::Column::GuildId.is_null())
        .add(item::Column::GuildId.eq(data_id))
}

/// What `column` was set to, when it isn't left out nor emptied.
pub(crate) fn named(column: &ActiveValue<Option<String>>) -> Option<&str> {
    column.try_as_ref()?.as_deref()
}

/// Refuses the name of an item the server doesn't have: it would be announced
/// and never given.
pub(crate) async fn check_items(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    names: &[&str],
) -> Result<(), Failure> {
    if names.is_empty() {
        return Ok(());
    }
    let known: HashSet<String> = item::Entity::find()
        .select_only()
        .column(item::Column::Name)
        .filter(items_of(data_id))
        .filter(item::Column::Name.is_in(names.iter().copied()))
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    match names.iter().find(|name| !known.contains(**name)) {
        None => Ok(()),
        Some(name) => {
            let why = "x5_dungeon_unknown_item";
            Err(refused_by_bot(db, member, WRONG, why, &[("name", name)]).await)
        }
    }
}

/// Refuses a title of another server.
pub(crate) async fn check_titles(
    db: &ADb,
    data_id: &str,
    title_ids: &[&str],
) -> Result<(), Failure> {
    let wanted: HashSet<&str> = title_ids.iter().copied().collect();
    if wanted.is_empty() {
        return Ok(());
    }
    let count = wanted.len() as u64;
    let wanted: Vec<&str> = wanted.into_iter().collect();
    let known = title::Entity::find()
        .filter(title::Column::GuildId.eq(data_id))
        .filter(title::Column::Id.is_in(wanted))
        .count(db)
        .await?;
    if known < count {
        return Err(refused(WRONG, "api.game_title_elsewhere"));
    }
    Ok(())
}

/// Refuses a role the bot couldn't give, or that makes an administrator.
pub(crate) async fn check_role(db: &ADb, member: &InGuild, role_id: &str) -> Result<(), Failure> {
    let guild_id = member.guild_id.as_str();
    let known = server::server(guild_id).await?;
    let why = match known.as_ref() {
        None => Some("x5_guild_not_found"),
        Some(known) => match known.roles.iter().find(|role| role.id == role_id) {
            None => Some("x5_firstkill_role_missing"),
            Some(role) if role.id == guild_id => Some("x5_firstkill_role_everyone"),
            Some(role) if role.managed => Some("x5_firstkill_role_managed"),
            Some(role) if role.grants(ADMINISTRATOR) => Some("x5_firstkill_role_admin"),
            Some(role) => {
                let rights = bot_rights::on_server(guild_id).await;
                let can_give = rights.is_some_and(|rights| rights.is_over(role));
                (!can_give).then_some("x5_firstkill_role_not_editable")
            }
        },
    };
    match why {
        None => Ok(()),
        Some(why) => Err(refused_by_bot(db, member, WRONG, why, &[]).await),
    }
}
