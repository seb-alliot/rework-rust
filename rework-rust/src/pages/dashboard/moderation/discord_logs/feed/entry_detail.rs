//! An entry in full, beside the list.
use runique::prelude::*;

use super::{
    PATH,
    address::Address,
    changes::{Change, ChangedValues},
    days::{entry_address, module_link},
    entries::{LogEntry, Said, TargetKind},
    module_pages::color_of,
    server_names::{Person, ServerNames},
};
use crate::text_comparison::ChangedLine;
use base_web::public_address::api_url;
use base_writing::journal_texts::translated;
use page_journal_table::details::Details;
use tools::{
    page::page_links::link_to,
    writing::{
        clock::{Clock, long_day},
        translated_texts::{ago, text_with},
    },
};

/// The module whose color the files of the members have.
const MEMBERS: &str = "Membres";

/// As `log_detail` of `components/logs/entry_detail.html` takes it.
#[derive(Serialize)]
pub struct Detail {
    id: String,
    actor: Person,
    verb: String,
    target: Option<DetailTarget>,
    when: String,
    ago: String,
    module: String,
    color: &'static str,
    module_href: Option<String>,
    channel: Option<String>,
    roles: Vec<RoleLink>,
    changes: Vec<ShownChange>,
    details: Option<Details>,
    links: Links,
    module_address: String,
    actor_address: String,
    actor_color: &'static str,
    members_color: &'static str,
    undo: Option<String>,
    transcript_address: Option<String>,
    link: String,
    related: Vec<Related>,
    is_sensitive: bool,
    is_undone: bool,
}

#[derive(Serialize)]
struct DetailTarget {
    kind: TargetKind,
    href: Option<String>,
    #[serde(flatten)]
    person: Person,
}

#[derive(Serialize)]
struct RoleLink {
    name: String,
    href: String,
}

#[derive(Serialize)]
struct ShownChange {
    key: String,
    lines: Vec<ChangedLine>,
    before: Side,
    after: Side,
}

#[derive(Default, Serialize)]
struct Side {
    text: String,
    href: Option<String>,
}

/// The names of the links, filled.
#[derive(Serialize)]
struct Links {
    actor: String,
    target: String,
    card: String,
    page: String,
    module: String,
    by_actor: String,
}

/// What the same person did that day.
#[derive(Serialize)]
struct Related {
    address: String,
    time: String,
    said: String,
}

fn role_sheet(guild_id: &str, role_id: &str) -> String {
    link_to(guild_id, &format!("/roles/{role_id}"))
}

impl Detail {
    /// `transcript_address`: the window that transcribes what was said around it.
    pub fn of(
        entry: LogEntry,
        related: &[LogEntry],
        address: &Address,
        transcript_address: Option<String>,
        names: &ServerNames,
        clock: &Clock,
    ) -> Self {
        let guild_id = names.names.guild_id.as_str();
        let actor = names.author(&entry.actor);
        let target = entry.target.as_ref().map(|target| {
            let member = (target.kind == TargetKind::Member).then_some(target.id.as_str());
            let is_role = target.kind == TargetKind::Role && !target.id.is_empty();
            DetailTarget {
                kind: target.kind,
                href: is_role.then(|| role_sheet(guild_id, &target.id)),
                person: names.person(member, &target.name),
            }
        });
        let named = |name: &str, key: &str, value: &str| text_with(name, &[(key, value)]);
        let target_name = target.as_ref().map_or("", |target| &target.person.name);
        let module = translated(&entry.module);
        let links = Links {
            actor: named("lgj_open_card", "name", &actor.name),
            target: named("lgj_open_card", "name", target_name),
            card: named("lgj_card_of", "name", &actor.name),
            page: named("lgj_page_of", "module", &module),
            module: named("lgj_more_on_module", "module", &module),
            by_actor: named("lgj_more_by_actor", "name", &actor.name),
        };
        let line = match &entry.said {
            Said::Line(line) => line,
            Said::Text { whole, .. } => whole,
        };
        let details = (!line.is_empty())
            .then(|| Details::of(line, entry.channel_id.as_deref(), &names.names));
        let related = related.iter().map(|other| Related {
            address: entry_address(address, guild_id, &other.id),
            time: clock.time(&other.at),
            said: match other.detail(&names.names) {
                detail if detail.is_empty() => translated(&other.verb),
                detail => format!("{} · {detail}", translated(&other.verb)),
            },
        });
        let roles = entry.role_ids.iter().filter_map(|id| {
            Some(RoleLink {
                name: names.role_name(id)?.to_string(),
                href: role_sheet(guild_id, id),
            })
        });
        let page = address.to(guild_id, PATH, &[("entry", &entry.id)]);
        Self {
            when: format!(
                "{} · {}",
                long_day(clock.date(&entry.at)),
                clock.time(&entry.at)
            ),
            ago: ago(&entry.at),
            color: color_of(&entry.module),
            module_href: module_link(&entry, guild_id),
            channel: names.channel(entry.channel_id.as_deref()),
            roles: roles.collect(),
            details,
            links,
            module_address: address.with(guild_id, |address| {
                address.view.modules = vec![entry.module.clone()];
            }),
            actor_address: address.with(guild_id, |address| {
                address.view.who = vec![entry.actor.name.clone()];
            }),
            actor_color: color_of(&actor.name),
            members_color: color_of(MEMBERS),
            // Nothing in the logs can be undone yet.
            undo: None,
            transcript_address,
            link: format!("{}{page}", api_url()),
            related: related.collect(),
            is_sensitive: entry.is_sensitive,
            is_undone: false,
            id: entry.id,
            actor,
            verb: translated(&entry.verb),
            target,
            module,
            changes: entry.changes.into_iter().map(ShownChange::of).collect(),
        }
    }
}

impl ShownChange {
    fn of(change: Change) -> Self {
        let side = |text| Side { text, href: None };
        let (lines, before, after) = match change.values {
            ChangedValues::Lines(lines) => (lines, Side::default(), Side::default()),
            ChangedValues::BeforeAfter(before, after) => (Vec::new(), side(before), side(after)),
        };
        Self {
            key: change.key,
            lines,
            before,
            after,
        }
    }
}
