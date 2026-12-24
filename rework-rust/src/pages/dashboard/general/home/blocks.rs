//! The blocks of the home page with what they show: only what those on screen need
//! is asked for.
use std::future::Future;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked,
    activity_card::{Activity, ActivityCard},
    cards::{Card, CardLink, Said, Stat},
    key_figures::{Analytics, Figure, figures, sanctions},
    layout::{Item, module_of},
    server_life::{self, Around, Changelog, Sections},
    server_team::{self, Absences, Meetings, StaffServer},
};
use crate::guild::absences;
use crate::guild::access::Own;
use crate::guild::analytics::period_summary;
use crate::guild::home::widgets;
use crate::guild::staff::meetings;
use crate::guild::staff_server::linked_servers;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::{
    common::response::Failure,
    notifications::{self, InboxQuery},
    pages::dashboard::{
        configuration::management_center::{
            overview::{Language, TimeZone},
            saved_settings,
        },
        general::server_analytics::home_rankings::{self, Ranked, TopList},
        layout::page_frame::Overview,
        shared::{
            member_visit::Visit,
            page_links::link_to,
            translated_texts::{counted, text},
        },
    },
};

/// The commits read from the changelog.
const CHANGELOG: &str = "/api/public/changelog?limit=10";
/// The pages « Raccourcis » leads to: their text, their icon and its tone.
const SHORTCUTS: [(&str, &str, &str, &str); 5] = [
    ("home_absence", "calendar-plus", "primary", "/planning"),
    ("home_meeting", "video", "primary", "/planning"),
    ("nav_modules", "plus-circle", "primary", "/modules"),
    (
        "home_shortcut_stats",
        "bar-chart-2",
        "warning",
        "/analytics",
    ),
    ("home_staff_title", "users", "success", "/staff-management"),
];

/// As `components/home/block.html` shows it: what is filled says what it is.
#[derive(Default, Serialize)]
pub struct Block {
    pub id: &'static str,
    cols: u8,
    rows: u8,
    title: String,
    figures: Option<Vec<Figure>>,
    activity: Option<ActivityCard>,
    language: Option<Language>,
    timezone: Option<TimeZone>,
    ranking: Option<TopList>,
    card: Option<Card>,
    shortcuts: Vec<Shortcut>,
    /// The key the browser keeps the notes under.
    notes: Option<String>,
    /// Said in place of what couldn't be read.
    missing: Option<String>,
}

#[derive(Serialize)]
struct Shortcut {
    label: String,
    icon: &'static str,
    tone: &'static str,
    href: String,
}

/// What the blocks are made from.
pub struct Sources<'a> {
    pub engine: &'a AEngine,
    pub visit: &'a Visit,
    pub state: &'a Overview,
    pub zone: &'a Tz,
    pub asked: &'a Asked,
    /// The notifications left to read.
    pub unread: i64,
}

async fn when<T>(is_shown: bool, asked: impl Future<Output = Option<T>>) -> Option<T> {
    if is_shown { asked.await } else { None }
}

