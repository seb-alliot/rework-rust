//! What the sheet holds.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, DerivePartialModel, JoinType};
use std::slice;

use crate::{
    ongoing_in_full::{ShownLog, VoiceTime},
    overview::{Followed, Rhythm, StaffCard, StateOfTutoring, Summary, applies_to, staff_cards},
    settings,
    trial_periods::ShownReport,
};
use base_writing::format::IsoDate;
use entities_servers::member_profile as profile;
use entities_team::{
    doing_list as list, doing_list_column as step, doing_list_item as card,
    mentor_report as report, staff_absence as absence, staff_member, staff_task as task,
    testing_period as period, tutoring_checklist_progress as progress,
    tutoring_checklist_progress::TutoringItemState, tutoring_config, tutoring_item as objective,
    tutoring_log as log,
};

/// What a sheet lists at most.
const MOST_LOGS: u64 = 100;

const MOST_ABSENCES: u64 = 5;

const MOST_MISSIONS: u64 = 100;

/// What the sheet of a tutoring is made of.
pub(super) struct SheetRows {
    settings: tutoring_config::Model,
    objectives: Vec<objective::Model>,
    states: Vec<progress::Model>,
    reports: Vec<report::Model>,
    logs: Vec<log::Model>,
    absences: Vec<absence::Model>,
    followed: Followed,
    authors: HashMap<String, StaffCard>,
    voice: Option<VoiceTime>,
    missions: Option<Missions>,
}

/// The whole sheet of a tutoring.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sheet<'a> {
    #[serde(flatten)]
    state: StateOfTutoring<'a>,
    readiness: [Readiness; 3],
    objectives: Vec<ObjectiveOfSheet<'a>>,
    reports: Vec<SignedReport<'a>>,
    logs: Vec<ShownLog<'a>>,
    absences: Vec<ComingAbsence<'a>>,
    vocal_stats: Option<VoiceTime>,
    missions: Option<&'a Missions>,
    config: Rhythm,
}

/// What the decision looks at, and whether it is reached.
#[derive(Serialize)]
struct Readiness {
    key: &'static str,
    ok: bool,
    /// Whether it holds the decision back.
    blocking: bool,
    value: i64,
    target: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ObjectiveOfSheet<'a> {
    id: &'a str,
    category: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    state: &'static str,
    completed_at: Option<IsoDate>,
}

#[derive(Serialize)]
struct SignedReport<'a> {
    #[serde(flatten)]
    report: ShownReport<'a>,
    author: Option<&'a StaffCard>,
}

/// A coming absence of the newcomer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ComingAbsence<'a> {
    id: &'a str,
    start_date: IsoDate,
    end_date: Option<IsoDate>,
    is_indefinite: bool,
    reason: &'a str,
    status: &'static str,
}

impl<'a> From<&'a absence::Model> for ComingAbsence<'a> {
    fn from(absence: &'a absence::Model) -> Self {
        Self {
            id: &absence.id,
            start_date: IsoDate(absence.start_date),
            end_date: absence.end_date.map(IsoDate),
            is_indefinite: absence.is_indefinite,
            reason: &absence.reason,
            status: absence.status.db_value(),
        }
    }
}

