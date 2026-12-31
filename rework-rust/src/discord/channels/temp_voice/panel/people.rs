//! Those in voice, as the menus name them.
use runique::prelude::tracing;

use base_discord::{requests::a_few_at_once, server_content::server};
use discord_shared::voices::voice;

const MOST_AT_ONCE: usize = 5;

pub struct Person {
    pub id: String,
    pub name: String,
}

/// Without the bots, whom nothing in the panel is about. By name: a menu keeps its order
/// from one drawing to the next.
pub async fn people_in(guild_id: &str, channel_id: &str) -> Vec<Person> {
    let present = voice::present_in(guild_id, channel_id);
    let asked = present.into_iter().map(|id| {
        let guild_id = guild_id.to_string();
        async move {
            let member = server::member(&guild_id, &id).await;
            (id, member)
        }
    });
    let read = a_few_at_once(MOST_AT_ONCE, asked.collect()).await;
    let mut people: Vec<Person> = read
        .into_iter()
        .filter_map(|(id, member)| {
            let member = member.inspect_err(|error| {
                tracing::warn!(%error, channel_id, member_id = id, "membre en vocal illisible");
            });
            let member = member.ok()?;
            let member = (*member).as_ref().filter(|member| !member.user.bot)?;
            let name = member.shown_name().to_string();
            Some(Person { id, name })
        })
        .collect();
    people.sort_by_cached_key(|person| (person.name.to_lowercase(), person.id.clone()));
    people
}
