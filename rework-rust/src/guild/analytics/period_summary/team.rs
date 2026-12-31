//! The team over a period: its activity, its meetings, its absences, the
//! candidates, and how each one moderates.
use runique::{
    prelude::*,
    sea_orm::{ActiveEnum, DerivePartialModel},
};
use std::borrow::Cow;

use super::{name_or_unknown, period::Period, sanctions::Given};
use base_database::data_server::data_server_of;
use base_writing::format::rounded;
use entities_questionnaires::{
    recruitment_candidature as candidate, recruitment_candidature::CandidatureStatus,
};
use entities_sanctions::sanction_report as report;
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_activity as activity,
    staff_meeting as meeting, staff_meeting_presence as presence,
    staff_meeting_presence::PresenceStatus, staff_member as staff,
};

const MOST_LEADERS: usize = 15;
/// A minute in voice is worth so many messages.
const VOICE_WEIGHT: i64 = 2;

/// Who is on the team, as the summary shows them.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff::Entity")]
struct Teammate {
    id: String,
    user_id: String,
    grade: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

/// One of the most active members of the team.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leader<'a> {
    pub user_id: &'a str,
    pub name: Cow<'a, str>,
    pub grade: &'a str,
    pub avatar_url: Option<&'a str>,
    pub messages: i64,
    pub voice_minutes: i64,
    pub score: i64,
}

/// How many candidates are at one step.
#[derive(Serialize)]
pub struct CandidatesAt {
    pub status: String,
    pub count: i64,
}

/// How a member of the team moderates.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Performance<'a> {
    pub user_id: &'a str,
    pub username: Option<&'a str>,
    pub display_name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
    pub sanctions_count: i64,
    pub reports_count: i64,
    pub report_rate: i64,
    pub warns: i64,
    pub bans: i64,
}

pub(super) struct Team {
    members: Vec<Teammate>,
    /// Messages and voice minutes by identifier of the team's member, in the
    /// order they were met.
    activity: Vec<(String, i64, i64)>,
    /// How many reports of the period each one wrote.
    reports: Vec<(String, i64)>,
    candidates: Vec<(CandidatureStatus, i64)>,
    pub absences: u64,
    pub meetings: usize,
    /// How many come to a meeting, on average, with one decimal.
    pub attendance: f64,
}

