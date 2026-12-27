//! `GET /tutoring/overview`: what a member sees on opening the page. Their
//! own tutoring, those they tutor and, for those in charge, all of them.
use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, DerivePartialModel};

use super::{Doing, enter, is_in_charge, settings, staff_line};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::{
    mentor_report as report, staff_member, testing_period as period,
    testing_period::TestingPeriodStatus, tutoring_checklist_progress as progress,
    tutoring_checklist_progress::TutoringItemState, tutoring_config, tutoring_item as objective,
};
use guild_core::access::InGuild;

/// The tutorings a list shows at most.
const MOST_TUTORINGS: u64 = 200;
const SECONDS_IN_DAY: i64 = 86_400;

/// What a tutoring shows of its newcomer and of its tutor.
#[derive(DerivePartialModel, Serialize)]
#[sea_orm(entity = "staff_member::Entity")]
#[serde(rename_all = "camelCase")]
pub(super) struct StaffCard {
    id: String,
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    grade: String,
}

/// The cards of the members `lines` name, by their line in the staff.
pub(super) async fn staff_cards(
    db: &ADb,
    lines: HashSet<&str>,
) -> Result<HashMap<String, StaffCard>, DbErr> {
    if lines.is_empty() {
        return Ok(HashMap::new());
    }
    let cards = staff_member::Entity::find()
        .filter(staff_member::Column::Id.is_in(lines))
        .into_partial_model::<StaffCard>()
        .all(db)
        .await?;
    Ok(cards
        .into_iter()
        .map(|card| (card.id.clone(), card))
        .collect())
}

/// An objective counts for a tutoring when it is for everyone, or aims at
/// its pole and its grade.
pub(super) fn applies_to(objective: &objective::Model, tutoring: &period::Model) -> bool {
    let same = |wanted: &Option<String>, aimed: &Option<String>| {
        wanted.as_deref().is_none_or(str::is_empty) || wanted == aimed
    };
    same(&objective.hierarchy_id, &tutoring.hierarchy_id)
        && same(&objective.grade, &tutoring.target_grade)
}

/// The tutorings of the server matching `which`, the latest first.
fn latest(guild_id: &str, which: Condition, most: u64) -> Select<period::Entity> {
    period::Entity::find()
        .filter(period::Column::GuildId.eq(guild_id))
        .filter(which)
        .order_by_desc(period::Column::StartDate)
        .limit(most)
}

/// A tutoring summed up.
#[derive(Serialize)]
pub(super) struct Summary<'a> {
    #[serde(flatten)]
    pub(super) state: StateOfTutoring<'a>,
    /// How many were written.
    pub(super) reports: i64,
}

/// How far a tutoring is, and when its tutor reports next.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StateOfTutoring<'a> {
    id: &'a str,
    status: &'static str,
    start_date: IsoDate,
    end_date: Option<IsoDate>,
    planned_duration_days: i32,
    target_grade: Option<&'a str>,
    hierarchy_id: Option<&'a str>,
    notes: Option<&'a str>,
    doing_list_id: Option<&'a str>,
    apprentice: Option<&'a StaffCard>,
    mentor: Option<&'a StaffCard>,
    pub(super) days_elapsed: i64,
    pub(super) progress: Reached,
    last_report_at: Option<IsoDate>,
    next_report_at: Option<IsoDate>,
    report_overdue: bool,
}

/// The objectives of a tutoring, and those reached.
#[derive(Serialize)]
pub(super) struct Reached {
    pub(super) total: usize,
    pub(super) acquired: usize,
    learning: usize,
}

/// What the summaries are made of.
#[derive(Default)]
pub(super) struct Followed {
    /// The objectives of each tutoring, and where the newcomer is with them.
    states: HashMap<String, HashMap<String, TutoringItemState>>,
    reports: HashMap<String, i64>,
    staff: HashMap<String, StaffCard>,
}

impl Followed {
    pub(super) async fn of(db: &ADb, tutorings: &[&period::Model]) -> Result<Self, DbErr> {
        if tutorings.is_empty() {
            return Ok(Self::default());
        }
        let ids: Vec<&str> = tutorings
            .iter()
            .map(|tutoring| tutoring.id.as_str())
            .collect();
        let states = progress::Entity::find()
            .select_only()
            .columns([
                progress::Column::PeriodId,
                progress::Column::ItemId,
                progress::Column::State,
            ])
            .filter(progress::Column::PeriodId.is_in(ids.iter().copied()))
            .into_tuple::<(String, String, TutoringItemState)>()
            .all(db);
        let reports = report::Entity::find()
            .select_only()
            .column(report::Column::PeriodId)
            .column_as(report::Column::Id.count(), "reports")
            .filter(report::Column::PeriodId.is_in(ids.iter().copied()))
            .group_by(report::Column::PeriodId)
            .into_tuple::<(String, i64)>()
            .all(db);
        let staff_ids: HashSet<&str> = tutorings
            .iter()
            .flat_map(|tutoring| {
                [
                    Some(tutoring.staff_user_id.as_str()),
                    tutoring.mentor_id.as_deref(),
                ]
            })
            .flatten()
            .collect();
        let staff = staff_cards(db, staff_ids);
        let (rows, reports, staff) = tokio::try_join!(states, reports, staff)?;

        let mut states: HashMap<String, HashMap<String, TutoringItemState>> = HashMap::new();
        for (tutoring, objective, state) in rows {
            states.entry(tutoring).or_default().insert(objective, state);
        }
        Ok(Self {
            states,
            reports: reports.into_iter().collect(),
            staff,
        })
    }

