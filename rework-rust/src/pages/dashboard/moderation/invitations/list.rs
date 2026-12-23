//! The four tabs of `Invitations.svelte`: the links, their provenances, the
//! best inviters and the suspended ones.
use std::collections::HashMap;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked,
    saved::{Invite, Listed, Tag},
};
use crate::pages::dashboard::shared::{
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{day, decimal, number, percent, text, text_with},
};

/// A provenance's name is at most that long, as the bot takes it.
pub const LONGEST_SOURCE: usize = 60;
/// An invitation without arrivals for longer sleeps.
const DORMANT_DAYS: i64 = 30;
const TOP_INVITERS: usize = 6;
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

/// An invitation with what it brought.
pub struct Counted<'a> {
    pub invite: &'a Invite,
    pub joined: i64,
    pub left: i64,
    pub retention: i64,
    pub last_joined: Option<DateTime<Utc>>,
    pub inviter_suspended: bool,
}

pub fn counted(listed: &Listed) -> Vec<Counted<'_>> {
    let usage: HashMap<&str, _> = listed
        .invite_usage
        .iter()
        .filter_map(|usage| Some((usage.invite_code.as_deref()?, usage)))
        .collect();
    listed
        .invitations
        .iter()
        .map(|invite| {
            let usage = usage.get(invite.code.as_str());
            let joined = usage.map_or(0, |usage| usage.count.all);
            let left = usage.map_or(0, |usage| usage.count.left);
            Counted {
                invite,
                joined,
                left,
                retention: retention(joined, left),
                last_joined: usage.and_then(|usage| usage.max.joined_at),
                inviter_suspended: invite.inviter_id.as_ref().is_some_and(|id| {
                    listed
                        .suspended_inviters
                        .iter()
                        .any(|suspended| &suspended.user_id == id)
                }),
            }
        })
        .collect()
}

fn retention(joined: i64, left: i64) -> i64 {
    if joined > 0 {
        ((joined - left) as f64 / joined as f64 * 100.0).round() as i64
    } else {
        0
    }
}

/// `success` from 70 %, `warning` from 40 %.
fn retention_tone(retention: i64) -> &'static str {
    if retention >= 70 {
        "success"
    } else if retention >= 40 {
        "warning"
    } else {
        "danger"
    }
}

pub fn status_of(invite: &Invite) -> &'static str {
    if invite.is_deleted {
        "deleted"
    } else if invite.is_suspended {
        "suspended"
    } else if invite.expires_at.is_some_and(|at| at < Utc::now()) {
        "expired"
    } else {
        "active"
    }
}

fn status_label(status: &str) -> String {
    text(match status {
        "deleted" => "iv_status_deleted",
        "suspended" => "iv_status_suspended",
        "expired" => "iv_status_expired",
        _ => "iv_status_active",
    })
}

fn status_tone(status: &str) -> &'static str {
    match status {
        "deleted" => "danger",
        "suspended" => "warning",
        "expired" => "neutral",
        _ => "success",
    }
}

/// `il y a 5 min`, then hours, days, and the date past a month.
pub fn relative(at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    let Some(at) = at else {
        return text("iv_never");
    };
    let minutes = (Utc::now() - at).num_minutes().max(1);
    let hours = minutes / 60;
    let days = hours / 24;
    if minutes < 60 {
        text_with("iv_ago_min", &[("n", &minutes.to_string())])
    } else if hours < 24 {
        text_with("iv_ago_hours", &[("n", &hours.to_string())])
    } else if days < 30 {
        text_with("iv_ago_days", &[("n", &days.to_string())])
    } else {
        day(&at, zone)
    }
}

fn date(at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    at.map_or_else(|| text("iv_never"), |at| day(&at, zone))
}

