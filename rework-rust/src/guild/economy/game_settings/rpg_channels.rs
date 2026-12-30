//! `/economy/rpg-channels`: the channels where the game is played. One list
//! for the four commands of the game, kept in the rules of each.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use crate::{
    command_rules::{self, Rule, discord_ids},
    enter, note,
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use guild_core::access::InGuild;

const COMMANDS: [&str; 4] = ["rpg", "raid", "market", "tower"];

/// The channels of the commands together, and whether the commands disagree:
/// they were then set one by one, from the page of command access.
fn channels(rules: &[Rule]) -> (Vec<String>, bool) {
    let lists: Vec<&[String]> = COMMANDS
        .iter()
        .map(|command| {
            rules
                .iter()
                .find(|rule| rule.command_name == *command)
                .map_or(&[][..], |rule| rule.allowed_channel_ids.as_slice())
        })
        .collect();
    let mut sorted: Vec<Vec<&String>> = lists.iter().map(|list| list.iter().collect()).collect();
    for list in &mut sorted {
        list.sort_unstable();
    }
    let diverged = sorted.windows(2).any(|pair| pair[0] != pair[1]);
    let together = discord_ids(
        lists
            .iter()
            .flat_map(|list| list.iter().map(String::as_str)),
    );
    (together, diverged)
}

/// `GET /economy/rpg-channels`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let rules = command_rules::of_server(db, &member.guild_id).await?;
    let (channel_ids, diverged) = channels(&rules);
    Ok(Json(json!({ "channelIds": channel_ids, "diverged": diverged })).into_response())
}

/// `PUT /economy/rpg-channels`: `{ channelIds }`, an empty list opening the
/// game everywhere.
pub async fn save_channels(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let Some(sent) = body.get("channelIds").and_then(|sent| sent.as_array()) else {
        let why = t("api.rpg_channels_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let mut rules = command_rules::of_server(db, &member.guild_id).await?;

    let ids = discord_ids(sent.iter().filter_map(|id| id.as_str()));
    for rule in rules.iter_mut() {
        if COMMANDS.contains(&rule.command_name.as_str()) {
            rule.allowed_channel_ids.clone_from(&ids);
        }
    }
    rules.retain(|rule| !COMMANDS.contains(&rule.command_name.as_str()) || !rule.is_blank());
    if !ids.is_empty() {
        for command in COMMANDS {
            if rules.iter().all(|rule| rule.command_name != command) {
                let mut rule = Rule::open(command);
                rule.allowed_channel_ids.clone_from(&ids);
                rules.push(rule);
            }
        }
    }

    command_rules::save(db, &member.guild_id, &rules).await?;

    let (channel_ids, _) = channels(&rules);
    let details = if channel_ids.is_empty() {
        "RPG autorisé dans tous les salons.".to_string()
    } else {
        format!(
            "{} salon(s) autorisé(s) pour /rpg et /raid.",
            channel_ids.len()
        )
    };
    note(db, &member, "Mise à jour salons RPG", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "channelIds": channel_ids, "diverged": false })).into_response())
}
