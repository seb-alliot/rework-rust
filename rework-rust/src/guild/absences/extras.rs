//! `GET /absences/planning-extras`: what the server already dated, shown in
//! the planning beside the meetings and the absences: events, giveaways,
//! tournaments, lotteries, planned tasks, ends of tutorings and of sanctions,
//! and the member's own reminders. Each one leads to its page.
use std::future::Future;

use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::Func;

use super::{ABSENCES, staff_by_id};
use crate::{
    common::{
        cron,
        format::iso_date,
        response::Failure,
        sent_values::{cut, date_in},
    },
    discord::scheduled_events,
    entities::{
        event::{self, EventStatus, EventType},
        giveaway, lottery,
        sanction::{self, SanctionStatus, SanctionType},
        scheduled_task as task,
        staff_absence::{self as absence, AbsenceStatus},
        staff_meeting as meeting, staff_member, staff_reminder as reminder,
        testing_period::{self as tutoring, TestingPeriodStatus},
        tournament, tournament_entrant as entrant,
    },
    guild::{access::Own, features::sections::Sections, network::data_server},
};

const LONGEST_PERIOD: TimeDelta = TimeDelta::days(62);
/// A task that runs more often than that crowds the calendar and teaches
/// nothing.
const MOST_RUNS_A_DAY: f64 = 2.0;
const LONGEST_TITLE: usize = 100;
const MOST_SANCTIONS: u64 = 200;
/// Discord's own numbers.
const EVENT_ACTIVE: i64 = 2;
const EVENT_COMPLETED: i64 = 3;
const EVENT_CANCELED: i64 = 4;
const CANCELLED: &str = "CANCELLED";

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    start: String,
    end: String,
}

type Items = Result<Vec<Value>, DbErr>;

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
async fn when(is_open: bool, list: impl Future<Output = Items>) -> Items {
    if is_open { list.await } else { Ok(Vec::new()) }
}

/// `item` with `null` for what it doesn't say.
fn whole(mut item: Value) -> Value {
    for name in ["end", "description", "externalUrl"] {
        if item.get(name).is_none() {
            item[name] = Value::Null;
        }
    }
    item
}

fn written(text: &str) -> Option<&str> {
    Some(text).filter(|text| !text.is_empty())
}

/// The first name that isn't empty.
fn name_of(member: &staff_member::Model) -> Option<&str> {
    let shown = member.display_name.as_deref().and_then(written);
    shown.or(member.username.as_deref().and_then(written))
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
        when(
            sees("events"),
            events(&engine, period, sees_tournaments, sees_lotteries)
        ),
        when(sees("giveaways"), giveaways(period)),
        when(sees_tournaments, tournaments(period)),
        when(sees_lotteries, lotteries(period)),
        when(is_admin, tasks(period)),
        when(sees("tutoring"), tutorings(period)),
        when(sees("sanctions"), sanctions(period)),
        absences(period),
    )?;
    let (reminders, events, giveaways, tournaments, lotteries, tasks, tutorings, sanctions, away) =
        lists;
    let items: Vec<Value> = [
        reminders,
        events,
        giveaways,
        tournaments,
        lotteries,
        tasks,
        tutorings,
        sanctions,
    ]
    .into_iter()
    .flatten()
    .map(whole)
    .collect();
    Ok(Json(json!({ "items": items, "teamAbsences": away })).into_response())
}

