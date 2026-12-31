//! `GET /evaluations`: the latest evaluations of the staff, the last one of
//! each member, and the mean of their scores.
//!
//! The dashboard makes them in Rust: `new_evaluations.rs`.
use runique::{
    aliases::ADb,
    prelude::{Serialize, *},
};

use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::{staff_evaluation as evaluation, staff_member};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server_of,
};

/// The module, and its section.
const EVALUATIONS: &str = "evaluations";
const MOST_SHOWN: u64 = 100;
const MOST_OF_A_MEMBER: u64 = 50;

/// The latest evaluations of a server, and the names of its staff.
pub struct Overview {
    /// From the latest to the oldest.
    evaluations: Vec<evaluation::Model>,
    /// The account of each member of the staff, with their name.
    staff: Vec<(String, Option<String>)>,
}

impl Overview {
    pub async fn of(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let data_id = data_server_of(db, guild_id, evaluation::Entity).await;
        let evaluations =
            search!(evaluation::Entity => GuildId eq data_id.as_str(), desc PeriodEnd)
                .limit(MOST_SHOWN)
                .all(db);
        let staff = search!(staff_member::Entity => GuildId eq data_id.as_str())
            .into_select()
            .select_only()
            .columns([
                staff_member::Column::UserId,
                staff_member::Column::DisplayName,
            ])
            .into_tuple::<(String, Option<String>)>()
            .all(db);
        let (evaluations, staff) = tokio::try_join!(evaluations, staff)?;
        Ok(Self { evaluations, staff })
    }

    /// The last evaluation of each member.
    pub fn latest(&self) -> Vec<&evaluation::Model> {
        let mut seen = HashSet::new();
        let evaluations = self.evaluations.iter();
        evaluations
            .filter(|evaluation| seen.insert(evaluation.staff_user_id.as_str()))
            .collect()
    }

    /// The name of a member of the staff; their account when it isn't known.
    pub fn name_of<'a>(&'a self, user_id: &'a str) -> &'a str {
        let known = self.staff.iter().find(|(account, _)| account == user_id);
        let name = known.and_then(|(_, name)| name.as_deref());
        name.unwrap_or(user_id)
    }

    /// The mean of the overall scores.
    pub fn mean(&self) -> i64 {
        if self.evaluations.is_empty() {
            return 0;
        }
        let scores = self.evaluations.iter();
        let total: i64 = scores
            .map(|evaluation| i64::from(evaluation.overall_score))
            .sum();
        (total as f64 / self.evaluations.len() as f64).round() as i64
    }
}

/// The evaluations of the account `user_id`, from the latest to the oldest.
pub async fn of_member(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Vec<evaluation::Model>, DbErr> {
    let data_id = data_server_of(db, guild_id, evaluation::Entity).await;
    search!(evaluation::Entity => GuildId eq data_id, StaffUserId eq user_id, desc PeriodEnd)
        .limit(MOST_OF_A_MEMBER)
        .all(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationsAnswer<'a> {
    pub evaluations: Vec<ShownEvaluation<'a>>,
    pub latest_by_staff: Vec<ShownEvaluation<'a>>,
    pub staff_members: Vec<ListedStaff<'a>>,
    pub average_score: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedStaff<'a> {
    pub user_id: &'a str,
    pub display_name: Option<&'a str>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, EVALUATIONS)
        .await?
        .rights(EVALUATIONS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(EVALUATIONS));
    }

    let overview = Overview::of(db, &member.guild_id).await?;
    let latest = overview.latest().into_iter().map(ShownEvaluation::from);
    let evaluations = overview.evaluations.iter().map(ShownEvaluation::from);
    let staff = overview.staff.iter().map(|(user_id, name)| ListedStaff {
        user_id,
        display_name: name.as_deref(),
    });
    Ok(Json(EvaluationsAnswer {
        evaluations: evaluations.collect(),
        latest_by_staff: latest.collect(),
        staff_members: staff.collect(),
        average_score: overview.mean(),
    })
    .into_response())
}

/// An evaluation as the page reads it.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvaluation<'a> {
    id: &'a str,
    guild_id: &'a str,
    staff_user_id: &'a str,
    evaluator_id: Option<&'a str>,
    period_start: IsoDate,
    period_end: IsoDate,
    total_messages: i32,
    total_voice_minutes: i32,
    sanctions_handled: i32,
    tickets_resolved: i32,
    meetings_attended: i32,
    meetings_total: i32,
    absence_days: i32,
    activity_score: i32,
    moderation_score: i32,
    presence_score: i32,
    overall_score: i32,
    trend: &'a str,
    trend_delta: i32,
    manager_note: Option<&'a str>,
    status: &'a str,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a evaluation::Model> for ShownEvaluation<'a> {
    fn from(evaluation: &'a evaluation::Model) -> Self {
        Self {
            id: &evaluation.id,
            guild_id: &evaluation.guild_id,
            staff_user_id: &evaluation.staff_user_id,
            evaluator_id: evaluation.evaluator_id.as_deref(),
            period_start: IsoDate(evaluation.period_start),
            period_end: IsoDate(evaluation.period_end),
            total_messages: evaluation.total_messages,
            total_voice_minutes: evaluation.total_voice_minutes,
            sanctions_handled: evaluation.sanctions_handled,
            tickets_resolved: evaluation.tickets_resolved,
            meetings_attended: evaluation.meetings_attended,
            meetings_total: evaluation.meetings_total,
            absence_days: evaluation.absence_days,
            activity_score: evaluation.activity_score,
            moderation_score: evaluation.moderation_score,
            presence_score: evaluation.presence_score,
            overall_score: evaluation.overall_score,
            trend: &evaluation.trend,
            trend_delta: evaluation.trend_delta,
            manager_note: evaluation.manager_note.as_deref(),
            status: &evaluation.status,
            created_at: IsoDate(evaluation.created_at),
            updated_at: IsoDate(evaluation.updated_at),
        }
    }
}