    /// How far the objectives of `tutoring` are, and when its tutor reports next.
    pub(super) fn summary<'a>(
        &'a self,
        tutoring: &'a period::Model,
        objectives: &[objective::Model],
        report_interval_days: i32,
    ) -> Summary<'a> {
        let mut progress = Reached {
            total: 0,
            acquired: 0,
            learning: 0,
        };
        let states = self.states.get(&tutoring.id);
        for objective in objectives {
            if !applies_to(objective, tutoring) {
                continue;
            }
            progress.total += 1;
            match states.and_then(|states| states.get(&objective.id)) {
                Some(TutoringItemState::Acquired) => progress.acquired += 1,
                Some(TutoringItemState::Known) => progress.learning += 1,
                _ => {}
            }
        }
        let now = Utc::now().naive_utc();
        let is_ongoing = tutoring.status == TestingPeriodStatus::Ongoing;
        let next_report = (is_ongoing && tutoring.mentor_id.is_some()).then(|| {
            tutoring.last_report_at.unwrap_or(tutoring.start_date)
                + TimeDelta::days(i64::from(report_interval_days))
        });
        let lasted = tutoring.end_date.unwrap_or(now) - tutoring.start_date;
        let mentor = tutoring.mentor_id.as_deref();
        Summary {
            state: StateOfTutoring {
                id: &tutoring.id,
                status: tutoring.status.db_value(),
                start_date: IsoDate(tutoring.start_date),
                end_date: tutoring.end_date.map(IsoDate),
                planned_duration_days: tutoring.planned_duration_days,
                target_grade: tutoring.target_grade.as_deref(),
                hierarchy_id: tutoring.hierarchy_id.as_deref(),
                notes: tutoring.notes.as_deref(),
                doing_list_id: tutoring.doing_list_id.as_deref(),
                apprentice: self.staff.get(&tutoring.staff_user_id),
                mentor: mentor.and_then(|mentor| self.staff.get(mentor)),
                days_elapsed: lasted.num_seconds().div_euclid(SECONDS_IN_DAY).max(0),
                progress,
                last_report_at: tutoring.last_report_at.map(IsoDate),
                next_report_at: next_report.map(IsoDate),
                report_overdue: next_report.is_some_and(|due| due < now),
            },
            reports: self.reports.get(&tutoring.id).copied().unwrap_or(0),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OverviewAnswer<'a> {
    can_manage: bool,
    is_tutor: bool,
    mine: Option<&'a Summary<'a>>,
    mentoring: Vec<&'a Summary<'a>>,
    all: Vec<&'a Summary<'a>>,
    config: Rhythm,
}

/// How a tutoring is followed on the server.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Rhythm {
    min_test_days: i32,
    report_interval_days: i32,
}

impl Rhythm {
    pub(super) fn of(settings: &tutoring_config::Model) -> Self {
        Self {
            min_test_days: settings.min_test_days,
            report_interval_days: settings.report_interval_days,
        }
    }
}

/// `GET /tutoring/overview`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::ReadingOwn).await?;
    let (line, settings, objectives) = tokio::try_join!(
        staff_line(db, &data_id, &member.session.user_id),
        settings::of_server(db, &data_id),
        objective::Entity::find()
            .filter(objective::Column::GuildId.eq(data_id.as_str()))
            .all(db),
    )?;
    let is_tutor = line.as_ref().is_some_and(|(_, is_tutor)| *is_tutor);
    let can_manage = is_in_charge(&member, is_tutor);
    let interval = settings.report_interval_days;
    let ongoing = || Condition::all().add(period::Column::Status.eq(TestingPeriodStatus::Ongoing));

    let own = async {
        let Some((staff_id, _)) = &line else {
            return Ok((None, Vec::new()));
        };
        let mine = ongoing().add(period::Column::StaffUserId.eq(staff_id.as_str()));
        let mentoring = ongoing().add(period::Column::MentorId.eq(staff_id.as_str()));
        tokio::try_join!(
            latest(&member.guild_id, mine, 1).one(db),
            latest(&member.guild_id, mentoring, MOST_TUTORINGS).all(db),
        )
    };
    let all = async {
        if !can_manage {
            return Ok(Vec::new());
        }
        let every = latest(&member.guild_id, Condition::all(), MOST_TUTORINGS);
        every.all(db).await
    };
    let ((mine, mentoring), all) = tokio::try_join!(own, all)?;

    // The same tutoring may be in the three lists: it is summed up once.
    let mut seen = HashSet::new();
    let listed: Vec<&period::Model> = mine
        .iter()
        .chain(&mentoring)
        .chain(&all)
        .filter(|tutoring| seen.insert(tutoring.id.as_str()))
        .collect();
    let followed = Followed::of(db, &listed).await?;
    let summaries: HashMap<&str, Summary> = listed
        .into_iter()
        .map(|tutoring| {
            let summary = followed.summary(tutoring, &objectives, interval);
            (tutoring.id.as_str(), summary)
        })
        .collect();
    let shown = |list: &[period::Model]| -> Vec<&Summary> {
        list.iter()
            .filter_map(|tutoring| summaries.get(tutoring.id.as_str()))
            .collect()
    };
    Ok(Json(OverviewAnswer {
        can_manage,
        is_tutor,
        mine: mine
            .as_ref()
            .and_then(|tutoring| summaries.get(tutoring.id.as_str())),
        mentoring: shown(&mentoring),
        all: shown(&all),
        config: Rhythm::of(&settings),
    })
    .into_response())
}
