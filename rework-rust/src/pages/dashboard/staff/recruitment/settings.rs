//! The settings of the recruitment: where its journal and its interviews go,
//! what refuses an application by itself, and what each role may do in it.
use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

use super::MODULE;
use base_discord::server_content::channel_lists as channels;
use base_discord::server_content::server;
use dashboard_frame::{
    people::role_rights::RoleRights,
    visit::{member_visit::Visit, server_choices},
};
use guild_recruitment::auto_refusal::AutoRefusal;
use state_answer::read_state;
use tools::forms::form_choices::{Choice, with_missing_choices};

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
    channels: Vec<Choice>,
    categories: Vec<Choice>,
    journal: String,
    category: String,
    refusal: Refusal,
    rights: Option<RoleRights>,
}

#[derive(Serialize)]
struct Refusal {
    is_on: bool,
    min_age: i32,
    oldest: i32,
    min_length: i32,
    longest: i32,
    needs_mic: bool,
}

impl Settings {
    /// Nothing is picked when the bot doesn't answer, as in the dashboard.
    pub async fn ask(visit: &Visit) -> Result<Self, DbErr> {
        let Extension(engine) = visit.engine();
        let (saved, refusal, channels, server, rights) = tokio::join!(
            read_state::<Saved>(visit),
            AutoRefusal::of_server(&engine.db, visit.guild_id()),
            server_choices::writable_channels(visit),
            server::server(visit.guild_id()),
            RoleRights::ask(visit, MODULE),
        );
        let saved = saved.unwrap_or_default();
        let refusal = refusal?;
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
        Ok(Self {
            refusal: Refusal {
                is_on: refusal.enabled,
                min_age: refusal.min_age,
                oldest: AutoRefusal::OLDEST,
                min_length: refusal.min_length,
                longest: AutoRefusal::LONGEST,
                needs_mic: refusal.require_mic,
            },
            channels: with_missing_choices(channels.unwrap_or_default(), &[&journal], "#"),
            categories: with_missing_choices(categories, &[&category], ""),
            journal: journal.unwrap_or_default(),
            category: category.unwrap_or_default(),
            rights,
        })
    }
}
