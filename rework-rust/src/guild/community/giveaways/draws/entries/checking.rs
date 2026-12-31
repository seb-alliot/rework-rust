//! What a member lacks to enter a draw, read at the click. What can't be read lets them
//! through: a failure must not close a draw.
use runique::prelude::*;

use crate::{
    draws::{
        conditions::{
            eligibility::{known, meets},
            server_conditions::conditions_of,
            shown_conditions, topgg,
        },
        display::{look::Settings, server_texts::in_message},
        named,
    },
    entry_conditions::{EntryCondition, usable},
};
use base_discord::server_content::server::{self, Member};
use entities_community_life::giveaway::Model;

/// What the button that checks the conditions, without entering, answers.
pub async fn check(
    engine: &AEngine,
    guild_id: &str,
    giveaway_id: &str,
    member: &Member,
) -> Result<String, DbErr> {
    let db = &engine.db;
    let settings = Settings::read(engine, guild_id).await?;
    let shown = settings.in_force.shown(guild_id);
    let said = |key: &str| settings.in_force.lang().get(key).into_owned();
    let draw = named(db, guild_id, giveaway_id).await?;
    let Some(draw) = draw.filter(|draw| !draw.ended) else {
        return Ok(said("bot.gvw_join_ended"));
    };
    if shown.blocked_user_ids.iter().any(|id| id == member.id()) {
        return Ok(said("bot.gvw_blocked_user"));
    }
    let conditions = own_conditions(&draw).unwrap_or_else(|| conditions_of(&shown));
    let lacking = lacking(engine, guild_id, &draw, conditions, member).await;
    if lacking.is_empty() {
        return Ok(said("bot.gvw_check_ok"));
    }
    let look = settings.look_of(db, &draw).await?;
    let listed = shown_conditions::lacking(&lacking, look.lang);
    Ok(in_message(&listed, &look))
}

/// The conditions of the draw itself; `None` for one older than them, which follows those
/// of the server.
pub(in crate::draws) fn own_conditions(draw: &Model) -> Option<Vec<EntryCondition<'_>>> {
    let stored = draw.conditions.as_ref();
    stored.filter(|stored| !stored.is_null()).map(usable)
}

/// Those of `conditions` the member doesn't meet, all those of a group when they meet none.
pub(in crate::draws) async fn lacking<'a>(
    engine: &AEngine,
    guild_id: &str,
    draw: &Model,
    conditions: Vec<EntryCondition<'a>>,
    member: &Member,
) -> Vec<EntryCondition<'a>> {
    let mut met = Vec::with_capacity(conditions.len());
    for condition in &conditions {
        met.push(is_met(engine, guild_id, draw, condition, member).await);
    }
    let is_lacking = |(condition, is_met): (&EntryCondition, &bool)| match condition.group {
        None => !is_met,
        Some(group) => {
            let mut others = conditions.iter().zip(&met);
            !others.any(|(other, is_met)| *is_met && other.group == Some(group))
        }
    };
    let are_lacking: Vec<bool> = conditions.iter().zip(&met).map(is_lacking).collect();
    let conditions = conditions.into_iter().zip(are_lacking);
    conditions
        .filter_map(|(condition, is_lacking)| is_lacking.then_some(condition))
        .collect()
}

async fn is_met(
    engine: &AEngine,
    guild_id: &str,
    draw: &Model,
    condition: &EntryCondition<'_>,
    member: &Member,
) -> bool {
    let user_id = member.id();
    match condition.kind {
        "banner" => match server::ask_user(user_id).await {
            Ok(Some(user)) => user.banner.is_some(),
            _ => true,
        },
        "topgg_vote" => topgg::has_voted(user_id).await.unwrap_or(true),
        _ => {
            let candidate = [user_id.to_string()];
            let known = known(&engine.db, guild_id, draw, condition, &candidate).await;
            meets(condition, &known, guild_id, member)
        }
    }
}