pub(super) async fn staff_of_period(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    period: &Period,
) -> Result<Team, DbErr> {
    let staff_data_id = data_server_of(db, guild_id, staff::Entity).await;
    let report_data_id = data_server_of(db, guild_id, report::Entity).await;
    let candidate_data_id = data_server_of(db, guild_id, candidate::Entity).await;
    let members = search!(staff::Entity => GuildId eq staff_data_id.as_str())
        .into_select()
        .into_partial_model::<Teammate>()
        .all(db);
    let activities = search!(activity::Entity =>
        GuildId eq staff_data_id.as_str(), ActivityDate gte period.start, ActivityDate lte period.end)
    .into_select()
    .select_only()
    .columns([
        activity::Column::StaffUserId,
        activity::Column::MessageCount,
        activity::Column::VoiceMinutes,
    ])
    .into_tuple::<(String, i32, i32)>()
    .all(db);
    let reports = report::Entity::find()
        .select_only()
        .column(report::Column::CreatedByUserId)
        .column_as(report::Column::Id.count(), "written")
        .filter(report::Column::GuildId.eq(report_data_id))
        .filter(report::Column::CreatedAt.gte(period.start))
        .filter(report::Column::CreatedAt.lte(period.end))
        .group_by(report::Column::CreatedByUserId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let candidates = candidate::Entity::find()
        .select_only()
        .column(candidate::Column::Status)
        .column_as(candidate::Column::Id.count(), "candidates")
        .filter(candidate::Column::GuildId.eq(candidate_data_id))
        .group_by(candidate::Column::Status)
        .into_tuple::<(CandidatureStatus, i64)>()
        .all(db);
    let counted = [
        AbsenceStatus::Pending,
        AbsenceStatus::Approved,
        AbsenceStatus::Acknowledged,
    ];
    let absences = search!(absence::Entity => GuildId eq data_id, Status in (counted)).count(db);
    let (members, activities, reports, candidates, absences, (meetings, attendance)) = tokio::try_join!(
        members,
        activities,
        reports,
        candidates,
        absences,
        attendance(db, data_id, period),
    )?;

    let mut activity: Vec<(String, i64, i64)> = Vec::new();
    let mut place_of: HashMap<String, usize> = HashMap::new();
    for (member, messages, voice) in activities {
        let place = *place_of.entry(member).or_insert_with_key(|member| {
            activity.push((member.clone(), 0, 0));
            activity.len() - 1
        });
        activity[place].1 += i64::from(messages);
        activity[place].2 += i64::from(voice);
    }
    Ok(Team {
        members,
        activity,
        reports,
        candidates,
        absences,
        meetings,
        attendance,
    })
}

/// The meetings of the period, and how many come to one on average.
async fn attendance(db: &ADb, data_id: &str, period: &Period) -> Result<(usize, f64), DbErr> {
    let meetings: Vec<String> = search!(meeting::Entity =>
        GuildId eq data_id, ScheduledAt gte period.start, ScheduledAt lte period.end)
    .into_select()
    .select_only()
    .column(meeting::Column::Id)
    .into_tuple()
    .all(db)
    .await?;
    if meetings.is_empty() {
        return Ok((0, 0.0));
    }
    let held = meetings.len();
    let came = search!(
        presence::Entity => MeetingId in (meetings), Status eq PresenceStatus::Present
    )
    .count(db)
    .await?;
    Ok((held, rounded(came as f64 / held as f64 * 10.0) / 10.0))
}

impl Team {
    pub fn size(&self) -> usize {
        self.members.len()
    }

    /// The most active ones. The bot gives the identifier of their row in the
    /// team instead of their Discord one, which opened an unknown member.
    pub fn leaderboard(&self) -> Vec<Leader<'_>> {
        let members: HashMap<&str, &Teammate> = self
            .members
            .iter()
            .map(|member| (member.id.as_str(), member))
            .collect();
        let score = |messages: i64, voice: i64| messages + voice * VOICE_WEIGHT;
        let mut leaders: Vec<_> = self
            .activity
            .iter()
            .filter_map(|(id, messages, voice)| {
                Some((*members.get(id.as_str())?, *messages, *voice))
            })
            .collect();
        leaders.sort_by_key(|(_, messages, voice)| std::cmp::Reverse(score(*messages, *voice)));
        leaders
            .into_iter()
            .take(MOST_LEADERS)
            .map(|(member, messages, voice)| {
                let name = member
                    .display_name
                    .as_deref()
                    .or(member.username.as_deref());
                Leader {
                    user_id: &member.user_id,
                    name: name_or_unknown(name),
                    grade: &member.grade,
                    avatar_url: member.avatar_url.as_deref(),
                    messages,
                    voice_minutes: voice,
                    score: score(messages, voice),
                }
            })
            .collect()
    }

    /// The candidates of the server by where they are, whatever the period.
    pub fn pipeline(&self) -> Vec<CandidatesAt> {
        self.candidates
            .iter()
            .map(|(status, count)| CandidatesAt {
                status: status.to_value(),
                count: *count,
            })
            .collect()
    }

    /// The sanctions and the reports of each member of the team, from who made
    /// the most.
    pub fn performance(&self, sanctions: &[Given]) -> Vec<Performance<'_>> {
        #[derive(Clone, Copy, Default)]
        struct Work {
            sanctions: i64,
            reports: i64,
            warns: i64,
            bans: i64,
        }
        let mut works: HashMap<&str, Work> = HashMap::new();
        for given in sanctions {
            let work = works.entry(given.moderator().0).or_default();
            work.sanctions += 1;
            work.warns += i64::from(given.is_warning());
            work.bans += i64::from(given.is_ban());
        }
        for (author, written) in &self.reports {
            works.entry(author).or_default().reports += written;
        }
        let mut performance: Vec<(&Teammate, Work)> = self
            .members
            .iter()
            .map(|member| {
                let work = works.get(member.user_id.as_str());
                (member, work.copied().unwrap_or_default())
            })
            .collect();
        performance.sort_by_key(|(_, work)| std::cmp::Reverse(work.sanctions + work.reports));
        performance
            .into_iter()
            .map(|(member, work)| {
                let report_rate = if work.sanctions > 0 {
                    rounded(work.reports as f64 / work.sanctions as f64 * 100.0) as i64
                } else {
                    0
                };
                Performance {
                    user_id: &member.user_id,
                    username: member.username.as_deref(),
                    display_name: member.display_name.as_deref(),
                    avatar_url: member.avatar_url.as_deref(),
                    sanctions_count: work.sanctions,
                    reports_count: work.reports,
                    report_rate,
                    warns: work.warns,
                    bans: work.bans,
                }
            })
            .collect()
    }
}
