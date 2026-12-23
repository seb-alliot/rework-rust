//! The settings of the recruitment: where its journal and its interviews go,
//! and what each role may do in it.
use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

use super::MODULE;
use crate::pages::dashboard::shared::route_answers::read_state;
use crate::{
    discord::server,
    guild::channels,
    pages::dashboard::shared::{
        form_choices::{self, Choice, keeping},
        member_visit::Visit,
        role_rights::RoleRights,
    },
};

/// What `/state` says of the recruitment.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    recruitment_category_id: Option<String>,
    recruitment_log_channel_id: Option<String>,
}

/// As `components/recruitment/settings.html` takes them.
#[derive(Serialize)]
pub struct Settings {
    writes: String,
    channels: Vec<Choice>,
    categories: Vec<Choice>,
    journal: String,
    category: String,
    rights: Option<RoleRights>,
}

impl Settings {
    /// Nothing is picked when the bot doesn't answer, as in the dashboard.
    pub async fn ask(visit: &Visit) -> Self {
        let (saved, channels, server, rights) = tokio::join!(
            read_state::<Saved>(visit),
            form_choices::writable_channels(visit),
            server::server(visit.guild_id()),
            RoleRights::ask(visit, MODULE),
        );
        let saved = saved.unwrap_or_default();
        let filled = |id: Option<String>| id.filter(|id| !id.is_empty());
        let journal = filled(saved.recruitment_log_channel_id);
        let category = filled(saved.recruitment_category_id);
        let server = server.ok();
        let server = server.as_ref().and_then(|server| server.as_ref().as_ref());
        let text_of = |channel: &Json, key: &str| {
            let text = channel.get(key).and_then(Json::as_str);
            text.unwrap_or_default().to_string()
        };
        let categories: Vec<Choice> = server
            .map(channels::categories)
            .unwrap_or_default()
            .iter()
            .map(|category| Choice {
                id: text_of(category, "id"),
                name: text_of(category, "name"),
            })
            .collect();
        Self {
            writes: format!(
                "PATCH /api/dashboard/guilds/{}/recruitment/config",
                visit.guild_id()
            ),
            channels: keeping(channels.unwrap_or_default(), &[&journal], "#"),
            categories: keeping(categories, &[&category], ""),
            journal: journal.unwrap_or_default(),
            category: category.unwrap_or_default(),
            rights,
        }
    }
}
