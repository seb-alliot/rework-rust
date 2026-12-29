//! `/dashboard/{guild_id}/security/anti-raid/{tab}`: what guards the server
//! against raids, as `AntiRaid.svelte`. Each tab saves its own settings; what
//! acts at once (Shield, the switches of emergency, the queues, Vision) is
//! written from its button (`actions.rs`, `vision_actions.rs`).
mod actions;
mod page_answers;
mod page_content;
mod queues;
mod routes;
mod saved_settings;
mod settings;
mod settings_apart;
mod shield;
mod texts;
mod vision;
mod vision_actions;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::visit::member_visit::Visit;
use page_content::show;
use page_settings_cards::Config;
use saved_settings::{Saved, save_settings};
use tools::page::page_links::link_to;

pub use self::{
    actions::{
        create_shield_status, decide_invite, decide_report, provision_jail, publish_shield_panel,
        quarantine_lineage, set_shield_level, switch_emergency,
    },
    settings_apart::{create_invitation, create_public_channel, save_transparency},
    vision_actions::{change_image, change_list, create_list, judge_image},
};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/anti_raid.html";

/// What is under the header of the page, which its tabs and its forms bring back.
const PARTS: &str = "pages/dashboard/security/_anti_raid.html";

const PATH: &str = "/security/anti-raid";

const MODULE: &str = "raid_protection";

/// The first is at the address of the page itself.
const TABS: [(&str, &str, &str); 7] = [
    ("detection", "arx_tab_detection", "shield-alert"),
    ("captcha", "arx_tab_captcha", "user-check"),
    ("scams", "arx_tab_scams", "fish"),
    ("vision", "sec_tab_antiraid_vision", "image-off"),
    ("jail", "sec_tab_antiraid_jail", "lock"),
    ("invites", "arx_tab_invites", "link"),
    ("queues", "arx_tab_queues", "inbox"),
];

#[derive(Clone, Default, Deserialize)]
pub struct Asked {
    /// `queues`: the member whose invites are traced.
    user: Option<String>,
    /// `vision`: the list opened, `server` for the server's catalog.
    list: Option<String>,
}

impl Asked {
    /// The same as a button of the page sends it back.
    fn sent(request: &Page) -> Self {
        let sent = |name: &str| {
            let sent = request.prisme.checked_data()?.get(name)?;
            Some(sent.clone()).filter(|value| !value.is_empty())
        };
        Self {
            user: sent("user"),
            list: sent("list"),
        }
        .checked()
    }

    /// Without what can't be a member or a list.
    fn checked(self) -> Self {
        let user = self.user.map(|user| user.trim().to_string());
        let may_be_id = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        Self {
            user: user.filter(|user| is_discord_id(user)),
            list: self.list.filter(|list| list.chars().all(may_be_id)),
        }
    }

    /// The address of `tab` with it.
    fn address(&self, guild_id: &str, tab: &str) -> String {
        let here = link_to(guild_id, &format!("{PATH}/{tab}"));
        match (&self.user, &self.list) {
            (Some(user), _) => format!("{here}?user={user}"),
            (_, Some(list)) => format!("{here}?list={list}"),
            _ => here,
        }
    }
}

/// `/raid-protection`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    config: Config,
    report_stats: Option<ReportStats>,
    #[serde(default)]
    pending_invites: i64,
    #[serde(default)]
    scam_image_count: i64,
}

#[derive(Deserialize)]
struct ReportStats {
    pending: i64,
}

/// The tab the address names, the first one for a name it doesn't know.
fn tab_of(request: &Page) -> &'static str {
    let asked = request.get_path("tab").unwrap_or_default();
    TABS.iter()
        .map(|(tab, ..)| *tab)
        .find(|tab| *tab == asked)
        .unwrap_or("detection")
}

pub async fn anti_raid(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let tab = tab_of(&request);
    show(&engine, &visit, request, tab, asked.checked(), None).await
}
