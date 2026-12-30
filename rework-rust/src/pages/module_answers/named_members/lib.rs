//! The members a page only knows the id of, by their name.
pub mod logged_messages;

use runique::prelude::*;

use base_redis::member_directory::ServerTag;
use base_writing::format::is_discord_id;
use dashboard_frame::visit::member_visit::Visit;
use guild_members::directory::identities;
use tools::{
    answers::route_answers::{query_in, read_answer},
    page::page_links::server_sheet,
    people::initial_avatars::DISCORD_IMAGES,
};

/// `/members/identities`, as the bot answers it.
#[derive(Deserialize)]
struct Identities {
    identities: HashMap<String, Option<Identity>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub display_name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    server_tag: Option<ServerTag>,
    /// The name of their account, without the `@`.
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub boosting_since: Option<DateTime<Utc>>,
}

/// The same as `components/data/server_tag.html` takes it.
#[derive(Serialize)]
pub struct ShownTag {
    pub text: String,
    pub badge_url: String,
    /// The sheet of the server it comes from.
    pub sheet: Option<String>,
}

impl Identity {
    pub fn tag(&self, guild_id: &str) -> Option<ShownTag> {
        self.server_tag.as_ref().map(|worn| ShownTag {
            text: worn.tag.clone(),
            badge_url: worn
                .badge_url
                .clone()
                .filter(|url| url.starts_with(DISCORD_IMAGES))
                .unwrap_or_default(),
            sheet: server_sheet(guild_id, &worn.guild_id),
        })
    }
}

/// The most members the bot names at once.
const MOST_NAMED: usize = 100;

/// The members of these ids; those Discord doesn't know are left out.
pub async fn members(visit: &Visit, ids: &[&str]) -> HashMap<String, Identity> {
    let mut asked: Vec<&str> = ids.iter().copied().filter(|id| is_discord_id(id)).collect();
    asked.sort_unstable();
    asked.dedup();
    asked.truncate(MOST_NAMED);
    if asked.is_empty() {
        return HashMap::new();
    }
    read_answer::<Identities>(async {
        let path = format!("/members/identities?ids={}", asked.join(","));
        identities::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
    })
    .await
    .into_iter()
    .flat_map(|answer| answer.identities)
    .filter_map(|(id, identity)| Some((id, identity?)))
    .collect()
}
