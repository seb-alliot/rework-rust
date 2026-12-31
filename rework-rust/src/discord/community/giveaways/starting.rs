//! `/giveaway start`: what is typed comes before what the template holds.
use runique::{prelude::tracing, translation::with_lang};

use super::command::with_id;
use base_web::response::Failure;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use guild_giveaways::{
    EntryCondition,
    draws::{self, Asked},
    templates::template_as_json,
    templates_by_name,
};

pub async fn start(call: &CommandCall, guild_id: &str) -> Result<String, Failed> {
    let name = call.text("template").filter(|name| !name.is_empty());
    let template = match name {
        Some(name) => {
            let found = templates_by_name::named(&call.engine.db, guild_id, name).await?;
            if found.is_none() {
                let refusal = said_with(call.lang, "gvw_cmd_template_unknown", &[("name", name)]);
                return Ok(refusal);
            }
            found
        }
        None => None,
    };
    let template = template.as_ref().map(template_as_json);
    let template = template.as_ref();

    let typed = |option: &str| call.integer(option).map(as_column);
    let prize = call.text("prize").or(template.map(|it| it.prize));
    let winners = typed("winners").or(template.map(|it| it.winner_count));
    let minutes = typed("duration").or(template.map(|it| it.duration_minutes));
    let (Some(prize), Some(winners), Some(minutes)) = (
        prize.filter(|prize| !prize.is_empty()),
        winners.filter(|winners| *winners != 0),
        minutes.filter(|minutes| *minutes != 0),
    ) else {
        return Ok(said(call.lang, "gvw_cmd_missing_fields"));
    };
    let chosen = call
        .channel("channel")
        .map(|channel| channel.id.to_string());
    let channel_id = chosen
        .as_deref()
        .or(template.and_then(|it| it.channel_id))
        .or(call.channel_ids.first().map(String::as_str));
    let Some(channel_id) = channel_id else {
        return Ok(said(call.lang, "gvw_cmd_bad_channel"));
    };

    let is_on = |option: &str, usual: Option<bool>| call.boolean(option).or(usual).unwrap_or(false);
    let reward = |option: &str, usual: Option<i32>| typed(option).or(usual).unwrap_or(0);
    let role_id = call.role("role").map(|role| role.id.to_string());
    let asked = Asked {
        prize,
        description: call
            .text("description")
            .or(template.and_then(|it| it.description)),
        channel_id,
        winners,
        minutes,
        xp: reward("xp", template.map(|it| it.rpg_xp)),
        coins: reward("coins", template.map(|it| it.rpg_coins)),
        item_id: call.text("item").or(template.and_then(|it| it.rpg_item_id)),
        needs_staff: is_on("validation", template.map(|it| it.need_validation)),
        ignores_bonuses: template.is_some_and(|it| it.ignore_bonuses),
        plans_event: is_on("event", template.map(|it| it.create_discord_event)),
        conditions: template.and_then(|it| it.conditions.clone()),
        more_conditions: typed_conditions(call, role_id.as_deref()),
        look: template
            .map(|it| it.style_overrides.clone())
            .unwrap_or_default(),
    };
    // Some of the reasons are written in the language being used.
    let started = draws::start(&call.engine, guild_id, &call.user_id, asked);
    Ok(match with_lang(call.lang, started).await {
        Ok(draw) => with_id(call, "gvw_cmd_created", &draw.id),
        Err(failure) => why_not(call, failure),
    })
}

/// The conditions typed, on top of those of the template or of the server.
fn typed_conditions<'a>(call: &CommandCall, role_id: Option<&'a str>) -> Vec<EntryCondition<'a>> {
    let number = |option: &str| call.integer(option).filter(|number| *number != 0);
    let votes = call.boolean("topgg_vote") == Some(true);
    [
        role_id.map(EntryCondition::role),
        number("level").map(EntryCondition::level),
        number("min_messages").map(EntryCondition::messages),
        number("account_age").map(EntryCondition::account_age),
        number("member_age").map(EntryCondition::member_age),
        votes.then(EntryCondition::topgg_vote),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A number too large for the database is past the limits of a draw anyway.
fn as_column(number: i64) -> i32 {
    i32::try_from(number).unwrap_or(if number < 0 { i32::MIN } else { i32::MAX })
}

fn why_not(call: &CommandCall, failure: Failure) -> String {
    let failure: Failed = match failure {
        refused @ Failure::Refused(..) => match refused.said() {
            Some(why) => return why,
            None => return said(call.lang, "gvw_cmd_create_failed"),
        },
        failure => failure.into(),
    };
    tracing::error!(%failure, "giveaway non créé");
    said(call.lang, "gvw_cmd_create_failed")
}
