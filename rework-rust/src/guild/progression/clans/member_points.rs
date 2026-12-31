//! Points several members gain at once for their clans: a drop, a raid, a
//! quest.
use runique::prelude::*;

use super::{
    KnownClan, ServerClans,
    contributions::{self, Points},
    main_accounts, of_server,
    points_feed::Group,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::{data_server::data_server, server_part::ServerPart};
use base_discord::server_content::server;
use base_redis::shared_with_bot::forget_key;

/// The points a member gains, already counted.
#[derive(Clone)]
pub struct Award {
    pub user_id: String,
    pub amount: i64,
}

/// The clan of a member: their role on Discord says it, nothing else does.
pub fn clan_among<'a>(clans: &'a [KnownClan], member: &server::Member) -> Option<&'a KnownClan> {
    clans.iter().find(|clan| member.has_role(&clan.role_id))
}

/// Gives each member their points, and says what each really got. Nothing
/// happens on a server without clans, nor for who is in none, left the server
/// or is a bot: these are usual. A failure only costs the member it is about.
///
/// `group` shows them together with others given later, in the channel that
/// follows the points.
pub async fn award(
    engine: &AEngine,
    guild_id: &str,
    from: &'static str,
    awards: &[Award],
    group: Option<&Group>,
) -> Result<HashMap<String, i64>, DbErr> {
    let db = &engine.db;
    let mut granted = HashMap::new();
    let awards: Vec<&Award> = awards.iter().filter(|award| award.amount > 0).collect();
    if awards.is_empty() {
        return Ok(granted);
    }
    let Some(settings) = ServerClans::of_server(db, guild_id).await? else {
        return Ok(granted);
    };
    if !settings.clans_enabled {
        return Ok(granted);
    }
    let data_id = data_server(db, guild_id).await;
    let clans = of_server(db, &data_id).await?;
    if clans.is_empty() {
        return Ok(granted);
    }
    let user_ids: Vec<&str> = awards.iter().map(|award| award.user_id.as_str()).collect();
    let mains = main_accounts(db, &data_id, &user_ids).await?;

    for award in awards {
        let user_id = award.user_id.as_str();
        let member = match server::member(guild_id, user_id).await {
            Ok(member) => member,
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, "membre illisible, points de clan non versés");
                continue;
            }
        };
        let Some(member) = member.as_ref().as_ref().filter(|member| !member.user.bot) else {
            continue;
        };
        let Some(clan) = clan_among(&clans, member) else {
            continue;
        };
        let account = mains.get(user_id).map_or(user_id, String::as_str);
        let points = Points::new(
            &clan.id,
            account,
            settings.current_clan_season,
            award.amount,
        );
        let credited =
            contributions::credit(db, guild_id, points, from, |_| award.amount, group).await;
        match credited {
            Ok(_) => {
                granted.insert(award.user_id.clone(), award.amount);
            }
            Err(error) => {
                tracing::error!(%error, guild_id, user_id, "points de clan non versés");
            }
        }
    }
    if !granted.is_empty() {
        tell_changed(engine, guild_id).await;
    }
    Ok(granted)
}

/// Makes the pages show the new scores: those open, and the public ones, kept
/// for thirty seconds otherwise.
pub async fn tell_changed(engine: &AEngine, guild_id: &str) {
    tell_pages(guild_id, live_updates::CLANS);
    for page in ["public-clans", "public-rpg"] {
        forget_key(engine, &format!("guild:{guild_id}:{page}")).await;
    }
}
