//! The tab « Appels » : what the sanctioned contest, as `BanAppeals.svelte`.
//! The requests waiting, those decided, the settings of the public form and
//! who may no longer contest; `?view=` picks among them, `?appeal=` opens one.
mod bot_answers;
mod settings;
mod shown_appeal;

use chrono_tz::Tz;
use runique::prelude::*;

use super::history::Asked;
use bot_answers::{Blacklist, ConfigAnswer, Detail, Forms, List, StaffServer, Stats};
use dashboard_frame::{
    people::shown_members::MemberFiles,
    visit::{member_visit::Visit, server_choices},
};
use guild_custom_forms as custom_forms;
use guild_moderation::ban_appeals;
use guild_staff_server as staff_server;
use settings::{ShownConfig, show_config};
use shown_appeal::{ShownAppeal, show_appeal, show_detail};
use tools::{
    answers::route_answers::{path_with, query_in, read_answer},
    page::filter_links::FilterLink,
    writing::translated_texts::{date_and_time, text, text_with},
};

/// The sub-tabs: the first is at the tab's address.
const VIEWS: [&str; 4] = ["queue", "history", "config", "blacklist"];

#[derive(Serialize)]
pub struct Appeals {
    views: Vec<FilterLink>,
    view: &'static str,
    list: Vec<ShownAppeal>,
    empty: String,
    config: Option<ShownConfig>,
    blacklist: Vec<ShownBarred>,
    /// The public form, written by the script with the page's origin.
    public_path: String,
}

#[derive(Serialize)]
struct ShownStat {
    name: String,
    row: String,
}

#[derive(Serialize)]
struct ShownBarred {
    user_id: String,
    title: String,
    meta: String,
}

impl Appeals {
    pub async fn ask(
        visit: &Visit,
        members: &MemberFiles<'_>,
        asked: &Asked,
        here: &str,
        zone: &Tz,
    ) -> Option<Self> {
        let view = VIEWS
            .iter()
            .copied()
            .find(|view| Some(*view) == asked.one("view"))
            .unwrap_or("queue");
        let opened = asked.one("appeal").map(str::to_string);
        let (list, config, blacklist, detail) = tokio::join!(
            read_answer::<List>(async {
                ban_appeals::read(visit.engine(), visit.member.clone(), query_in("/appeals")?).await
            }),
            read_answer::<ConfigAnswer>(ban_appeals::read_settings(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<Blacklist>(ban_appeals::read_blacklist(
                visit.engine(),
                visit.member.clone()
            )),
            async {
                let id = opened.as_deref()?;
                read_answer::<Detail>(async {
                    ban_appeals::read_one(
                        visit.engine(),
                        visit.member.clone(),
                        path_with("appeal_id", id)?,
                    )
                    .await
                })
                .await
            },
        );
        let appeals = list?.appeals;
        let blacklist = blacklist
            .map(|blacklist| blacklist.entries)
            .unwrap_or_default();
        let config = config.and_then(|answer| answer.config);
        let cooldown = config.as_ref().map_or(30, |config| config.cooldown_days);
        let is_waiting = |status: &str| matches!(status, "PENDING" | "NEEDS_INFO");
        let queue_count = appeals
            .iter()
            .filter(|appeal| is_waiting(&appeal.status))
            .count();
        let view_address = |view: &str| {
            if view == "queue" {
                here.to_string()
            } else {
                format!("{here}?view={view}")
            }
        };
        let views = VIEWS
            .iter()
            .map(|each| FilterLink {
                label: match *each {
                    "queue" => text_with("ba_tab_queue", &[("count", &queue_count.to_string())]),
                    "history" => text("ba_tab_history"),
                    "config" => text("ba_tab_config"),
                    _ => text_with(
                        "ba_tab_blacklist",
                        &[("count", &blacklist.len().to_string())],
                    ),
                },
                href: view_address(each),
                active: *each == view,
            })
            .collect();
        let mut detail = detail;
        let list = match view {
            "queue" | "history" => appeals
                .into_iter()
                .filter(|appeal| is_waiting(&appeal.status) == (view == "queue"))
                .map(|appeal| {
                    let is_opened = opened.as_deref() == Some(&appeal.id);
                    let base = view_address(view);
                    let separator = if base.contains('?') { '&' } else { '?' };
                    let shown = is_opened
                        .then(|| detail.take())
                        .flatten()
                        .map(|detail| show_detail(detail, &appeal, members, cooldown, zone));
                    show_appeal(
                        appeal,
                        if is_opened {
                            base
                        } else {
                            format!("{base}{separator}appeal=")
                        },
                        is_opened,
                        shown,
                        zone,
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        let shown_config = if view == "config" {
            let (forms, channels, staff, stats) = tokio::join!(
                read_answer::<Forms>(async {
                    custom_forms::read(
                        visit.engine(),
                        visit.member.clone(),
                        query_in("/custom-forms")?,
                    )
                    .await
                }),
                server_choices::text_channels(visit),
                read_answer::<StaffServer>(staff_server::channels::read(
                    visit.engine(),
                    visit.member.clone()
                )),
                read_answer::<Stats>(ban_appeals::read_moderators(
                    visit.engine(),
                    visit.member.clone()
                )),
            );
            config.map(|config| {
                show_config(
                    config,
                    forms.map(|forms| forms.forms).unwrap_or_default(),
                    channels.unwrap_or_default(),
                    staff,
                    stats.map(|stats| stats.stats).unwrap_or_default(),
                )
            })
        } else {
            None
        };
        Some(Self {
            views,
            view,
            empty: text(if view == "queue" {
                "ba_empty_queue"
            } else {
                "ba_empty_history"
            }),
            list,
            config: shown_config,
            blacklist: blacklist
                .into_iter()
                .map(|entry| {
                    let date = date_and_time(&entry.created_at, zone);
                    let added = match &entry.added_by_tag {
                        Some(tag) => {
                            text_with("ba_blacklist_added_by", &[("tag", tag), ("date", &date)])
                        }
                        None => text_with("ba_blacklist_added", &[("date", &date)]),
                    };
                    ShownBarred {
                        title: text_with("ba_blacklist_id", &[("id", &entry.user_id)]),
                        meta: format!(
                            "{} {added}",
                            entry
                                .reason
                                .clone()
                                .filter(|reason| !reason.is_empty())
                                .unwrap_or_else(|| text("ba_no_reason"))
                        ),
                        user_id: entry.user_id,
                    }
                })
                .collect(),
            public_path: format!("/appeal/{}", visit.guild_id()),
        })
    }
}

/// As JavaScript writes a number: no `.0` for a whole one.
fn format_rate(rate: f64) -> String {
    if rate.fract() == 0.0 {
        format!("{}", rate as i64)
    } else {
        rate.to_string()
    }
}
