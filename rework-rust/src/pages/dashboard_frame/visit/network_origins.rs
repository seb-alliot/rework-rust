//! The names of the servers of the network, to say where a shared line comes from, as
//! `networkOrigins.svelte.ts`.
use runique::prelude::*;

use super::member_visit::Visit;
use guild_core::network::reading;
use tools::answers::route_answers::read_answer;

/// What `network::reading` answers. It refuses who doesn't administer the
/// server: nothing more is shown then.
#[derive(Deserialize)]
struct Answer {
    network: Option<Network>,
}

#[derive(Deserialize)]
struct Network {
    members: Vec<Server>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Server {
    guild_id: String,
    name: String,
}

/// Empty outside a network, or in one of a single server.
#[derive(Default)]
pub struct NetworkOrigins(HashMap<String, String>);

impl NetworkOrigins {
    pub async fn read(visit: &Visit) -> Self {
        let answer = reading::read(visit.engine(), visit.member.clone());
        let answer = read_answer::<Answer>(answer).await;
        let servers = answer.and_then(|answer| answer.network);
        let servers = servers.map(|network| network.members).unwrap_or_default();
        if servers.len() < 2 {
            return Self::default();
        }
        let named = servers
            .into_iter()
            .map(|server| (server.guild_id, server.name));
        Self(named.collect())
    }

    /// Empty for a server it doesn't know: `components/data/origin_badge.html` shows
    /// nothing.
    pub fn name_of(&self, guild_id: Option<&str>) -> String {
        guild_id
            .and_then(|id| self.0.get(id))
            .cloned()
            .unwrap_or_default()
    }
}
