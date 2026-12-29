//! The tab of the links.
use std::borrow::Cow;

use runique::chrono::Utc;
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    figures::{
        Counted, DORMANT_DAYS, date, instant, relative, retention_tone, status_label, status_of,
        status_tone,
    },
    invite_menu::{MenuItem, menu},
};
use crate::{Asked, saved::Invite};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::writing::translated_texts::{number, text, text_with};

const STATUSES: [(&str, &str); 5] = [
    ("all", "iv_all_statuses"),
    ("active", "iv_filter_active"),
    ("suspended", "iv_filter_suspended"),
    ("expired", "iv_filter_expired"),
    ("deleted", "iv_filter_deleted"),
];

const SORTS: [(&str, &str); 4] = [
    ("createdAt", "iv_col_creation"),
    ("uses", "iv_col_uses"),
    ("joins", "iv_col_joins"),
    ("retention", "iv_retention"),
];

pub(super) fn named_source(invite: &Invite) -> Option<&str> {
    invite
        .source_label
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

#[derive(Serialize)]
pub struct InvitesTab<'a> {
    search: String,
    statuses: Vec<Choice>,
    sorts: Vec<Choice>,
    order: &'static str,
    /// The same filters, the order turned over.
    turned: String,
    is_rising: bool,
    /// The same address, the form of a provenance closed.
    cancels: String,
    rows: Vec<Row<'a>>,
    /// What the export writes, as `exportInvites` did.
    export: Vec<ExportRow<'a>>,
}

#[derive(Serialize)]
pub struct Choice {
    value: &'static str,
    label: String,
    picked: bool,
}

#[derive(Serialize)]
struct Row<'a> {
    code: &'a str,
    source: Option<&'a str>,
    /// The form of its provenance is open.
    is_named_here: bool,
    names: String,
    inviter: Option<ShownMember>,
    inviter_name: Cow<'a, str>,
    open_title: String,
    created: String,
    status: String,
    tone: &'static str,
    inviter_suspended: bool,
    is_dormant: bool,
    joined: String,
    uses: String,
    retention: String,
    retention_tone: &'static str,
    last_join: String,
    details: String,
    is_suspended: bool,
    menu: Vec<MenuItem>,
}

#[derive(Serialize)]
struct ExportRow<'a> {
    code: &'a str,
    source: &'a str,
    inviter: Cow<'a, str>,
    created_at: String,
    uses: i64,
    joins: i64,
    left: i64,
    retention: String,
    status: String,
    expires_at: String,
}

pub struct Where<'a> {
    pub asked: &'a Asked,
    /// The address of the page, whatever its tab.
    pub address: &'a str,
    /// What the buttons add to their address, for the page to come back as it is.
    pub query: &'a str,
    /// Moderates the invitations: suspends, purges, deletes, names.
    pub may_moderate: bool,
    pub here: &'a str,
    pub members: &'a MemberFiles<'a>,
    pub zone: &'a Tz,
}

pub fn invites_tab<'a>(invites: &'a [Counted<'a>], at: &Where) -> InvitesTab<'a> {
    let asked = at.asked;
    let search = asked.one("q").unwrap_or_default().trim().to_string();
    let query = search.to_lowercase();
    let status = asked
        .one("status")
        .and_then(|wanted| STATUSES.iter().find(|(value, _)| *value == wanted))
        .map_or("all", |(value, _)| *value);
    let sort = asked
        .one("sort")
        .and_then(|wanted| SORTS.iter().find(|(value, _)| *value == wanted))
        .map_or("createdAt", |(value, _)| *value);
    let is_rising = asked.one("order") == Some("asc");
    let matches =
        |value: Option<&str>| value.is_some_and(|value| value.to_lowercase().contains(&query));
    let mut shown: Vec<&Counted> = invites
        .iter()
        .filter(|one| {
            let invite = one.invite;
            query.is_empty()
                || matches(Some(invite.code.as_str()))
                || matches(invite.source_label.as_deref())
                || matches(invite.inviter_tag.as_deref())
                || matches(invite.inviter_id.as_deref())
        })
        .filter(|one| status == "all" || status_of(one.invite) == status)
        .collect();
    shown.sort_by(|a, b| {
        let order = match sort {
            "uses" => a.invite.uses.cmp(&b.invite.uses),
            "joins" => a.joined.cmp(&b.joined),
            "retention" => a.retention.cmp(&b.retention),
            _ => a.invite.created_at.cmp(&b.invite.created_at),
        };
        if is_rising { order } else { order.reverse() }
    });
    InvitesTab {
        statuses: choices(&STATUSES, status),
        sorts: choices(&SORTS, sort),
        order: if is_rising { "asc" } else { "desc" },
        turned: asked.with(
            at.here,
            &[("order", Some(if is_rising { "desc" } else { "asc" }))],
        ),
        is_rising,
        cancels: asked.with(at.here, &[("source", None)]),
        export: shown.iter().map(|one| ExportRow::of(one)).collect(),
        rows: shown
            .into_iter()
            .map(|one| Row::of(one, asked.one("source"), at))
            .collect(),
        search,
    }
}

fn choices(offered: &[(&'static str, &str)], picked: &str) -> Vec<Choice> {
    let offered = offered.iter();
    offered
        .map(|(value, label)| Choice {
            value,
            label: text(label),
            picked: *value == picked,
        })
        .collect()
}

/// Under the name the bot knows, else their id.
fn inviter_of(invite: &Invite) -> Cow<'_, str> {
    let name = invite.inviter_tag.as_deref();
    name.or(invite.inviter_id.as_deref())
        .map_or_else(|| text("iv_unknown").into(), Cow::Borrowed)
}

impl<'a> ExportRow<'a> {
    fn of(one: &Counted<'a>) -> Self {
        let invite = one.invite;
        Self {
            code: &invite.code,
            source: invite.source_label.as_deref().unwrap_or_default(),
            inviter: inviter_of(invite),
            created_at: instant(invite.created_at),
            uses: invite.uses,
            joins: one.joined,
            left: one.left,
            retention: format!("{}%", one.retention),
            status: status_label(status_of(invite)),
            expires_at: instant(invite.expires_at),
        }
    }
}

impl<'a> Row<'a> {
    fn of(one: &Counted<'a>, named_here: Option<&str>, at: &Where) -> Self {
        let invite = one.invite;
        let status = status_of(invite);
        let code = invite.code.as_str();
        let opened_by = |key: &str| at.asked.with(at.here, &[(key, Some(code))]);
        let (details, names) = (opened_by("invite"), opened_by("source"));
        let inviter_name = inviter_of(invite);
        Self {
            code,
            source: invite
                .source_label
                .as_deref()
                .filter(|name| !name.is_empty()),
            is_named_here: named_here == Some(code),
            menu: menu(invite, details.clone(), names.clone(), at),
            names,
            inviter: invite
                .inviter_id
                .as_deref()
                .map(|id| at.members.show(id, Some(&inviter_name), None)),
            open_title: text_with("sx_open_member", &[("name", &inviter_name)]),
            inviter_name,
            created: date(invite.created_at, at.zone),
            status: status_label(status),
            tone: status_tone(status),
            inviter_suspended: one.inviter_suspended,
            is_dormant: one
                .last_joined
                .is_none_or(|at| (Utc::now() - at).num_days() > DORMANT_DAYS),
            joined: number(one.joined),
            uses: number(invite.uses),
            retention: format!("{}%", one.retention),
            retention_tone: retention_tone(one.retention),
            last_join: relative(one.last_joined, at.zone),
            details,
            is_suspended: invite.is_suspended,
        }
    }
}
