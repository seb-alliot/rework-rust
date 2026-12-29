//! The emojis and the roles of a menu already posted. Discord doesn't keep which role a
//! reaction gives, but the menu says it line by line: nobody would know where to click.
use runique::{
    prelude::serde_json::Value,
    translation::tf,
};

use super::{
    Reading,
    wording::{clean, first_emoji, text_of},
};
use crate::{
    findings::{Entity, Finding, Payload, RoleChoice},
    patterns::ROLE_MENTION,
};
use base_discord::{
    requests::messages::Posted,
    server_content::server::{Channel, Role},
};
use base_writing::sent_values::{cut_text, length};

const FEWEST_ROLES: usize = 2;
const MOST_ROLES: usize = 20;
const LONGEST_LABEL: usize = 80;
const LONGEST_TITLE: usize = 100;
/// A shorter name is found in any sentence.
const SHORTEST_NAME: usize = 3;

pub fn inspect(reading: &Reading<'_>, channel: &Channel, history: &[Posted]) -> Option<Finding> {
    let mut messages = history.iter().rev();
    messages.find_map(|message| {
        let options = choices_in(reading, message);
        (options.len() >= FEWEST_ROLES).then(|| describe(reading, channel, message, options))
    })
}

/// A role once, on the first line that names it.
fn choices_in(reading: &Reading<'_>, message: &Posted) -> Vec<RoleChoice> {
    let embeds = message
        .embeds
        .iter()
        .map(|embed| text_of(embed, "description"));
    let texts = [message.content.as_str()].into_iter().chain(embeds);
    let mut choices: Vec<RoleChoice> = Vec::new();
    for line in texts.flat_map(str::lines) {
        let Some(emoji) = first_emoji(line).and_then(|emoji| reading.usable(emoji)) else {
            continue;
        };
        let Some(role) = role_on(reading, &line.replacen(emoji, " ", 1)) else {
            continue;
        };
        if choices.iter().any(|known| known.role_id == role.id) {
            continue;
        }
        choices.push(RoleChoice {
            emoji: emoji.to_string(),
            label: cut_text(&role.name, LONGEST_LABEL).to_string(),
            role_id: role.id.clone(),
        });
    }
    choices
}

/// The role the line mentions, else the one with the longest name written in it: « Gamer
/// Pro » before « Gamer ».
fn role_on<'a>(reading: &Reading<'a>, line: &str) -> Option<&'a Role> {
    let server = reading.server;
    if let Some(mention) = ROLE_MENTION.captures(line) {
        let mentioned = server.roles.iter().find(|role| role.id == mention[1]);
        if mentioned.is_some() {
            return mentioned;
        }
    }
    let line = clean(line, usize::MAX).to_lowercase();
    let named = server.roles.iter().filter(|role| {
        length(&role.name) >= SHORTEST_NAME
            && !server.is_everyone(role)
            && line.contains(&role.name.to_lowercase())
    });
    // Of two as long, the first.
    named.rev().max_by_key(|role| length(&role.name))
}

fn describe(
    reading: &Reading<'_>,
    channel: &Channel,
    message: &Posted,
    mut options: Vec<RoleChoice>,
) -> Finding {
    let embed = message.embeds.first().unwrap_or(&Value::Null);
    let title = clean(text_of(embed, "title"), LONGEST_TITLE);
    options.truncate(MOST_ROLES);
    let count = options.len().to_string();
    let detail = if message.reactions.is_empty() {
        "api.migration_menu_detail"
    } else {
        "api.migration_menu_reacted_detail"
    };
    let told = [channel.name.as_str(), &count];
    let done = [count.as_str(), &channel.name];
    Finding {
        key: "reactionRoles.menu".to_string(),
        feature: "reactionRoles",
        title: tf("api.migration_menu_title", &[&count]),
        detail: tf(detail, &told),
        action: Some(tf("api.migration_menu_action", &done)),
        entities: vec![Entity::from(channel)],
        payload: Some(Payload::ReactionRoles {
            channel_id: channel.id.clone(),
            title: if title.is_empty() {
                reading.usual("api.migration_menu_usual_title")
            } else {
                title
            },
            options,
        }),
        work: None,
    }
}