fn named_source(invite: &Invite) -> Option<&str> {
    invite
        .source_label
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

// ── The figures above the tabs ──────────────────────────────────────────────

#[derive(Serialize)]
pub struct Figures {
    invites: String,
    sources: String,
    coverage: String,
    joins: String,
    retention: String,
}

pub fn figures(listed: &Listed, invites: &[Counted], sources: &[Source]) -> Figures {
    let total = listed.summary.total_joined;
    let tracked: i64 = sources.iter().map(|source| source.joined).sum();
    Figures {
        invites: number(invites.len() as i64),
        sources: number(sources.len() as i64),
        coverage: format!("{}%", share(tracked, total)),
        joins: number(total),
        retention: format!("{}%", retention(total, listed.summary.total_left)),
    }
}

fn share(part: i64, whole: i64) -> i64 {
    if whole > 0 {
        (part as f64 / whole as f64 * 100.0).round() as i64
    } else {
        0
    }
}

// ── Invitations ─────────────────────────────────────────────────────────────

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
    writes: Option<String>,
    body: Option<&'static str>,
    confirms: Option<String>,
    confirm_label: Option<String>,
    tone: &'static str,
    says: Option<String>,
    danger: bool,
}

fn menu(invite: &Invite, details: String, names: String, at: &Where) -> Vec<MenuItem> {
    let code = &invite.code;
    let api = format!("{}/invitations/{}", at.api, urlencoding::encode(code));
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
        writes: Some(format!("PUT {api}/suspend")),
        body: Some(if invite.is_suspended {
            r#"{"suspended": false}"#
        } else {
            r#"{"suspended": true}"#
        }),
        says: Some(text(if invite.is_suspended {
            "iv_invite_restored"
        } else {
            "iv_invite_suspended"
        })),
        ..MenuItem::default()
    });
    items.push(MenuItem {
        label: text("iv_purge"),
        icon: "trash-2",
        writes: Some(format!("POST {api}/purge")),
        confirms: Some(text_with("iv_purge_confirm", &[("code", code)])),
        confirm_label: Some(text("iv_purge")),
        tone: "danger",
        says: Some(text_with("iv_purge_done", &[("count", "{purgedCount}")])),
        danger: true,
        ..MenuItem::default()
    });
    items.push(MenuItem {
        label: text("iv_delete"),
        icon: "x",
        writes: Some(format!("DELETE {api}")),
        confirms: Some(format!(
            "{}\n\n{}",
            text_with("iv_delete_confirm", &[("code", code)]),
            text("iv_delete_confirm_desc")
        )),
        says: Some(text("iv_invite_deleted")),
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
    pub api: &'a str,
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

fn instant(at: Option<DateTime<Utc>>) -> String {
    at.map(|at| at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_default()
}

// ── Provenances ─────────────────────────────────────────────────────────────

pub struct Source<'a> {
    name: String,
    invites: Vec<&'a Counted<'a>>,
    joined: i64,
    left: i64,
}

/// The invitations under one name, the case aside, the best first.
pub fn sources<'a>(invites: &'a [Counted<'a>]) -> Vec<Source<'a>> {
    let mut sources: Vec<Source> = Vec::new();
    for one in invites {
        let Some(name) = named_source(one.invite) else {
            continue;
        };
        let key = name.to_lowercase();
        let at = sources
            .iter()
            .position(|source| source.name.to_lowercase() == key);
        let source = match at {
            Some(at) => &mut sources[at],
            None => {
                sources.push(Source {
                    name: name.to_string(),
                    invites: Vec::new(),
                    joined: 0,
                    left: 0,
                });
                sources.last_mut().expect("just pushed")
            }
        };
        source.invites.push(one);
        source.joined += one.joined;
        source.left += one.left;
    }
    sources.sort_by(|a, b| b.joined.cmp(&a.joined).then_with(|| a.name.cmp(&b.name)));
    sources
}

#[derive(Serialize)]
pub struct SourcesTab {
    tag: Option<ShownTag>,
    /// The overview of the tag was read: the card shows, empty or not.
    has_tag_card: bool,
    leading: Option<Leading>,
    editing: Option<Editing>,
    performance: String,
    coverage: String,
    rows: Vec<SourceRow>,
    untracked: Option<Untracked>,
}

#[derive(Serialize)]
struct ShownTag {
    holders_label: String,
    holders_value: String,
    gained_label: String,
    gained_value: String,
    unknown_label: String,
    unknown_value: String,
    unknown_hint: String,
    days_text: String,
}

#[derive(Serialize)]
struct Leading {
    name: String,
    joins: String,
}

/// The provenance of one invitation, being named.
#[derive(Serialize)]
pub struct Editing {
    pub code: String,
    pub title: String,
    pub value: String,
    pub closes_to: String,
}

#[derive(Serialize)]
struct SourceRow {
    rank: usize,
    name: String,
    /// The length of its bar, against the first.
    bar: i64,
    codes: Vec<CodeLink>,
    joined: String,
    stayed: String,
    retention: String,
    retention_tone: &'static str,
}

#[derive(Serialize)]
struct CodeLink {
    code: String,
    title: String,
    href: String,
}

#[derive(Serialize)]
struct Untracked {
    said: String,
    codes: Vec<CodeLink>,
}

pub fn sources_tab(
    invites: &[Counted],
    sources: &[Source],
    total_joined: i64,
    tag: Option<Option<Tag>>,
    at: &Where,
    may_manage: bool,
) -> SourcesTab {
    let tracked_invites = invites
        .iter()
        .filter(|one| named_source(one.invite).is_some())
        .count() as i64;
    let tracked_joins: i64 = sources.iter().map(|source| source.joined).sum();
    let leading_joins = sources.first().map_or(0, |source| source.joined);
    let link = |one: &Counted| CodeLink {
        code: one.invite.code.clone(),
        title: if may_manage {
            text_with("iv_rename_code", &[("code", &one.invite.code)])
        } else {
            one.invite.code.clone()
        },
        href: at
            .asked
            .with(at.here, &[("source", Some(one.invite.code.as_str()))]),
    };
    let untracked: Vec<CodeLink> = invites
        .iter()
        .filter(|one| named_source(one.invite).is_none())
        .map(link)
        .collect();
    let joins_text = |count: i64| {
        text_with(
            if count > 1 {
                "iv_join_other"
            } else {
                "iv_join_one"
            },
            &[("count", &count.to_string())],
        )
    };
    SourcesTab {
        has_tag_card: tag.is_some(),
        tag: tag.flatten().map(|tag| ShownTag {
            holders_label: text("tjc_holders"),
            holders_value: number(tag.holders),
            gained_label: text("tjc_gained"),
            gained_value: format!(
                "{}{}",
                if tag.gained > 0 { "+" } else { "" },
                number(tag.gained)
            ),
            unknown_label: text("tjc_unknown"),
            unknown_value: number(tag.unknown_joins),
            unknown_hint: text_with(
                "tjc_unknown_hint",
                &[
                    ("count", &number(tag.unknown_joins)),
                    (
                        "pct",
                        &tag.unknown_share
                            .map_or_else(|| "–".to_string(), |share| percent(share, 0)),
                    ),
                ],
            ),
            days_text: text_with("tjc_days", &[("days", &tag.days_measured.to_string())]),
        }),
        leading: sources.first().map(|source| Leading {
            name: source.name.clone(),
            joins: joins_text(source.joined),
        }),
        editing: editing(invites, at, may_manage),
        performance: text_with(
            if tracked_invites > 1 {
                "iv_named_link_other"
            } else {
                "iv_named_link_one"
            },
            &[
                ("count", &tracked_invites.to_string()),
                ("joins", &tracked_joins.to_string()),
            ],
        ),
        coverage: text_with(
            "iv_coverage",
            &[("percent", &share(tracked_joins, total_joined).to_string())],
        ),
        rows: sources
            .iter()
            .enumerate()
            .map(|(rank, source)| {
                let stayed = source.joined - source.left;
                let rate = retention(source.joined, source.left);
                SourceRow {
                    rank: rank + 1,
                    name: source.name.clone(),
                    bar: if leading_joins > 0 {
                        share(source.joined, leading_joins).max(5)
                    } else {
                        0
                    },
                    codes: source.invites.iter().map(|one| link(one)).collect(),
                    joined: number(source.joined),
                    stayed: number(stayed),
                    retention: format!("{rate}%"),
                    retention_tone: retention_tone(rate),
                }
            })
            .collect(),
        untracked: (!untracked.is_empty()).then(|| Untracked {
            said: text_with(
                if untracked.len() > 1 {
                    "iv_untracked_other"
                } else {
                    "iv_untracked_one"
                },
                &[("count", &untracked.len().to_string())],
            ),
            codes: untracked,
        }),
    }
}

/// The form of `?source=`, for who may name the invitations.
pub fn editing(invites: &[Counted], at: &Where, may_manage: bool) -> Option<Editing> {
    let code = at.asked.one("source").filter(|_| may_manage)?;
    let one = invites.iter().find(|one| one.invite.code == code)?;
    Some(Editing {
        code: one.invite.code.clone(),
        title: text_with("iv_naming_code", &[("code", &one.invite.code)]),
        value: one.invite.source_label.clone().unwrap_or_default(),
        closes_to: at.asked.with(at.here, &[("source", None)]),
    })
}

// ── The best inviters ───────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct Inviter {
    rank: usize,
    open_title: String,
    member: ShownMember,
    last_join: String,
    joined: String,
}

/// The six who brought the most. The bot counts them by id and name: someone
/// renamed came twice, added up here.
pub fn top_inviters(listed: &Listed, at: &Where) -> Vec<Inviter> {
    struct Total<'a> {
        id: &'a str,
        name: Option<&'a str>,
        avatar: Option<&'a str>,
        joined: i64,
        last: Option<DateTime<Utc>>,
    }
    let mut totals: Vec<Total> = Vec::new();
    for usage in &listed.inviter_usage {
        let name = usage.inviter_tag.as_deref().filter(|name| !name.is_empty());
        match totals.iter_mut().find(|total| total.id == usage.inviter_id) {
            Some(total) => {
                total.joined += usage.count.all;
                if usage.max.joined_at > total.last {
                    total.last = usage.max.joined_at;
                    total.name = name.or(total.name);
                }
                total.avatar = total.avatar.or(usage.avatar_url.as_deref());
            }
            None => totals.push(Total {
                id: &usage.inviter_id,
                name,
                avatar: usage.avatar_url.as_deref(),
                joined: usage.count.all,
                last: usage.max.joined_at,
            }),
        }
    }
    totals.sort_by_key(|total| std::cmp::Reverse(total.joined));
    totals
        .into_iter()
        .take(TOP_INVITERS)
        .enumerate()
        .map(|(rank, total)| {
            let fallback = text_with("iv_user_fallback", &[("id", total.id)]);
            let name = total.name.unwrap_or(&fallback);
            Inviter {
                rank: rank + 1,
                open_title: text_with("sx_open_member", &[("name", name)]),
                member: at.members.show(total.id, Some(name), total.avatar),
                last_join: format!(
                    "{} {}",
                    text("iv_last_join_short"),
                    relative(total.last, at.zone)
                ),
                joined: number(total.joined),
            }
        })
        .collect()
}

// ── Suspensions ─────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct Suspended {
    id: String,
    member: ShownMember,
    reason: String,
    since: String,
}

pub fn suspended(listed: &Listed, at: &Where) -> Vec<Suspended> {
    listed
        .suspended_inviters
        .iter()
        .map(|inviter| Suspended {
            id: inviter.user_id.clone(),
            member: at
                .members
                .show(&inviter.user_id, inviter.user_tag.as_deref(), None),
            reason: inviter
                .reason
                .clone()
                .filter(|reason| !reason.is_empty())
                .unwrap_or_else(|| text("iv_no_reason")),
            since: date(inviter.created_at, at.zone),
        })
        .collect()
}

/// `12,5 %`, or `–` without a value.
pub fn optional_percent(value: Option<f64>) -> String {
    value.map_or_else(
        || "–".to_string(),
        |value| format!("{} %", decimal(value, 1)),
    )
}