impl SheetRows {
    pub(super) async fn of(
        db: &ADb,
        data_id: &str,
        tutoring: &period::Model,
    ) -> Result<Self, DbErr> {
        let period_id = tutoring.id.as_str();
        let coming = Condition::any()
            .add(absence::Column::EndDate.gte(Utc::now().naive_utc()))
            .add(absence::Column::IsIndefinite.eq(true));
        let (settings, objectives, states, reports, logs, absences, newcomer_user_id) = tokio::try_join!(
            settings::of_server(db, data_id),
            objective::Entity::find()
                .filter(objective::Column::GuildId.eq(data_id))
                .order_by_asc(objective::Column::SortOrder)
                .order_by_asc(objective::Column::CreatedAt)
                .all(db),
            progress::Entity::find()
                .filter(progress::Column::PeriodId.eq(period_id))
                .all(db),
            report::Entity::find()
                .filter(report::Column::PeriodId.eq(period_id))
                .order_by_desc(report::Column::CreatedAt)
                .all(db),
            log::Entity::find()
                .filter(log::Column::PeriodId.eq(period_id))
                .order_by_desc(log::Column::Date)
                .limit(MOST_LOGS)
                .all(db),
            absence::Entity::find()
                .filter(absence::Column::GuildId.eq(data_id))
                .filter(absence::Column::StaffUserId.eq(tutoring.staff_user_id.as_str()))
                .filter(coming)
                .order_by_asc(absence::Column::StartDate)
                .limit(MOST_ABSENCES)
                .all(db),
            staff_member::Entity::find_by_id(tutoring.staff_user_id.as_str())
                .select_only()
                .column(staff_member::Column::UserId)
                .into_tuple::<String>()
                .one(db),
        )?;
        let authors: HashSet<&str> = reports
            .iter()
            .map(|report| report.author_id.as_str())
            .collect();
        let (followed, authors, voice, missions) = tokio::try_join!(
            Followed::of(db, slice::from_ref(&tutoring)),
            staff_cards(db, authors),
            voice_time(db, data_id, newcomer_user_id.as_deref()),
            Missions::of(db, tutoring, newcomer_user_id.as_deref()),
        )?;
        Ok(Self {
            settings,
            objectives,
            states,
            reports,
            logs,
            absences,
            followed,
            authors,
            voice,
            missions,
        })
    }

    pub(super) fn shown<'a>(&'a self, tutoring: &'a period::Model) -> Sheet<'a> {
        let interval = self.settings.report_interval_days;
        let summary = self.followed.summary(tutoring, &self.objectives, interval);
        Sheet {
            readiness: self.readiness(&summary),
            state: summary.state,
            objectives: self.objectives_of(tutoring),
            reports: self
                .reports
                .iter()
                .map(|report| SignedReport {
                    report: report.into(),
                    author: self.authors.get(&report.author_id),
                })
                .collect(),
            logs: self.logs.iter().map(ShownLog::from).collect(),
            absences: self.absences.iter().map(ComingAbsence::from).collect(),
            vocal_stats: self.voice,
            missions: self.missions.as_ref(),
            config: Rhythm::of(&self.settings),
        }
    }

    /// Only the duration holds the decision back: the two others inform it.
    fn readiness(&self, summary: &Summary) -> [Readiness; 3] {
        let whole = |count: usize| i64::try_from(count).unwrap_or(0);
        let days = summary.state.days_elapsed;
        let least_days = i64::from(self.settings.min_test_days);
        let progress = &summary.state.progress;
        [
            Readiness {
                key: "duration",
                ok: days >= least_days,
                blocking: true,
                value: days,
                target: least_days,
            },
            Readiness {
                key: "objectives",
                ok: progress.acquired == progress.total,
                blocking: false,
                value: whole(progress.acquired),
                target: whole(progress.total),
            },
            Readiness {
                key: "reports",
                ok: summary.reports > 0,
                blocking: false,
                value: summary.reports,
                target: 1,
            },
        ]
    }

    fn objectives_of<'a>(&'a self, tutoring: &period::Model) -> Vec<ObjectiveOfSheet<'a>> {
        let states: HashMap<&str, &progress::Model> = self
            .states
            .iter()
            .map(|state| (state.item_id.as_str(), state))
            .collect();
        self.objectives
            .iter()
            .filter(|objective| applies_to(objective, tutoring))
            .map(|objective| {
                let state = states.get(objective.id.as_str());
                let unchecked = TutoringItemState::Unchecked;
                ObjectiveOfSheet {
                    id: &objective.id,
                    category: &objective.category,
                    title: &objective.title,
                    description: objective.description.as_deref(),
                    state: state.map_or(&unchecked, |state| &state.state).db_value(),
                    completed_at: state.and_then(|state| state.completed_at.map(IsoDate)),
                }
            })
            .collect()
    }
}

/// Whoever a task is given to; a task names two members of the staff.
fn assignee_of_task() -> RelationDef {
    task::Entity::belongs_to(staff_member::Entity)
        .from(task::Column::AssigneeId)
        .to(staff_member::Column::Id)
        .into()
}