/// `items`: the blocks shown, in their order.
pub async fn load(from: &Sources<'_>, items: &[Item]) -> Result<Vec<Block>, Failure> {
    let Sources { visit, zone, .. } = *from;
    let shows = |id: &str| items.iter().any(|item| item.id == id);
    let sections = async {
        match server_life::path_for(items) {
            Some(path) => {
                read_answer::<Sections>(async {
                    // The state of the bot is still asked to it.
                    let (parts, _) = visit.request_to(&path).into_parts();
                    let asked = query_in(&path)?;
                    widgets::read(visit.engine(), visit.member.clone(), asked, parts).await
                })
                .await
            }
            None => None,
        }
    };
    let period = from.asked.period();
    let activity_path = format!("/analytics/activity?period={}", period.days());
    let ranking = |id: &str, ranked: Ranked| {
        let item = items.iter().find(|item| item.id == id);
        async move {
            match item {
                Some(item) => Some(from.ranking(ranked, item.row_span).await),
                None => None,
            }
        }
    };
    let (
        sections,
        analytics,
        activity,
        mut channels,
        mut members,
        mut absences,
        mut meetings,
        changelog,
        staff_servers,
        unread,
        saved,
    ) = tokio::join!(
        sections,
        when(
            shows("liveStats") || shows("moderation"),
            read_answer::<Analytics>(async {
                period_summary::read(
                    visit.engine(),
                    visit.member.clone(),
                    query_in("/analytics?period=7")?,
                )
                .await
            }),
        ),
        when(
            shows("analytics"),
            visit.ask_bot::<Activity>(&activity_path)
        ),
        ranking("channels", Ranked::Channels),
        ranking("members", Ranked::Members),
        when(
            shows("staff"),
            read_answer::<Absences>(absences::read(visit.engine(), Own(visit.member.clone())))
        ),
        when(
            shows("staff"),
            read_answer::<Meetings>(meetings::read(visit.engine(), visit.member.clone()))
        ),
        when(shows("news"), visit.ask_bot_at::<Changelog>(CHANGELOG)),
        when(
            shows("staffServer"),
            read_answer::<Vec<StaffServer>>(linked_servers::read(
                visit.engine(),
                visit.member.clone()
            )),
        ),
        async {
            if !shows("notifications") {
                return Ok(Vec::new());
            }
            let mut asked = InboxQuery::default();
            asked.status = Some("unread".to_string());
            let user_id = &visit.member.session.user_id;
            notifications::read_inbox(&from.engine.db, user_id, &asked)
                .await
                .map(|inbox| inbox.notifications)
        },
        async {
            if shows("botLanguage") || shows("timezone") {
                saved_settings::read(from.engine, visit.guild_id()).await
            } else {
                Ok(None)
            }
        },
    );
    let (sections, unread, saved) = (sections.unwrap_or_default(), unread?, saved?);

    let (id, state) = (visit.guild_id(), from.state);
    let around = Around {
        guild_id: id,
        guild_name: &state.guild_name,
        members: analytics.as_ref().and_then(Analytics::members),
        zone,
    };
    let block = |item: &Item| {
        let mut block = Block::of(item);
        match item.id {
            "liveStats" => {
                let members_page = state.may_view("members").then(|| link_to(id, "/members"));
                let shown = analytics
                    .as_ref()
                    .map(|analytics| figures(analytics, members_page));
                block.figures = shown.filter(|figures| !figures.is_empty());
            }
            "analytics" => {
                block.activity = activity.as_ref().map(|activity| {
                    let period = period.allowed_by(&state.plan);
                    ActivityCard::of(activity, period, from.asked.metric(), &state.plan, id)
                });
            }
            "system" => block.card = Some(running_modules(state, id)),
            "channels" => block.ranking = channels.take(),
            "members" => block.ranking = members.take(),
            "moderation" => block.card = Some(sanctions(analytics.as_ref(), item, id)),
            "notifications" => {
                block.card = Some(server_team::notifications(&unread, from.unread, item, id));
            }
            "staff" => {
                let (absences, meetings) = (absences.take(), meetings.take());
                block.card = Some(server_team::staff(absences, meetings, item, id, zone));
            }
            "audit" => block.card = Some(server_team::last_changes(&state.audit_trail, item, id)),
            "botLanguage" => block.language = saved.as_ref().map(Language::of),
            "timezone" => block.timezone = saved.as_ref().map(TimeZone::of),
            "actions" => {
                block.shortcuts = SHORTCUTS
                    .into_iter()
                    .map(|(name, icon, tone, path)| Shortcut {
                        label: text(name),
                        icon,
                        tone,
                        href: link_to(id, path),
                    })
                    .collect();
            }
            "notes" => block.notes = Some(format!("staff_notes_{id}")),
            "news" => {
                block.title = text("home_kotbo_news");
                block.card = Some(server_life::news(changelog.as_ref(), item, zone));
            }
            "staffServer" => {
                block.card = Some(server_team::staff_server(staff_servers.as_deref(), id));
            }
            "clockWeather" => {}
            _ => block.card = sections.card(item, &around),
        }
        block.missing = block.says_nothing().then(|| text("home_no_data"));
        block
    };
    Ok(items.iter().map(block).collect())
}

impl Sources<'_> {
    async fn ranking(&self, ranked: Ranked, rows: u8) -> TopList {
        home_rankings::load(
            self.visit,
            self.state,
            self.zone,
            home_rankings::Place {
                kept: self.asked.kept(),
                whole: self.asked.all.clone(),
                rows: super::cards::line_count(5, 1, rows),
            },
            ranked,
        )
        .await
    }
}

impl Block {
    fn of(item: &Item) -> Self {
        Self {
            id: item.id,
            cols: item.col_span,
            rows: item.row_span,
            title: module_of(item.id)
                .map(|module| text(&module.text_name("title")))
                .unwrap_or_default(),
            ..Self::default()
        }
    }

    fn says_nothing(&self) -> bool {
        self.id != "clockWeather"
            && self.figures.is_none()
            && self.activity.is_none()
            && self.language.is_none()
            && self.timezone.is_none()
            && self.ranking.is_none()
            && self.card.is_none()
            && self.shortcuts.is_empty()
            && self.notes.is_none()
    }
}

/// How many modules are on.
fn running_modules(state: &Overview, guild_id: &str) -> Card {
    let on = state.modules.iter().filter(|module| module.is_on()).count();
    Card {
        icon: "grid",
        link: CardLink::to(guild_id, "/modules", "home_manage"),
        figures: vec![Stat {
            value: on.to_string(),
            label: counted(
                on as i64,
                "home_modules_active_one",
                "home_modules_active_other",
            ),
            ..Stat::default()
        }],
        notes: vec![Said::new(text("home_modules_none_failing"), "")],
        ..Card::default()
    }
}
