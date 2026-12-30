//! The texts of the server, their words between braces replaced.
use runique::prelude::tracing;

use base_bot::told::welcome::{self, Counts};
use base_discord::server_content::server::{Member, Server};
use base_security::crypto::random_bytes;
use guild_core::placeholders;

const MEMBERS: [&str; 4] = [
    "{memberCount}",
    "{membres}",
    "{members}",
    "{membreObjectif}",
];
const HUMANS: &str = "{server.human_count}";

/// One of the texts at random, those left empty apart; empty when none is left.
pub fn drawn<'a>(first: &'a str, others: &'a [String]) -> &'a str {
    let others = others.iter().map(String::as_str);
    let texts: Vec<&str> = std::iter::once(first)
        .chain(others)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect();
    if texts.is_empty() {
        return "";
    }
    let place = random_bytes::<8>().map_or(0, u64::from_le_bytes) % texts.len() as u64;
    texts[usize::try_from(place).unwrap_or(0)]
}

/// `text` for the member. Without `counts`, the members are as many as Discord estimates.
pub fn filled(text: &str, server: &Server, member: &Member, counts: Option<Counts>) -> String {
    let Some(counts) = counts else {
        return placeholders::filled(text, server, Some(member));
    };
    let members = counts.members.to_string();
    let counted = MEMBERS
        .iter()
        .fold(text.to_string(), |text, name| text.replace(name, &members))
        .replace(HUMANS, &counts.humans.to_string());
    placeholders::filled(&counted, server, Some(member))
}

/// How many members the server has right now, when one of the `texts` says it: the
/// TypeScript bot counts them as they come and go, Discord only estimates them.
pub async fn counts_for(guild_id: &str, texts: &[&str]) -> Option<Counts> {
    let says_it =
        |text: &&str| text.contains(HUMANS) || MEMBERS.iter().any(|name| text.contains(*name));
    if !texts.iter().any(says_it) {
        return None;
    }
    match welcome::counts(guild_id).await {
        Ok(counts) => Some(counts),
        Err(why) => {
            tracing::warn!(
                guild_id,
                why,
                "nombre exact de membres non lu, estimation prise"
            );
            None
        }
    }
}
