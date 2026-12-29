//! The trial of a newcomer in the staff: its start, what their tutor reports, its end.
// Bot: staffManagementService.ts, `createTestingPeriod`, `addMentorReport` and
// `endTestingPeriod`.
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t};

use super::{Team, change_grade, gone, line_named, stopped};
use base_database::db::{now, set_if_present};
use base_web::response::Failure;
use entities_team::{
    mentor_report::{self, MentorReportType},
    staff_member,
    testing_period::{self, TestingPeriodStatus},
};
use guild_core::language;
use member_notifications::{
    kinds::{Kind, MENTOR_ASSIGNED, MENTOR_REPORT, Severity, TESTING_ENDED, TESTING_STARTED},
    sending::{Notice, Ways, send_or_log},
};

pub struct NewTrial<'a> {
    /// Their line in the staff or their Discord account.
    pub member: &'a str,
    /// The tutor, named the same way; someone who isn't in the staff is left out.
    pub mentor: Option<&'a str>,
    pub days: i32,
    pub target_grade: Option<&'a str>,
    /// A pole of the server.
    pub pole_id: Option<&'a str>,
    /// The modules of the dashboard they get once they pass.
    pub unlocks: Option<Vec<String>>,
    /// Refuses who already has a trial going on.
    pub is_only_one: bool,
}

impl NewTrial<'_> {
    pub const USUAL_DAYS: i32 = 14;
}

type Person = Option<staff_member::Model>;

