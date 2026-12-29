//! The sheet of one invitation, opened by `?invite=`, as
//! `InviteDetailsModal.svelte`: who made it and what it is in its column, five
//! views beside it, by `?view=`, over 7, 30 or 90 days, by `?days=`.
mod comparisons;
mod facts;
mod people;
mod resume;
mod timing;
mod views;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked,
    saved::{Details, Join, Listed},
};
use base_discord::server_content::server::server;
use comparisons::{QualityView, RetentionView, quality, retention};
use dashboard_frame::{
    layout::page_frame::image_url,
    people::{identity_card::Badge, shown_members::MemberFiles},
    visit::member_visit::Visit,
};
use facts::{badges, facts};
use guild_members::{
    formulaires::LONGEST_SOURCE,
    invites::invitation_sheet::{Period, sheet_of},
};
use people::{LATEST_JOINS, People, people};
use resume::{Resume, resume_of};
use timing::{TimingView, timing};
use tools::{
    page::{filter_links::FilterLink, page_links::server_sheet},
    writing::translated_texts::{text, text_with},
};
use views::{DAYS, Fact, Picture, VIEWS, picture};

/// The keys of the sheet, left out of the address once it is closed.
pub const KEYS: [&str; 8] = [
    "invite", "days", "view", "metric", "jq", "jstatus", "jsort", "jpage",
];

#[derive(Serialize)]
pub struct Sheet {
    code: String,
    title: String,
    link: String,
    /// The sheet of the server, and its icon.
    server: Option<String>,
    server_icon: Option<String>,
    banner_url: String,
    pictures: Vec<Picture>,
    badges: Vec<Badge>,
    facts: Vec<Fact>,
    closes_to: String,
    is_suspended: bool,
    inviter_id: Option<String>,
    days: Vec<FilterLink>,
    views: Vec<FilterLink>,
    view: &'static str,
    /// Couldn't be read: the sheet says so.
    is_missing: bool,
    resume: Option<Resume>,
    retention: Option<RetentionView>,
    quality: Option<QualityView>,
    timing: Option<TimingView>,
    people: Option<People>,
    source: String,
    longest_source: u32,
    purge_confirm: String,
    delete_confirm: String,
}

pub struct Opened<'a> {
    pub code: &'a str,
    pub asked: &'a Asked,
    pub here: &'a str,
    pub members: &'a MemberFiles<'a>,
    pub zone: &'a Tz,
}

impl Sheet {
    pub async fn ask(visit: &Visit, listed: Option<&Listed>, at: &Opened<'_>) -> Self {
        let days = at
            .asked
            .one("days")
            .and_then(|wanted| DAYS.iter().find(|each| **each == wanted))
            .copied()
            .unwrap_or("30");
        let id = visit.guild_id();
        let (details, server) = tokio::join!(details_of(visit, days, at), server(id));
        let icon = server
            .ok()
            .and_then(|server| image_url("icons", id, server.as_ref().as_ref()?.icon.as_deref()));
        Self {
            server: server_sheet(id, id),
            server_icon: icon,
            ..Self::of(details, listed, days, at)
        }
    }

    fn of(details: Option<Details>, listed: Option<&Listed>, days: &str, at: &Opened) -> Self {
        let view = at
            .asked
            .one("view")
            .and_then(|wanted| VIEWS.iter().find(|(id, _)| *id == wanted))
            .map_or("resume", |(id, _)| *id);
        let closes_to = at.asked.without(at.here, &KEYS);
        let code = at.code.to_string();
        let mut sheet = Sheet {
            title: text_with("d7_inv_title", &[("code", at.code)]),
            link: format!("https://discord.gg/{code}"),
            server: None,
            server_icon: None,
            banner_url: String::new(),
            pictures: Vec::new(),
            badges: Vec::new(),
            facts: Vec::new(),
            closes_to,
            is_suspended: false,
            inviter_id: None,
            days: day_links(at, days),
            views: view_links(at, view),
            view,
            is_missing: details.is_none(),
            resume: None,
            retention: None,
            quality: None,
            timing: None,
            people: None,
            source: String::new(),
            longest_source: LONGEST_SOURCE,
            purge_confirm: text_with("d7_inv_purge_confirm", &[("code", at.code)]),
            delete_confirm: text_with("d7_inv_delete_confirm", &[("code", at.code)]),
            code,
        };
        let Some(details) = details else {
            return sheet;
        };
        let invite = &details.invite;
        let members = at.members;
        let mut latest: Vec<&Join> = details.joins.iter().collect();
        latest.sort_by_key(|join| std::cmp::Reverse(join.joined_at));
        latest.truncate(LATEST_JOINS);
        let inviter_avatar = invite.inviter_id.as_deref().and_then(|id| {
            listed?
                .inviter_usage
                .iter()
                .find(|usage| usage.inviter_id == id)?
                .avatar_url
                .as_deref()
        });
        let creator = invite.inviter_id.as_deref().map(|id| {
            members.show(
                id,
                Some(invite.inviter_tag.as_deref().unwrap_or(id)),
                inviter_avatar,
            )
        });
        sheet.pictures = creator
            .iter()
            .map(picture)
            .chain(latest.iter().take(3).map(|join| {
                picture(&members.show(
                    &join.user_id,
                    Some(&join.user_tag),
                    join.avatar_url.as_deref(),
                ))
            }))
            .collect();
        sheet.banner_url = details
            .server_banner_url
            .as_deref()
            .filter(|url| url.starts_with("https://cdn.discordapp.com/"))
            .unwrap_or_default()
            .to_string();
        sheet.badges = badges(&details);
        sheet.facts = facts(&details, creator.as_ref(), at);
        sheet.is_suspended = invite.is_suspended;
        sheet.inviter_id.clone_from(&invite.inviter_id);
        sheet.source = invite.source_label.clone().unwrap_or_default();
        match view {
            "retention" => sheet.retention = retention(&details),
            "qualite" => sheet.quality = quality(&details, members),
            "temporalite" => sheet.timing = timing(&details),
            "invites" => sheet.people = Some(people(details.joins, at)),
            _ => sheet.resume = Some(resume_of(&details, &latest, at)),
        }
        sheet
    }
}

/// `None` when they can't be read.
async fn details_of(visit: &Visit, days: &str, at: &Opened<'_>) -> Option<Details> {
    let engine = visit.engine().0;
    let period = Period::of(days, at.zone.name());
    let sheet = sheet_of(&engine.db, &visit.member, at.code, &period).await;
    let sheet = sheet
        .inspect_err(|why| tracing::warn!(?why, "fiche d'une invitation non lue"))
        .ok()?;
    serde_json::from_value(sheet)
        .inspect_err(|error| tracing::error!(%error, "fiche d'une invitation illisible"))
        .ok()
}

fn day_links(at: &Opened, open: &str) -> Vec<FilterLink> {
    DAYS.iter()
        .map(|each| FilterLink {
            label: text(match *each {
                "7" => "d7_inv_days_7",
                "90" => "d7_inv_days_90",
                _ => "d7_inv_days_30",
            }),
            href: at.asked.with(at.here, &[("days", Some(*each))]),
            active: *each == open,
        })
        .collect()
}

fn view_links(at: &Opened, open: &str) -> Vec<FilterLink> {
    VIEWS
        .iter()
        .map(|(id, label)| FilterLink {
            label: text(label),
            href: at
                .asked
                .with(at.here, &[("view", Some(*id)), ("jpage", None)]),
            active: *id == open,
        })
        .collect()
}
