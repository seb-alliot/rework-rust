//! What a celebrated member receives besides the announcement. A gift that fails doesn't
//! hold the others back.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{filled_in, parties::Party};
use crate::{answers::write_to, gifts::economy::Economy};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::server_content::server::{self, Member, Server};
use base_redis::shared_with_bot::forget_key;
use discord_shared::{language::said_with, servers};
use entities_community_life::{birthday_celebration as celebration, birthday_config as config};
use entities_progression::xp_boost;
use guild_core::{network::data_server_of, placeholders};
use guild_progression::{
    belongings, coins,
    levels::xp::{self, Given, LEVELING},
    silent_role_gifts,
};

/// How long the role of the day is worn, and the XP boost lasts.
const HOURS: i32 = 24;

pub async fn give(party: &Party<'_>, server: &Server, member: &Member, year: i32, lang: Lang) {
    let (guild_id, user_id) = (party.guild_id, member.id());
    if let Some(settings) = party.known.settings(guild_id) {
        let role_id = filled_in(settings.role_id.as_ref());
        give_role(party, user_id, role_id, Some(HOURS), "Anniversaire").await;
        let role_id = filled_in(settings.gift_role_id.as_ref());
        give_role(party, user_id, role_id, None, "Cadeau d'anniversaire").await;
        match given_elsewhere(party, user_id, year).await {
            Ok(others) => give_shared(party, settings, &others, user_id).await,
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, "cadeaux d'anniversaire non versés");
            }
        }
        if settings.dm_enabled {
            let text = match filled_in(settings.dm_message.as_ref()) {
                Some(template) => placeholders::filled(template.trim(), server, Some(member)),
                None => said_with(lang, "bday_dm_default", &[("server", &server.name)]),
            };
            write_to(user_id, &server.name, text, lang).await;
        }
    }
    let event = BusinessEvent::MemberBirthday {
        user_id: user_id.to_string(),
    };
    announce(guild_id, &event);
}

async fn give_role(
    party: &Party<'_>,
    user_id: &str,
    role_id: Option<&str>,
    hours: Option<i32>,
    reason: &str,
) {
    let Some(role_id) = role_id else {
        return;
    };
    let (engine, guild_id) = (party.engine, party.guild_id);
    let given = silent_role_gifts::give(engine, guild_id, user_id, role_id, hours, reason).await;
    if let Err(error) = given {
        tracing::warn!(%error, guild_id, user_id, role_id, "rôle d'anniversaire non donné");
    }
}

/// The settings of the servers of the network that celebrated the member this year.
async fn given_elsewhere<'a>(
    party: &Party<'a>,
    user_id: &str,
    year: i32,
) -> Result<Vec<&'a config::Model>, DbErr> {
    let others = party.servers.iter().map(String::as_str);
    let others: Vec<&str> = others.filter(|id| *id != party.guild_id).collect();
    if others.is_empty() {
        return Ok(Vec::new());
    }
    let celebrating: Vec<String> =
        search!(celebration::Entity => GuildId in (others), UserId eq user_id, Year eq year)
            .into_select()
            .select_only()
            .column(celebration::Column::GuildId)
            .into_tuple()
            .all(&party.engine.db)
            .await?;
    let known = party.known;
    Ok(celebrating
        .iter()
        .filter_map(|id| known.settings(id))
        .collect())
}

/// The coins, the item and the XP. A network keeps them together: what one of its servers
/// gave already isn't given again by the `others`.
async fn give_shared(
    party: &Party<'_>,
    settings: &config::Model,
    others: &[&config::Model],
    user_id: &str,
) {
    let (engine, guild_id) = (party.engine, party.guild_id);
    let db = &engine.db;
    let economy_data_id = coins::server_of(db, guild_id).await;
    let economy_data_id = economy_data_id.as_str();
    let is_new = |others: &[&config::Model], gives: fn(&config::Model) -> bool| {
        gives(settings) && !others.iter().any(|other| gives(other))
    };
    let gives_item = |settings: &config::Model| filled_in(settings.gift_item_id.as_ref()).is_some();
    let is_on =
        (gives_item(settings) || settings.gift_coins > 0) && has_economy(engine, guild_id).await;
    // Where the module is off, nothing was given.
    let mut with_economy = Vec::new();
    if is_on {
        for other in others {
            if has_economy(engine, &other.guild_id).await {
                with_economy.push(*other);
            }
        }
    }
    if is_on
        && is_new(&with_economy, gives_item)
        && let Some(item_id) = filled_in(settings.gift_item_id.as_ref())
        && let Err(error) = belongings::give_item(db, economy_data_id, user_id, item_id, 1).await
    {
        tracing::warn!(%error, guild_id, user_id, "objet d'anniversaire non donné");
    }
    if is_on
        && is_new(&with_economy, |settings| settings.gift_coins > 0)
        && let Err(error) =
            coins::give(db, economy_data_id, user_id, i64::from(settings.gift_coins)).await
    {
        tracing::warn!(%error, guild_id, user_id, "pièces d'anniversaire non versées");
    }
    let mut with_levels = Vec::new();
    if settings.gift_xp > 0 {
        for other in others {
            // Unreadable, it is held to have given: better once too few than twice.
            if !matches!(
                servers::runs(engine, &other.guild_id, LEVELING).await,
                Ok(false)
            ) {
                with_levels.push(*other);
            }
        }
    }
    if is_new(&with_levels, |settings| settings.gift_xp > 0) {
        // Nothing on a server without levels: `xp::give` checks it.
        let amount = i64::from(settings.gift_xp);
        let given = xp::give(engine, guild_id, user_id, amount, Given::default());
        if let Err(error) = Box::pin(given).await {
            tracing::warn!(%error, guild_id, user_id, "XP d'anniversaire non versée");
        }
    }
    if is_new(others, |settings| settings.gift_xp_boost > 0.0)
        && let Err(error) = boost(party, user_id, settings.gift_xp_boost).await
    {
        tracing::warn!(%error, guild_id, user_id, "boost d'anniversaire non créé");
    }
}

async fn has_economy(engine: &AEngine, guild_id: &str) -> bool {
    match Economy::of(engine, guild_id).await {
        Ok(economy) => economy.is_on,
        Err(error) => {
            tracing::warn!(%error, guild_id, "économie illisible");
            false
        }
    }
}

/// A boost of the member alone, which nothing announces: the party does.
async fn boost(party: &Party<'_>, user_id: &str, multiplier: f64) -> Result<(), DbErr> {
    let db = &party.engine.db;
    let starts_at = now();
    let data_id = data_server_of(db, party.guild_id, xp_boost::Entity).await;
    let given_by = server::bot_id().await;
    let row = xp_boost::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id),
        multiplier: Set(multiplier),
        starts_at: Set(starts_at),
        ends_at: Set(starts_at + TimeDelta::hours(i64::from(HOURS))),
        user_id: Set(Some(user_id.to_string())),
        created_by_id: Set(Some(given_by.unwrap_or_else(|_| "birthday".to_string()))),
        created_at: Set(starts_at),
        ..Default::default()
    };
    xp_boost::Entity::insert(row)
        .exec_without_returning(db)
        .await?;
    // Each server keeps the boosts it uses for a minute.
    for guild_id in party.servers {
        forget_key(party.engine, &format!("guild:{guild_id}:xp_boosts")).await;
    }
    Ok(())
}
