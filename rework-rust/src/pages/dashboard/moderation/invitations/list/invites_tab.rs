//! The tab of the links.
use chrono::Utc;
use chrono_tz::Tz;
use runique::prelude::*;

use super::figures::{
    Counted, DORMANT_DAYS, date, instant, relative, retention_tone, status_label, status_of,
    status_tone,
};
use crate::{Asked, saved::Invite};
use pages_core::dashboard::shared::{
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{number, text, text_with},
};

/// The form its buttons send, each to its address.
const CHANGES: &str = "invitations-changes";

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
pub struct InvitesTab {
    search: String,
    statuses: Vec<Choice>,
    sorts: Vec<Choice>,
    order: &'static str,
    /// The same filters, the order turned over.
    turned: String,
    is_rising: bool,
    /// The same address, the form of a provenance closed.
    cancels: String,
    rows: Vec<Row>,
    /// What the export writes, as `exportInvites` did.
    export: Vec<ExportRow>,
}

#[derive(Serialize)]
pub struct Choice {
    value: &'static str,
    label: String,
    picked: bool,
}

#[derive(Serialize)]
struct Row {
    code: String,
    source: Option<String>,
    /// The form of its provenance is open.
    is_named_here: bool,
    names: String,
    inviter: Option<ShownMember>,
    inviter_name: String,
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

/// An entry of `components/actions/menu.html`.
#[derive(Serialize, Default)]
struct MenuItem {
    label: String,
    icon: &'static str,
    href: Option<String>,
    step: Option<String>,
    sends: Option<String>,
    form: &'static str,
    confirms: Option<String>,
    confirm_label: Option<String>,
    tone: &'static str,
    danger: bool,
}

fn menu(invite: &Invite, details: String, names: String, at: &Where) -> Vec<MenuItem> {
    let code = &invite.code;
    let sends = |change: &str| {
        let link = format!("{}/links/{}", at.address, urlencoding::encode(code));
        Some(format!("{link}/{change}{}", at.query))
    };
    let mut items = vec![
        MenuItem {
            label: text("iv_details"),
            icon: "trending-up",
            href: Some(details),
            ..MenuItem::default()
        },
        MenuItem {
            label: text("iv_copy_link"),
            icon: "copy",
            step: Some(format!("copy:{code}")),
            ..MenuItem::default()
        },
    ];
    if !at.may_moderate {
        return items;
    }
    items.push(MenuItem {
        label: text(
            if invite
                .source_label
                .as_deref()
                .is_some_and(|name| !name.is_empty())
            {
                "iv_rename_source"
            } else {
                "iv_name_source"
            },
        ),
        icon: "tag",
        href: Some(names),
        ..MenuItem::default()
    });
    items.push(MenuItem {
        label: text(if invite.is_suspended {
            "iv_restore"
        } else {
            "iv_status_suspended"
        }),
        icon: if invite.is_suspended { "play" } else { "pause" },
        sends: sends(if invite.is_suspended {
            "restore"
        } else {
            "suspend"
        }),
        form: CHANGES,
        ..MenuItem::default()
    });
    items.push(MenuItem {
        label: text("iv_purge"),
        icon: "trash-2",
        sends: sends("purge"),
        form: CHANGES,
        confirms: Some(text_with("iv_purge_confirm", &[("code", code)])),
        confirm_label: Some(text("iv_purge")),
        tone: "danger",
        danger: true,
        ..MenuItem::default()
    });
    items.push(MenuItem {
        label: text("iv_delete"),
        icon: "x",
        sends: sends("delete"),
        form: CHANGES,
        confirms: Some(format!(
            "{}\n\n{}",
            text_with("iv_delete_confirm", &[("code", code)]),
            text("iv_delete_confirm_desc")
        )),
        danger: true,
        ..MenuItem::default()
    });
    items
}

#[derive(Serialize)]
struct ExportRow {
    code: String,
    source: String,
    inviter: String,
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

pub fn invites_tab(invites: &[Counted], at: &Where) -> InvitesTab {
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
    let named_here = asked.one("source");
    InvitesTab {
        statuses: STATUSES
            .iter()
            .map(|(value, label)| Choice {
                value,
                label: text(label),
                picked: *value == status,
            })
            .collect(),
        sorts: SORTS
            .iter()
            .map(|(value, label)| Choice {
                value,
                label: text(label),
                picked: *value == sort,
            })
            .collect(),
        order: if is_rising { "asc" } else { "desc" },
        turned: asked.with(
            at.here,
            &[("order", Some(if is_rising { "desc" } else { "asc" }))],
        ),
        is_rising,
        cancels: asked.with(at.here, &[("source", None)]),
        export: shown
            .iter()
            .map(|one| {
                let invite = one.invite;
                ExportRow {
                    code: invite.code.clone(),
                    source: invite.source_label.clone().unwrap_or_default(),
                    inviter: invite
                        .inviter_tag
                        .clone()
                        .or_else(|| invite.inviter_id.clone())
                        .unwrap_or_else(|| text("iv_unknown")),
                    created_at: instant(invite.created_at),
                    uses: invite.uses,
                    joins: one.joined,
                    left: one.left,
                    retention: format!("{}%", one.retention),
                    status: status_label(status_of(invite)),
                    expires_at: instant(invite.expires_at),
                }
            })
            .collect(),
        rows: shown
            .into_iter()
            .map(|one| {
                let invite = one.invite;
                let status = status_of(invite);
                let details = asked.with(at.here, &[("invite", Some(invite.code.as_str()))]);
                let names = asked.with(at.here, &[("source", Some(invite.code.as_str()))]);
                let inviter_name = invite
                    .inviter_tag
                    .clone()
                    .or_else(|| invite.inviter_id.clone())
                    .unwrap_or_else(|| text("iv_unknown"));
                Row {
                    code: invite.code.clone(),
                    source: invite.source_label.clone().filter(|name| !name.is_empty()),
                    is_named_here: named_here == Some(invite.code.as_str()),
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
            })
            .collect(),
        search,
    }
}
