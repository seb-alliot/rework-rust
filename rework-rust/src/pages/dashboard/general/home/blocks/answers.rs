//! What the blocks on screen need, asked for all at once.
use std::future::Future;

use runique::prelude::*;

use super::Sources;
use crate::{
    cards,
    home_blocks::{
        activity_card::Activity,
        key_figures::Analytics,
        server_life::{self, Changelog, Sections},
        server_team::{Absences, Meetings, StaffServer},
    },
    layout::Item,
};
use base_web::response::Failure;
use entities_settings::notification;
use guild_absences as absences;
use guild_analytics::{activity::activity_by_day, period_summary};
use guild_core::access::Own;
use guild_home::widgets;
use guild_staff::agenda::meetings;
use guild_staff_server::linked_servers;
use member_notifications::{self as notifications, InboxQuery};
use page_management_center::saved_settings::{self, SavedSettings};
use server_analytics_activity::home_rankings::{self, Ranked, TopList};
use tools::answers::route_answers::{query_in, read_answer};

/// The commits read from the changelog.
const CHANGELOG: &str = "/api/public/changelog?limit=10";

/// What was read for the blocks shown; nothing for those that aren't.
pub(super) struct Answers {
    pub(super) sections: Sections,
    pub(super) analytics: Option<Analytics>,
    pub(super) activity: Option<Activity>,
    pub(super) channels: Option<TopList>,
    pub(super) members: Option<TopList>,
    pub(super) absences: Option<Absences>,
    pub(super) meetings: Option<Meetings>,
    pub(super) changelog: Option<Changelog>,
    pub(super) staff_servers: Option<Vec<StaffServer>>,
    pub(super) unread: Vec<notification::Model>,
    pub(super) saved: Option<SavedSettings>,
}

async fn answer_if_shown<T>(is_shown: bool, asked: impl Future<Output = Option<T>>) -> Option<T> {
    if is_shown { asked.await } else { None }
}

impl Sources<'_> {
    pub(super) async fn read(&self, items: &[Item]) -> Result<Answers, Failure> {
        let visit = self.visit;
        let member = || visit.member.clone();
        let shows = |id: &str| items.iter().any(|item| item.id == id);
        let days = self.asked.period().days();
        let activity_path = format!("/analytics/activity?period={days}");
        let ranking = |id: &str, ranked: Ranked| {
            let item = items.iter().find(|item| item.id == id);
            async move {
                match item {
                    Some(item) => Some(self.ranking(ranked, item.row_span).await),
                    None => None,
                }
            }
        };
        let (
            sections,
            analytics,
            activity,
            channels,
            members,
            absences,
            meetings,
            changelog,
            staff_servers,
            unread,
            saved,
        ) = tokio::join!(
            self.sections(items),
            answer_if_shown(
                shows("liveStats") || shows("moderation"),
                read_answer::<Analytics>(async {
                    period_summary::read(visit.engine(), member(), query_in("/analytics?period=7")?)
                        .await
                }),
            ),
            answer_if_shown(
                shows("analytics"),
                read_answer::<Activity>(async {
                    activity_by_day::read(visit.engine(), member(), query_in(&activity_path)?).await
                })
            ),
            ranking("channels", Ranked::Channels),
            ranking("members", Ranked::Members),
            answer_if_shown(
                shows("staff"),
                read_answer::<Absences>(absences::read(visit.engine(), Own(member())))
            ),
            answer_if_shown(
                shows("staff"),
                read_answer::<Meetings>(meetings::read(visit.engine(), member()))
            ),
            answer_if_shown(shows("news"), visit.ask_bot_at::<Changelog>(CHANGELOG)),
            answer_if_shown(
                shows("staffServer"),
                read_answer::<Vec<StaffServer>>(linked_servers::read(visit.engine(), member())),
            ),
            self.unread(shows("notifications")),
            self.saved(shows("botLanguage") || shows("timezone")),
        );
        Ok(Answers {
            sections,
            analytics,
            activity,
            channels,
            members,
            absences,
            meetings,
            changelog,
            staff_servers,
            unread: unread?,
            saved: saved?,
        })
    }

    async fn sections(&self, items: &[Item]) -> Sections {
        let Some(path) = server_life::path_for(items) else {
            return Sections::default();
        };
        let visit = self.visit;
        read_answer(async {
            // The state of the bot is still asked to it.
            let (parts, _) = visit.request_to(&path).into_parts();
            let asked = query_in(&path)?;
            widgets::read(visit.engine(), visit.member.clone(), asked, parts).await
        })
        .await
        .unwrap_or_default()
    }

    async fn saved(&self, is_shown: bool) -> Result<Option<SavedSettings>, DbErr> {
        if is_shown {
            saved_settings::read(self.engine, self.visit.guild_id()).await
        } else {
            Ok(None)
        }
    }

    /// The first notifications left to read.
    async fn unread(&self, is_shown: bool) -> Result<Vec<notification::Model>, DbErr> {
        if !is_shown {
            return Ok(Vec::new());
        }
        let mut asked = InboxQuery::default();
        asked.status = Some("unread".to_string());
        let user_id = &self.visit.member.session.user_id;
        let inbox = notifications::read_inbox(&self.engine.db, user_id, &asked).await?;
        Ok(inbox.notifications)
    }

    async fn ranking(&self, ranked: Ranked, rows: u8) -> TopList {
        home_rankings::load(
            self.visit,
            self.state,
            self.zone,
            home_rankings::Place {
                kept: self.asked.kept(),
                whole: self.asked.all.clone(),
                rows: cards::line_count(5, 1, rows),
            },
            ranked,
        )
        .await
    }
}