/// The member's own reminders, without those about a meeting, a call or a
/// task: the planning shows them there.
async fn reminders(period: Period<'_>, user_id: &str) -> Items {
    let reminders = reminder::Entity::find()
        .filter(reminder::Column::GuildId.eq(period.data_id))
        .filter(reminder::Column::UserId.eq(user_id))
        .filter(reminder::Column::TaskId.is_null())
        .filter(reminder::Column::CallId.is_null())
        .filter(reminder::Column::MeetingId.is_null())
        .filter(reminder::Column::TargetTime.between(period.start, period.end))
        .all(period.db)
        .await?;
    let shown = reminders.iter().map(|reminder| {
        let first_line = reminder.message.split('\n').next().unwrap_or_default();
        json!({
            "kind": "reminder",
            "id": reminder.id,
            "title": cut(first_line, LONGEST_TITLE),
            "start": iso_date(&reminder.target_time),
            "description": reminder.message,
            "href": "/planning",
            "meta": { "fired": reminder.fired },
        })
    });
    Ok(shown.collect())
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

/// The events of Discord, then those of Kotbo that have a date and no event
/// on Discord.
async fn events(
    engine: &AEngine,
    period: Period<'_>,
    sees_tournaments: bool,
    sees_lotteries: bool,
) -> Items {
    let ours = event::Entity::find()
        .filter(event::Column::GuildId.eq(period.data_id))
        .filter(event::Column::Kind.is_in([EventType::Custom, EventType::Tournament]))
        .filter(event::Column::Status.ne(EventStatus::Cancelled))
        .all(period.db);
    let read = async {
        tokio::try_join!(
            ours,
            shown_elsewhere(period, sees_tournaments, sees_lotteries)
        )
    };
    let (read, on_discord) =
        tokio::join!(read, scheduled_events::of_server(engine, period.guild_id));
    let (ours, elsewhere) = read?;

    let mut items = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for planned in &on_discord {
        let id = planned["id"].as_str().unwrap_or_default();
        let status = planned["status"].as_i64();
        let Some(start) = planned["start"].as_str().and_then(date_in) else {
            continue;
        };
        if elsewhere.contains(id) || status == Some(EVENT_CANCELED) {
            continue;
        }
        seen.insert(id);
        if !period.holds(start, planned["end"].as_str().and_then(date_in)) {
            continue;
        }
        // The last one written wins, as in the bot.
        let ours = ours
            .iter()
            .rfind(|event| event.discord_event_id.as_deref() == Some(id));
        let href = ours.map_or_else(
            || "/events".to_string(),
            |event| format!("/events/edit/{}", event.id),
        );
        let status = match status {
            Some(EVENT_ACTIVE) => "ACTIVE",
            Some(EVENT_COMPLETED) => "COMPLETED",
            _ => "SCHEDULED",
        };
        items.push(json!({
            "kind": "server_event",
            "id": id,
            "title": planned["name"],
            "start": planned["start"],
            "end": planned["end"],
            "description": planned["description"],
            "href": href,
            "externalUrl": planned["url"],
            "meta": {
                "status": status,
                "location": planned["location"],
                "channelId": planned["channelId"],
                "interested": planned["userCount"],
                "managedByKotbo": ours.is_some(),
            },
        }));
    }
    for event in &ours {
        let is_seen = event
            .discord_event_id
            .as_deref()
            .is_some_and(|id| seen.contains(id));
        if is_seen || event.trigger_type.as_deref() != Some("SCHEDULED") {
            continue;
        }
        let start = event.trigger_value.as_deref().and_then(date_in);
        let Some(start) = start.filter(|start| period.holds(*start, None)) else {
            continue;
        };
        items.push(json!({
            "kind": "server_event",
            "id": format!("kotbo:{}", event.id),
            "title": event.title,
            "start": iso_date(&start),
            "description": event.description,
            "href": format!("/events/edit/{}", event.id),
            "meta": {
                "status": event.status.db_value(),
                "location": null,
                "channelId": null,
                "interested": null,
                "managedByKotbo": true,
            },
        }));
    }
    Ok(items)
}

async fn giveaways(period: Period<'_>) -> Items {
    type Row = (
        String,
        String,
        Option<String>,
        NaiveDateTime,
        bool,
        i32,
        String,
        Option<i32>,
    );
    // The participants are counted by the database: a list can be long.
    let joined = Func::cust("cardinality").arg(Expr::col(giveaway::Column::Participants));
    let giveaways: Vec<Row> = giveaway::Entity::find()
        .select_only()
        .columns([
            giveaway::Column::Id,
            giveaway::Column::Prize,
            giveaway::Column::Description,
            giveaway::Column::EndsAt,
            giveaway::Column::Ended,
            giveaway::Column::WinnerCount,
            giveaway::Column::ChannelId,
        ])
        .expr_as(joined, "joined")
        .filter(giveaway::Column::GuildId.eq(period.data_id))
        .filter(giveaway::Column::EndsAt.between(period.start, period.end))
        .into_tuple()
        .all(period.db)
        .await?;
    let shown = giveaways.into_iter().map(
        |(id, prize, description, ends_at, ended, winners, channel_id, joined)| {
            json!({
                "kind": "giveaway",
                "id": id,
                "title": prize,
                "start": iso_date(&ends_at),
                "description": description,
                "href": "/giveaways",
                "meta": {
                    "ended": ended,
                    "participants": joined.unwrap_or(0),
                    "winnerCount": winners,
                    "channelId": channel_id,
                },
            })
        },
    );
    Ok(shown.collect())
}

/// Planned in the period, or started before its end and not over before its
/// start.
async fn tournaments(period: Period<'_>) -> Items {
    let is_planned = Condition::all()
        .add(tournament::Column::StartedAt.is_null())
        .add(tournament::Column::ScheduledAt.between(period.start, period.end));
    let is_played = Condition::all()
        .add(tournament::Column::StartedAt.lte(period.end))
        .add(
            Condition::any()
                .add(tournament::Column::FinishedAt.is_null())
                .add(tournament::Column::FinishedAt.gte(period.start)),
        );
    let tournaments = tournament::Entity::find()
        .filter(tournament::Column::GuildId.eq(period.data_id))
        .filter(tournament::Column::Status.ne(CANCELLED))
        .filter(Condition::any().add(is_planned).add(is_played))
        .all(period.db)
        .await?;
    if tournaments.is_empty() {
        return Ok(Vec::new());
    }
    let ids = tournaments.iter().map(|tournament| tournament.id.as_str());
    let entrants: HashMap<String, i64> = entrant::Entity::find()
        .select_only()
        .column(entrant::Column::TournamentId)
        .column_as(entrant::Column::Id.count(), "entrants")
        .filter(entrant::Column::TournamentId.is_in(ids))
        .group_by(entrant::Column::TournamentId)
        .into_tuple::<(String, i64)>()
        .all(period.db)
        .await?
        .into_iter()
        .collect();
    let shown = tournaments.iter().filter_map(|tournament| {
        // When it is planned until it starts, then when it was really played.
        let from = tournament.started_at.or(tournament.scheduled_at)?;
        let to = tournament.started_at.and(tournament.finished_at);
        Some(json!({
            "kind": "tournament",
            "id": tournament.id,
            "title": tournament.title,
            "start": iso_date(&from),
            "end": to.as_ref().map(iso_date),
            "description": written(&tournament.description),
            "href": "/tournaments",
            "meta": {
                "status": tournament.status,
                "entrants": entrants.get(tournament.id.as_str()).copied().unwrap_or(0),
            },
        }))
    });
    Ok(shown.collect())
}

/// When they were drawn, else when they will be.
async fn lotteries(period: Period<'_>) -> Items {
    let will_be = Condition::all()
        .add(lottery::Column::DrawnAt.is_null())
        .add(lottery::Column::EndsAt.between(period.start, period.end));
    let drawn = lottery::Column::DrawnAt.between(period.start, period.end);
    let lotteries = lottery::Entity::find()
        .filter(lottery::Column::GuildId.eq(period.data_id))
        .filter(lottery::Column::Status.ne(CANCELLED))
        .filter(Condition::any().add(will_be).add(drawn))
        .all(period.db)
        .await?;
    let shown = lotteries.iter().map(|lottery| {
        json!({
            "kind": "lottery",
            "id": lottery.id,
            "title": lottery.title,
            "start": iso_date(lottery.drawn_at.as_ref().unwrap_or(&lottery.ends_at)),
            "description": written(&lottery.description),
            "href": "/lotteries",
            "meta": { "status": lottery.status, "tickets": lottery.ticket_count },
        })
    });
    Ok(shown.collect())
}

/// The runs of the planned tasks, the server's own even inside a network.
async fn tasks(period: Period<'_>) -> Items {
    let tasks = task::Entity::find()
        .filter(task::Column::GuildId.eq(period.guild_id))
        .filter(task::Column::Enabled.eq(true))
        .all(period.db)
        .await?;
    let days = (period.end - period.start).num_milliseconds() as f64 / 86_400_000.0;
    let most = (days.max(1.0) * MOST_RUNS_A_DAY).ceil() as usize;
    let mut items = Vec::new();
    for task in &tasks {
        let mut runs = cron::occurrences(&task.cron, period.start, period.end, most + 1);
        if runs.len() > most {
            continue;
        }
        if task.run_once {
            runs.truncate(1);
        }
        items.extend(runs.iter().map(iso_date).map(|run| {
            json!({
                "kind": "schedule",
                "id": format!("{}:{run}", task.id),
                "title": task.name,
                "start": run,
                "description": task.message,
                "href": "/schedules",
                "meta": {
                    "taskType": task.kind,
                    "channelId": task.target_id,
                    "runOnce": task.run_once,
                },
            })
        }));
    }
    Ok(items)
}

/// The ends of the tutorings going on: the date set, else the days planned
/// from the start. A tutoring is the server's own, even inside a network.
async fn tutorings(period: Period<'_>) -> Items {
    let mut ending: Vec<(NaiveDateTime, tutoring::Model)> = tutoring::Entity::find()
        .filter(tutoring::Column::GuildId.eq(period.guild_id))
        .filter(tutoring::Column::Status.eq(TestingPeriodStatus::Ongoing))
        .all(period.db)
        .await?
        .into_iter()
        .map(|tutoring| {
            let planned = TimeDelta::days(i64::from(tutoring.planned_duration_days));
            let end = tutoring.end_date.unwrap_or(tutoring.start_date + planned);
            (end, tutoring)
        })
        .collect();
    ending.retain(|(end, _)| period.holds(*end, None));
    let ids: Vec<&str> = ending
        .iter()
        .flat_map(|(_, tutoring)| {
            let tutored = Some(tutoring.staff_user_id.as_str());
            tutored.into_iter().chain(tutoring.mentor_id.as_deref())
        })
        .collect();
    let staff = staff_by_id(period.db, ids.into_iter()).await?;
    let shown = ending.iter().filter_map(|(end, tutoring)| {
        let tutored = staff.get(tutoring.staff_user_id.as_str())?;
        let tutor = tutoring.mentor_id.as_deref().and_then(|id| staff.get(id));
        Some(json!({
            "kind": "testing_end",
            "id": tutoring.id,
            "title": name_of(tutored).unwrap_or(&tutored.user_id),
            "start": iso_date(end),
            "href": "/tutoring",
            "meta": {
                "mentor": tutor.and_then(name_of),
                "targetGrade": tutoring.target_grade,
            },
        }))
    });
    Ok(shown.collect())
}

async fn sanctions(period: Period<'_>) -> Items {
    let sanctions = sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(period.data_id))
        .filter(sanction::Column::Status.eq(SanctionStatus::Active))
        .filter(sanction::Column::Kind.is_in([SanctionType::Timeout, SanctionType::TempBan]))
        .filter(sanction::Column::ExpiresAt.between(period.start, period.end))
        .limit(MOST_SANCTIONS)
        .all(period.db)
        .await?;
    let shown = sanctions.iter().map(|sanction| {
        let tag = sanction.target_tag.as_deref().and_then(written);
        json!({
            "kind": "sanction_end",
            "id": sanction.id,
            "title": tag.unwrap_or(&sanction.target_user_id),
            "start": sanction.expires_at.as_ref().map(iso_date),
            "description": sanction.reason,
            "href": "/security/sanctions",
            "meta": { "sanctionType": sanction.kind.db_value() },
        })
    });
    Ok(shown.collect())
}

