//! The tab « Appels » : what the sanctioned contest, as `BanAppeals.svelte`.
//! The requests waiting, those decided, the settings of the public form and
//! who may no longer contest; `?view=` picks among them, `?appeal=` opens one.
mod bot_answers;
mod settings;
mod shown_appeal;
mod shown_detail;
mod written_answer;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::history::Asked;
use bot_answers::{
    Barred, Blacklist, Config, ConfigAnswer, Detail, Forms, List, StaffServer, Stats,
};
use dashboard_frame::{
    people::shown_members::MemberFiles,
    visit::{member_visit::Visit, server_choices},
};
use guild_custom_forms as custom_forms;
use guild_moderation::ban_appeals;
use guild_staff_server as staff_server;
use settings::{ShownConfig, show_config};
use shown_appeal::{ShownAppeal, show_appeal};
use shown_detail::ShownDetail;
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
        let opened = asked.one("appeal");
        let (list, config, blacklist, mut detail) = tokio::join!(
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
                let id = opened?;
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
        let queue_count = appeals
            .iter()
            .filter(|appeal| is_waiting(&appeal.status))
            .count();
        let views = views(view, here, queue_count, blacklist.len());
        let list = match view {
            "queue" | "history" => appeals
                .into_iter()
                .filter(|appeal| is_waiting(&appeal.status) == (view == "queue"))
                .map(|appeal| {
                    let is_opened = opened == Some(appeal.id.as_str());
                    let base = view_address(view, here);
                    let shown = is_opened
                        .then(|| detail.take())
                        .flatten()
                        .map(|detail| ShownDetail::of(detail, &appeal, members, cooldown, zone));
                    show_appeal(
                        appeal,
                        if is_opened {
                            base
                        } else {
                            let separator = if base.contains('?') { '&' } else { '?' };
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
        let config = match config {
            Some(config) if view == "config" => Some(asked_config(visit, config).await),
            _ => None,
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
            config,
            blacklist: blacklist
                .into_iter()
                .map(|entry| ShownBarred::of(entry, zone))
                .collect(),
            public_path: format!("/appeal/{}", visit.guild_id()),
        })
    }
}

fn is_waiting(status: &str) -> bool {
    matches!(status, "PENDING" | "NEEDS_INFO")
}

fn view_address(view: &str, here: &str) -> String {
    if view == "queue" {
        here.to_string()
    } else {
        format!("{here}?view={view}")
    }
}

fn views(open: &str, here: &str, queue_count: usize, barred_count: usize) -> Vec<FilterLink> {
    let counted = |name: &str, count: usize| text_with(name, &[("count", &count.to_string())]);
    VIEWS
        .iter()
        .map(|each| FilterLink {
            label: match *each {
                "queue" => counted("ba_tab_queue", queue_count),
                "history" => text("ba_tab_history"),
                "config" => text("ba_tab_config"),
                _ => counted("ba_tab_blacklist", barred_count),
            },
            href: view_address(each, here),
            active: *each == open,
        })
        .collect()
}

/// The settings, with the forms, the channels and the staff they choose among.
async fn asked_config(visit: &Visit, config: Config) -> ShownConfig {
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
    show_config(
        config,
        forms.map(|forms| forms.forms).unwrap_or_default(),
        channels.unwrap_or_default(),
        staff,
        stats.map(|stats| stats.stats).unwrap_or_default(),
    )
}

impl ShownBarred {
    fn of(entry: Barred, zone: &Tz) -> Self {
        let date = date_and_time(&entry.created_at, zone);
        let added = match &entry.added_by_tag {
            Some(tag) => text_with("ba_blacklist_added_by", &[("tag", tag), ("date", &date)]),
            None => text_with("ba_blacklist_added", &[("date", &date)]),
        };
        let reason = entry.reason.filter(|reason| !reason.is_empty());
        let reason = reason.unwrap_or_else(|| text("ba_no_reason"));
        Self {
            title: text_with("ba_blacklist_id", &[("id", &entry.user_id)]),
            meta: format!("{reason} {added}"),
            user_id: entry.user_id,
        }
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