/// The time the newcomer spent in voice channels, `None` without a profile.
async fn voice_time(
    db: &ADb,
    data_id: &str,
    user_id: Option<&str>,
) -> Result<Option<VoiceTime>, DbErr> {
    let Some(user_id) = user_id else {
        return Ok(None);
    };
    let voice = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::VoiceTimeSeconds,
            profile::Column::VoiceSessionCount,
        ])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.eq(user_id))
        .into_tuple::<(i32, i32)>()
        .one(db)
        .await?;
    Ok(
        voice.map(|(voice_time_seconds, voice_session_count)| VoiceTime {
            voice_time_seconds,
            voice_session_count,
        }),
    )
}

/// A card of the list, without what it describes.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "card::Entity")]
struct Mission {
    id: String,
    column_id: String,
    number: i32,
    title: String,
    due_date: Option<NaiveDateTime>,
    staff_task_id: Option<String>,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "step::Entity")]
struct Step {
    id: String,
    name: String,
    is_done: bool,
}

/// The list the missions of the tutoring are followed on, and its first cards.
#[derive(Serialize)]
struct Missions {
    list: ListOfMissions,
    items: Vec<ShownMission>,
}

#[derive(Serialize)]
struct ListOfMissions {
    id: String,
    name: String,
    key: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownMission {
    id: String,
    key: String,
    title: String,
    due_date: Option<IsoDate>,
    /// The name of its column.
    column: String,
    done: bool,
    assigned_to_apprentice: bool,
}

impl Missions {
    /// `None` when the tutoring has no list.
    async fn of(
        db: &ADb,
        tutoring: &period::Model,
        newcomer_user_id: Option<&str>,
    ) -> Result<Option<Self>, DbErr> {
        let Some(list_id) = tutoring.doing_list_id.as_deref() else {
            return Ok(None);
        };
        let list = list::Entity::find_by_id(list_id)
            .select_only()
            .columns([list::Column::Name, list::Column::Key])
            .into_tuple::<(String, String)>()
            .one(db)
            .await?;
        let Some((list_name, list_key)) = list else {
            return Ok(None);
        };
        let (cards, steps) = tokio::try_join!(
            card::Entity::find()
                .filter(card::Column::ListId.eq(list_id))
                .order_by_asc(card::Column::Number)
                .limit(MOST_MISSIONS)
                .into_partial_model::<Mission>()
                .all(db),
            step::Entity::find()
                .filter(step::Column::ListId.eq(list_id))
                .into_partial_model::<Step>()
                .all(db),
        )?;
        let task_ids = cards
            .iter()
            .filter_map(|card| card.staff_task_id.as_deref());
        // Each task with the Discord id of whoever it is given to.
        let tasks = task::Entity::find()
            .select_only()
            .column(task::Column::Id)
            .column(staff_member::Column::UserId)
            .join(JoinType::InnerJoin, assignee_of_task())
            .filter(task::Column::Id.is_in(task_ids))
            .into_tuple::<(String, String)>()
            .all(db)
            .await?;
        // The Discord id of whoever a task is given to.
        let given_to: HashMap<&str, &str> = tasks
            .iter()
            .map(|(id, assignee)| (id.as_str(), assignee.as_str()))
            .collect();
        let steps: HashMap<&str, &Step> =
            steps.iter().map(|step| (step.id.as_str(), step)).collect();
        let items = cards
            .into_iter()
            .filter_map(|card| {
                let step = steps.get(card.column_id.as_str())?;
                let task_id = card.staff_task_id.as_deref();
                let given_to = task_id.and_then(|id| given_to.get(id).copied());
                Some(ShownMission {
                    id: card.id,
                    key: format!("{list_key}-{}", card.number),
                    title: card.title,
                    due_date: card.due_date.map(IsoDate),
                    column: step.name.clone(),
                    done: step.is_done,
                    assigned_to_apprentice: given_to.is_some() && given_to == newcomer_user_id,
                })
            })
            .collect();
        let list = ListOfMissions {
            id: list_id.to_string(),
            name: list_name,
            key: list_key,
        };
        Ok(Some(Self { list, items }))
    }
}
