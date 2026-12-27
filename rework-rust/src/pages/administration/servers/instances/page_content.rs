//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    API, MODES, TEXTS,
    bot_answers::{Answer, Instance, OrphanBan},
};
use administration_frame::{figures::ago, searched_list::ListTools};
use page_channels_management::choice_cards::cards;
use tools::{
    forms::shown_choices::ChoiceCard,
    writing::{
        kept_texts::kept_texts,
        local_dates::DatedText,
        translated_texts::{Texts, number, text, text_with},
    },
};

/// What `pages/administration/instances.html` shows.
#[derive(Serialize)]
pub(super) struct InstancesPage {
    /// Why there is no list.
    failure: Option<String>,
    figures: Vec<Figure>,
    tools: ListTools,
    rows: Vec<Row>,
    orphans: Vec<Orphan>,
    modes: Vec<ChoiceCard>,
    text: &'static Texts,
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

impl InstancesPage {
    pub(super) fn of(answer: Result<Answer, String>) -> Self {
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
            text: kept_texts(TEXTS),
        }
    }
}

impl Unban {
    pub(super) fn of(id: &str, name: &str) -> Self {
        let title = text_with("cns_inst_unban_title", &[("name", name)]);
        Self {
            writes: format!("POST {API}/{}/unban", urlencoding::encode(id)),
            question: format!("{title}\n{}", text("cns_inst_unban_desc")),
            said: text_with("ainst_unbanned", &[("name", name)]),
        }
    }
}

impl Row {
    pub(super) fn of(instance: Instance) -> Self {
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
    pub(super) fn of(orphan: &OrphanBan) -> Self {
        let ban = &orphan.ban;
        let client = orphan.bot_client_id.as_deref();
        let name = client.or(orphan.machine_fingerprint.as_deref());
        // Its `{date}` stays, which the browser writes; the reason comes after.
        let mut about = format!("{} · {}", ban.mode(), text("cns_inst_since"));
        if let Some(reason) = ban.reason() {
            about.push_str(" · ");
            about.push_str(reason);
        }
        Self {
            name: name.unwrap_or(&orphan.id).to_string(),
            about: DatedText::said(&about, ban.at()),
            unban: client.map(|id| Unban::of(id, id)),
        }
    }
}
