//! `/admin/instances`: the bots others host themselves, which report to Kotbo,
//! as `admin/Instances.svelte`. One can be cut off from here, or let back in.
use runique::prelude::*;

use super::{
    console::Console,
    figures::{ZONE, ago},
    searched_list::ListTools,
    visit::Visit,
};
use crate::{
    administration::self_hosted,
    pages::dashboard::{
        configuration::channels_management::choice_cards::{Card, Described, cards},
        shared::{
            local_dates::{DatedText, LocalDate, Written},
            route_answers::read_long_answer_or_say,
            translated_texts::{Texts, number, text, text_with, texts},
        },
    },
};

const TEMPLATE: &str = "pages/administration/instances.html";
const PATH: &str = "/admin/instances";
const API: &str = "/api/admin/instances";
const ONLINE: &str = "online";

/// What a ban does to a bot, the first one picked at first.
const MODES: [Described; 2] = [
    (
        "DISABLE_FEATURES",
        "cns_inst_mode_disable",
        &["cns_inst_mode_disable_desc"],
    ),
    (
        "SHUTDOWN",
        "cns_inst_mode_shutdown",
        &["cns_inst_mode_shutdown_desc"],
    ),
];

const TEXTS: &[&str] = &[
    "cns_actions",
    "cns_col_members",
    "cns_col_state",
    "cns_inst_about",
    "cns_inst_about_title",
    "cns_inst_active",
    "cns_inst_ban",
    "cns_inst_bot",
    "cns_inst_failed",
    "cns_inst_figures",
    "cns_inst_last_ping",
    "cns_inst_mode_disable",
    "cns_inst_mode_label",
    "cns_inst_mode_shutdown",
    "cns_inst_none",
    "cns_inst_none_desc",
    "cns_inst_none_found",
    "cns_inst_none_found_desc",
    "cns_inst_official",
    "cns_inst_official_warning",
    "cns_inst_official_warning_title",
    "cns_inst_online",
    "cns_inst_orphans",
    "cns_inst_orphans_desc",
    "cns_inst_reason",
    "cns_inst_reason_hint",
    "cns_inst_reason_ph",
    "cns_inst_silent",
    "cns_inst_unban",
    "cns_inst_version",
    "cns_refresh",
    "cns_retry",
    "cns_space_servers",
    "common_close",
    "d7_cancel",
];

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    instances: Vec<Instance>,
    orphan_bans: Vec<OrphanBan>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Instance {
    bot_client_id: String,
    bot_name: String,
    bot_avatar_url: Option<String>,
    dashboard_url: Option<String>,
    guild_count: i64,
    user_count: i64,
    version: Option<String>,
    is_self_hosted: bool,
    last_ping_at: DateTime<Utc>,
    status: String,
    ban: Option<Ban>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ban {
    reason: Option<String>,
    mode: String,
    created_at: DateTime<Utc>,
}

/// A ban whose bot no longer reports.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OrphanBan {
    id: String,
    bot_client_id: Option<String>,
    machine_fingerprint: Option<String>,
    #[serde(flatten)]
    ban: Ban,
}

/// What `pages/administration/instances.html` shows.
#[derive(Serialize)]
struct InstancesPage {
    /// Why there is no list.
    failure: Option<String>,
    figures: Vec<Figure>,
    tools: ListTools,
    rows: Vec<Row>,
    orphans: Vec<Orphan>,
    modes: Vec<Card>,
    text: Texts,
}

#[derive(Serialize)]
struct Figure {
    label: String,
    value: String,
}

#[derive(Serialize)]
struct Row {
    /// What it is searched by, and picked by.
    words: String,
    states: String,
    id: String,
    name: String,
    avatar: Option<String>,
    is_official: bool,
    address: Option<String>,
    servers: String,
    members: String,
    version: Option<String>,
    is_online: bool,
    pinged: String,
    pinged_at: String,
    ban: Option<Banned>,
    unban: Option<Unban>,
    /// Where it is banned from, what the window is titled and says once done.
    bans: String,
    ban_title: String,
    ban_said: String,
}

#[derive(Serialize)]
struct Banned {
    mode: String,
    since: DatedText,
    reason: Option<String>,
}

#[derive(Serialize)]
struct Unban {
    writes: String,
    question: String,
    said: String,
}

#[derive(Serialize)]
struct Orphan {
    name: String,
    about: DatedText,
    /// `None` for a ban on a machine alone.
    unban: Option<Unban>,
}

pub async fn instances(visit: Visit) -> Response {
    let answer = self_hosted::read(visit.engine(), visit.admin());
    let answer = read_long_answer_or_say::<Answer>(answer).await;
    let console = Console::of(&visit.session, PATH).described(text("cns_inst_desc"));
    let page = InstancesPage::of(answer);
    visit.show(TEMPLATE, &console, "instances", &page).await
}

