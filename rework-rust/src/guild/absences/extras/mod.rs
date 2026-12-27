//! `GET /absences/planning-extras`: what the server already dated, shown in
//! the planning beside the meetings and the absences: events, giveaways,
//! tournaments, lotteries, XP boosts, planned tasks, ends of tutorings and of sanctions,
//! and the member's own reminders. Each one leads to its page.
mod community_dates;
mod contest_dates;
mod staff_dates;

use std::{borrow::Cow, future::Future};

use chrono::TimeDelta;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{ABSENCES, named_staff::Named};
use base_web::response::Failure;
use base_writing::{format::IsoDate, sent_values::date_in};
use community_dates::{events, giveaways};
use contest_dates::{lotteries, tournaments, xp_boosts};
use entities_community_life::tournament;
use entities_games::lottery;
use entities_team::staff_meeting as meeting;
use guild_core::{access::Own, features::sections::Sections, network::data_server};
use staff_dates::{TeamAbsence, absences, reminders, sanctions, tasks, tutorings};

const LONGEST_PERIOD: TimeDelta = TimeDelta::days(62);

/// A task that runs more often than that crowds the calendar and teaches
/// nothing.
const MOST_RUNS_A_DAY: f64 = 2.0;

const LONGEST_TITLE: usize = 100;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    start: String,
    end: String,
}

type Items = Result<Vec<Item>, DbErr>;

/// What the planning shows at a date.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    kind: &'static str,
    id: String,
    title: String,
    start: Option<IsoDate>,
    end: Option<IsoDate>,
    description: Option<String>,
    external_url: Option<String>,
    href: Cow<'static, str>,
    meta: Meta,
}

/// What each kind of item says besides.
#[derive(Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
enum Meta {
    ServerEvent {
        status: &'static str,
        location: Option<String>,
        channel_id: Option<String>,
        interested: Option<i64>,
        managed_by_kotbo: bool,
    },
    Giveaway {
        ended: bool,
        participants: i32,
        winner_count: i32,
        channel_id: String,
    },
    Tournament {
        status: String,
        entrants: i64,
    },
    Lottery {
        status: String,
        tickets: i32,
    },
    XpBoost {
        multiplier: f64,
        channel_id: Option<String>,
    },
    Reminder {
        fired: bool,
        repeat: Option<String>,
    },
    Schedule {
        task_type: String,
        channel_id: Option<String>,
        run_once: bool,
    },
    TestingEnd {
        mentor: Option<String>,
        target_grade: Option<String>,
    },
    SanctionEnd {
        sanction_type: &'static str,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExtrasAnswer {
    items: Vec<Item>,
    team_absences: Vec<TeamAbsence>,
}

/// What every list is cut to.
#[derive(Clone, Copy)]
struct Period<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    /// The server whose data this one uses.
    data_id: &'a str,
    start: NaiveDateTime,
    end: NaiveDateTime,
}

impl Period<'_> {
    fn holds(&self, from: NaiveDateTime, to: Option<NaiveDateTime>) -> bool {
        from <= self.end && to.unwrap_or(from) >= self.start
    }
}

/// `list`, or nothing when the member doesn't see its section.
async fn list_if_open(is_open: bool, list: impl Future<Output = Items>) -> Items {
    if is_open { list.await } else { Ok(Vec::new()) }
}

fn non_empty_text(text: &str) -> Option<&str> {
    Some(text).filter(|text| !text.is_empty())
}

/// `text`, unless it is empty.
fn said(text: String) -> Option<String> {
    Some(text).filter(|text| !text.is_empty())
}

/// The first name that isn't empty.
fn name_of(member: &Named) -> Option<&str> {
    let shown = member.display_name.as_deref().and_then(non_empty_text);
    shown.or(member.username.as_deref().and_then(non_empty_text))
}

/// `GET /absences/planning-extras?start=&end=`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = Sections::to_see(db, &member, ABSENCES).await?;
    let is_admin = member.access.can_manage_settings();
    let sees = |key: &str| is_admin || sections.rights(key).can_view;
    let dates = date_in(&asked.start).zip(date_in(&asked.end));
    let Some((start, end)) =
        dates.filter(|(start, end)| end >= start && *end - *start <= LONGEST_PERIOD)
    else {
        let why = t("api.calendar_period_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let period = Period {
        db,
        guild_id,
        data_id: &data_id,
        start,
        end,
    };

    let (sees_tournaments, sees_lotteries) = (sees("tournaments"), sees("lottery"));
    let lists = tokio::try_join!(
        reminders(period, &member.session.user_id),
        list_if_open(
            sees("events"),
            events(&engine, period, sees_tournaments, sees_lotteries)
        ),
        list_if_open(sees("giveaways"), giveaways(period)),
        list_if_open(sees_tournaments, tournaments(period)),
        list_if_open(sees_lotteries, lotteries(period)),
        list_if_open(sees("leveling"), xp_boosts(period)),
        list_if_open(is_admin, tasks(period)),
        list_if_open(sees("tutoring"), tutorings(period)),
        list_if_open(sees("sanctions"), sanctions(period)),
        absences(period),
    )?;
    let (
        reminders,
        events,
        giveaways,
        tournaments,
        lotteries,
        boosts,
        tasks,
        tutorings,
        sanctions,
        team_absences,
    ) = lists;
    let items = [
        reminders,
        events,
        giveaways,
        tournaments,
        lotteries,
        boosts,
        tasks,
        tutorings,
        sanctions,
    ]
    .into_iter()
    .flatten()
    .collect();
    Ok(Json(ExtrasAnswer {
        items,
        team_absences,
    })
    .into_response())
}

/// The Discord events the planning shows with a meeting, a tournament or a
/// lottery already.
async fn shown_elsewhere(
    period: Period<'_>,
    sees_tournaments: bool,
    sees_lotteries: bool,
) -> Result<HashSet<String>, DbErr> {
    type Ids = Result<Vec<String>, DbErr>;
    let of_meetings = meeting::Entity::find()
        .select_only()
        .column(meeting::Column::DiscordEventId)
        .filter(meeting::Column::GuildId.eq(period.data_id))
        .filter(meeting::Column::DiscordEventId.is_not_null())
        .into_tuple::<String>()
        .all(period.db);
    let of_tournaments = async {
        if !sees_tournaments {
            return Ids::Ok(Vec::new());
        }
        tournament::Entity::find()
            .select_only()
            .column(tournament::Column::DiscordEventId)
            .filter(tournament::Column::GuildId.eq(period.data_id))
            .filter(tournament::Column::DiscordEventId.is_not_null())
            .into_tuple()
            .all(period.db)
            .await
    };
    let of_lotteries = async {
        if !sees_lotteries {
            return Ids::Ok(Vec::new());
        }
        lottery::Entity::find()
            .select_only()
            .column(lottery::Column::DiscordEventId)
            .filter(lottery::Column::GuildId.eq(period.data_id))
            .filter(lottery::Column::DiscordEventId.is_not_null())
            .into_tuple()
            .all(period.db)
            .await
    };
    let (meetings, tournaments, lotteries) =
        tokio::try_join!(of_meetings, of_tournaments, of_lotteries)?;
    let ids = meetings.into_iter().chain(tournaments).chain(lotteries);
    Ok(ids.collect())
}