/// Starts a trial, kept under the server itself even in a network, and tells the newcomer and their tutor.
pub async fn open_trial(team: &Team, new: NewTrial<'_>) -> Result<testing_period::Model, Failure> {
    let db = team.db();
    let data_id = team.data_id.as_str();
    let line = line_named(db, data_id, new.member).await?;
    let line = line.ok_or_else(|| stopped("api.staff_trial_member_not_found"))?;
    let mentor = match new.mentor {
        Some(mentor) => line_named(db, data_id, mentor).await?,
        None => None,
    };
    let transaction = db.begin().await?;
    if new.is_only_one {
        // Two requests at once wait for each other on the line of the newcomer.
        staff_member::Entity::find_by_id(line.as_str())
            .lock(sea_query::LockType::NoKeyUpdate)
            .one(&transaction)
            .await?;
        let ongoing = search!(testing_period::Entity =>
            GuildId eq team.guild_id.as_str(),
            StaffUserId eq line.as_str(),
            Status eq TestingPeriodStatus::Ongoing)
        .into_select()
        .one(&transaction)
        .await?;
        if ongoing.is_some() {
            let why = t("api.tutoring_already_ongoing");
            return Err(Failure::refused(StatusCode::CONFLICT, &why));
        }
    }
    let period = testing_period::ActiveModel {
        guild_id: Set(team.guild_id.clone()),
        staff_user_id: Set(line),
        mentor_id: Set(mentor),
        planned_duration_days: Set(new.days),
        target_grade: Set(new.target_grade.map(str::to_string)),
        hierarchy_id: Set(new.pole_id.map(str::to_string)),
        unlock_feature_keys: new.unlocks.map_or(NotSet, |keys| Set(Some(keys))),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    if let Err(error) = tell_start(team, &period).await {
        tracing::warn!(%error, "début d'essai non annoncé");
    }
    Ok(period)
}

async fn person(team: &Team, line: Option<&str>) -> Result<Person, DbErr> {
    match line {
        Some(line) => staff_member::Entity::find_by_id(line).one(team.db()).await,
        None => Ok(None),
    }
}

async fn tell_start(team: &Team, period: &testing_period::Model) -> Result<(), DbErr> {
    let (newcomer, mentor) = tokio::try_join!(
        person(team, Some(&period.staff_user_id)),
        person(team, period.mentor_id.as_deref()),
    )?;
    let lang = language::chosen(team.db(), &team.guild_id).await;
    let target = period.target_grade.as_deref();
    if let Some(newcomer) = &newcomer {
        let staff = lang.get("bot.y4_staffMgmt_staff_word");
        let grade = target.filter(|grade| !grade.is_empty()).unwrap_or(&staff);
        let title = lang.get("bot.y4_staffMgmt_test_title");
        let message = lang.get("bot.y4_staffMgmt_test_msg");
        let message = message.replace("{grade}", grade);
        let text = (&*title, message.as_str());
        let who = &newcomer.user_id;
        tell(
            team,
            who,
            &TESTING_STARTED,
            text,
            Severity::Info,
            &period.id,
        )
        .await;
    }
    if let Some(mentor) = &mentor {
        let someone = lang.get("bot.y4_staffMgmt_new_staff");
        let name = newcomer
            .as_ref()
            .and_then(|newcomer| newcomer.username.as_deref())
            .filter(|name| !name.is_empty())
            .unwrap_or(&someone);
        let title = lang.get("bot.y4_staffMgmt_mentor_title");
        let message = lang.get("bot.y4_staffMgmt_mentor_msg");
        let message = message.replace("{name}", name);
        let text = (&*title, message.as_str());
        let who = &mentor.user_id;
        tell(
            team,
            who,
            &MENTOR_ASSIGNED,
            text,
            Severity::Info,
            &period.id,
        )
        .await;
    }
    Ok(())
}

async fn tell(
    team: &Team,
    user_id: &str,
    kind: &'static Kind,
    (title, message): (&str, &str),
    severity: Severity,
    period_id: &str,
) {
    let link = format!("/tutoring/{period_id}");
    let notice = Notice {
        guild_id: &team.guild_id,
        user_id,
        kind,
        title,
        message,
        severity,
        link: Some(&link),
        actor_id: None,
        data: None,
    };
    send_or_log(team.db(), notice, Ways::default()).await;
}

/// The trial `period_id` of the server and who it is about.
async fn trial_of(
    team: &Team,
    period_id: &str,
) -> Result<Option<(testing_period::Model, Person)>, DbErr> {
    let period = search!(testing_period::Entity =>
        Id eq period_id, GuildId eq team.guild_id.as_str())
    .first(team.db())
    .await?;
    let Some(period) = period else {
        return Ok(None);
    };
    let newcomer = person(team, Some(&period.staff_user_id)).await?;
    Ok(Some((period, newcomer)))
}

/// Writes what the member of the staff `author` thinks of a trial, and tells the
/// newcomer. The next report is awaited from this one on.
pub async fn report_on_trial(
    team: &Team,
    period_id: &str,
    author: &str,
    kind: MentorReportType,
    content: &str,
) -> Result<mentor_report::Model, Failure> {
    let db = team.db();
    let found = trial_of(team, period_id).await?;
    let (period, newcomer) = found.ok_or_else(|| stopped("api.staff_trial_not_found"))?;
    let author = line_named(db, &team.data_id, author).await?;
    let author = author.ok_or_else(|| stopped("api.staff_report_author_not_found"))?;
    let severity = match kind {
        MentorReportType::Positive => Severity::Success,
        MentorReportType::Negative => Severity::Error,
        MentorReportType::Neutral => Severity::Info,
    };

    let transaction = db.begin().await?;
    let report = mentor_report::ActiveModel {
        period_id: Set(period.id.clone()),
        author_id: Set(author),
        kind: Set(kind),
        content: Set(content.to_string()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    let reported = testing_period::ActiveModel {
        id: Set(period.id.clone()),
        last_report_at: Set(Some(report.created_at)),
        ..Default::default()
    };
    reported.update(&transaction).await?;
    transaction.commit().await?;

    if let Some(newcomer) = newcomer {
        let lang = language::chosen(db, &team.guild_id).await;
        let title = lang.get("bot.y4_staffMgmt_report_title");
        let message = lang.get("bot.y4_staffMgmt_report_msg");
        let text = (&*title, &*message);
        let who = &newcomer.user_id;
        tell(team, who, &MENTOR_REPORT, text, severity, &period.id).await;
    }
    Ok(report)
}

/// Ends a trial and tells the newcomer, who takes the grade it was for when they
/// passed it. `notes` left out stay as they are.
pub async fn end_trial(
    team: &Team,
    period_id: &str,
    has_passed: bool,
    notes: Option<&str>,
) -> Result<testing_period::Model, Failure> {
    let (period, newcomer) = trial_of(team, period_id).await?.ok_or_else(gone)?;
    let status = if has_passed {
        TestingPeriodStatus::Passed
    } else {
        TestingPeriodStatus::Failed
    };
    let ended = testing_period::ActiveModel {
        status: Set(status),
        end_date: Set(Some(now())),
        notes: set_if_present(notes.map(|notes| Some(notes.to_string()))),
        updated_at: Set(now()),
        ..Default::default()
    };
    // Of two decisions taken at once, only the first one counts.
    let ended = testing_period::Entity::update_many()
        .set(ended)
        .filter(testing_period::Column::Id.eq(period.id))
        .filter(testing_period::Column::Status.eq(period.status))
        .exec_with_returning(team.db())
        .await?;
    let Some(period) = ended.into_iter().next() else {
        let why = t("api.tutoring_already_ended");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    let Some(newcomer) = newcomer else {
        return Ok(period);
    };

    // The role of those on trial follows the grade: it leaves with the former one.
    let target = period.target_grade.as_deref();
    if has_passed
        && let Some(target) = target.filter(|grade| !grade.is_empty() && *grade != newcomer.grade)
        && let Err(error) = change_grade(team, &newcomer.user_id, target).await
    {
        // The trial is over all the same.
        if let Failure::Db(error) = error {
            tracing::error!(%error, "grade visé non donné après l'essai");
        }
    }
    let lang = language::chosen(team.db(), &team.guild_id).await;
    let (key, severity) = if has_passed {
        ("pass", Severity::Success)
    } else {
        ("fail", Severity::Warning)
    };
    let title = lang.get(&format!("bot.y4_staffMgmt_end_{key}_title"));
    let message = lang.get(&format!("bot.y4_staffMgmt_end_{key}_msg"));
    let text = (&*title, &*message);
    let who = &newcomer.user_id;
    tell(team, who, &TESTING_ENDED, text, severity, &period.id).await;
    Ok(period)
}