/// The absences of the whole team: the calendar only has the members ticked,
/// and the page warns when too few are left.
async fn absences(period: Period<'_>) -> Items {
    let absences = absence::Entity::find()
        .filter(absence::Column::GuildId.eq(period.data_id))
        .filter(absence::Column::Status.is_in([
            AbsenceStatus::Approved,
            AbsenceStatus::Acknowledged,
            AbsenceStatus::Pending,
        ]))
        .filter(absence::Column::StartDate.lte(period.end))
        .filter(
            Condition::any()
                .add(absence::Column::EndDate.gte(period.start))
                .add(absence::Column::IsIndefinite.eq(true)),
        )
        .all(period.db)
        .await?;
    // Collected first: a closure that lends a name, kept inside a future,
    // stops the handler from being `Send`.
    let ids: Vec<&str> = absences
        .iter()
        .map(|absence| absence.staff_user_id.as_str())
        .collect();
    let staff = staff_by_id(period.db, ids.into_iter()).await?;
    let shown = absences.iter().filter_map(|absence| {
        let away = staff.get(absence.staff_user_id.as_str())?;
        Some(json!({
            "staffName": name_of(away).unwrap_or(&away.user_id),
            "start": iso_date(&absence.start_date),
            "end": absence.end_date.as_ref().map(iso_date),
        }))
    });
    Ok(shown.collect())
}