impl InstancesPage {
    fn of(answer: Result<Answer, String>) -> Self {
        let (answer, failure) = match answer {
            Ok(answer) => (answer, None),
            Err(why) => (Answer::default(), Some(why)),
        };
        let list = &answer.instances;
        let count = |kept: fn(&Instance) -> bool| list.iter().filter(|one| kept(one)).count();
        let self_hosted = count(|one| one.is_self_hosted);
        let banned = count(|one| one.ban.is_some());
        let online = count(Instance::is_online);
        let figure = |name: &str, count: usize| Figure {
            label: text(name),
            value: number(count as i64),
        };
        Self {
            failure,
            figures: vec![
                figure("cns_inst_active_many", list.len()),
                figure("cns_view_instances", self_hosted),
                figure("cns_inst_online", online),
                figure("cns_inst_banned", banned),
            ],
            tools: ListTools::of(
                "cns_inst_search",
                ("cns_inst_count_one", "cns_inst_count_many"),
                &[
                    ("self-hosted", "cns_view_instances", self_hosted),
                    ("banned", "cns_inst_banned", banned),
                    ("", "cns_inst_all", list.len()),
                ],
            ),
            orphans: answer.orphan_bans.iter().map(Orphan::of).collect(),
            rows: answer.instances.into_iter().map(Row::of).collect(),
            modes: cards(&MODES),
            text: texts(TEXTS),
        }
    }
}

impl Instance {
    fn is_online(&self) -> bool {
        self.status == ONLINE
    }

    fn states(&self) -> String {
        let states = [
            (self.is_self_hosted, "self-hosted"),
            (self.ban.is_some(), "banned"),
        ];
        let states: Vec<&str> = states
            .into_iter()
            .filter_map(|(is_in, state)| is_in.then_some(state))
            .collect();
        states.join(" ")
    }
}

impl Ban {
    fn mode(&self) -> String {
        text(if self.mode == "SHUTDOWN" {
            "cns_inst_banned_shutdown"
        } else {
            "cns_inst_banned_disabled"
        })
    }

    fn at(&self) -> LocalDate {
        LocalDate::of(&self.created_at, Written::DayAndTime, &ZONE)
    }

    fn reason(&self) -> Option<&str> {
        self.reason.as_deref().filter(|reason| !reason.is_empty())
    }
}

impl Unban {
    fn of(id: &str, name: &str) -> Self {
        let title = text_with("cns_inst_unban_title", &[("name", name)]);
        Self {
            writes: format!("POST {API}/{}/unban", urlencoding::encode(id)),
            question: format!("{title}\n{}", text("cns_inst_unban_desc")),
            said: text_with("ainst_unbanned", &[("name", name)]),
        }
    }
}

impl Row {
    fn of(instance: Instance) -> Self {
        let name = [("name", instance.bot_name.as_str())];
        let address = instance.dashboard_url.clone();
        let address = address.filter(|address| !address.is_empty());
        let id = &instance.bot_client_id;
        Self {
            words: format!(
                "{}\n{id}\n{}",
                instance.bot_name,
                address.as_deref().unwrap_or_default()
            ),
            states: instance.states(),
            is_official: !instance.is_self_hosted,
            is_online: instance.is_online(),
            address,
            servers: number(instance.guild_count),
            members: number(instance.user_count),
            pinged: ago(Some(&instance.last_ping_at)),
            pinged_at: instance.last_ping_at.to_rfc3339(),
            ban: instance.ban.as_ref().map(|ban| Banned {
                mode: ban.mode(),
                since: DatedText::of("cns_inst_since", ban.at()),
                reason: ban.reason().map(str::to_string),
            }),
            unban: instance
                .ban
                .as_ref()
                .map(|_| Unban::of(id, &instance.bot_name)),
            bans: format!("POST {API}/{}/ban", urlencoding::encode(id)),
            ban_title: text_with("cns_inst_ban_named", &name),
            ban_said: text_with("ainst_banned", &name),
            avatar: instance.bot_avatar_url.filter(|url| !url.is_empty()),
            version: instance.version,
            id: instance.bot_client_id,
            name: instance.bot_name,
        }
    }
}

impl Orphan {
    fn of(orphan: &OrphanBan) -> Self {
        let ban = &orphan.ban;
        let client = orphan.bot_client_id.as_deref();
        let name = client.or(orphan.machine_fingerprint.as_deref());
        // Its `{date}` stays, which the browser writes; the reason comes after.
        let mut about = format!("{} · {}", ban.mode(), text("cns_inst_since"));
        if let Some(reason) = ban.reason() {
            about += &format!(" · {reason}");
        }
        Self {
            name: name.unwrap_or(&orphan.id).to_string(),
            about: DatedText::said(&about, ban.at()),
            unban: client.map(|id| Unban::of(id, id)),
        }
    }
}
