//! `POST /meetings/{meeting_id}/rsvp`: whether a member of the staff comes, as the buttons
//! of the announcement do. Who is away already is excused by itself.
// Bot: staffLeadershipService.ts, `checkInMeeting` and `syncMeetingPresencesWithAbsences`.

use runique::{
    prelude::*,
    sea_orm::{Condition, TransactionTrait},
};
use sea_query::OnConflict;

use super::{USUAL_LENGTH, announcement::show_again, not_found, own_meeting, tell_plannings};
use crate::agenda::meetings::MEETINGS;
use base_database::db::now;
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use base_writing::sent_values::{cut_text, text};
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_meeting as meeting,
    staff_meeting_presence as presence, staff_meeting_presence::PresenceStatus, staff_member,
};
use guild_core::{access::Own, features::sections::Sections, network::data_server_of};

/// The kind of the absence written for who doesn't come: the bot finds it by this name.
const ABSENT: &str = "Réunion (Absent)";
const LONGEST_NOTE: usize = 500;

#[derive(Deserialize)]
pub struct MeetingInPath {
    pub meeting_id: String,
}

/// `{ status, note? }`: the member's own answer.
pub async fn answer(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MeetingInPath { meeting_id }): Path<MeetingInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, MEETINGS).await?;
    let wrong = |key: &str| Failure::wrong(key);
    let status: PresenceStatus = text(sent.get("status"))
        .parse()
        .map_err(|_| wrong("api.meeting_answer_invalid"))?;
    let note = cut_text(text(sent.get("note")).trim(), LONGEST_NOTE);
    if status == PresenceStatus::Excused && note.is_empty() {
        return Err(wrong("api.meeting_excuse_missing"));
    }
    let asked = own_meeting(db, &member.guild_id, &meeting_id)
        .await?
        .ok_or_else(not_found)?;
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let line = search!(staff_member::Entity =>
        GuildId eq staff_data_id, UserId eq member.session.user_id.as_str(),
        asc CreatedAt)
    .into_select()
    .select_only()
    .column(staff_member::Column::Id)
    .into_tuple::<String>()
    .one(db)
    .await?
    .ok_or_else(|| Failure::because(StatusCode::FORBIDDEN, "api.absence_not_in_staff"))?;

    give(db, &member.guild_id, &asked, &line, status, note).await?;
    Ok(done())
}

/// Keeps the answer of the staff's line `line`, and shows it where the meeting is
/// announced.
pub async fn give(
    db: &ADb,
    guild_id: &str,
    asked: &meeting::Model,
    line: &str,
    status: PresenceStatus,
    note: &str,
) -> Result<(), DbErr> {
    write_answer(db, asked, line, status, note).await?;
    show_again(db, guild_id, asked).await;
    tell_plannings(guild_id);
    Ok(())
}

/// Keeps the answer of the staff's line `line`; who doesn't come is away for the time of
/// the meeting.
async fn write_answer(
    db: &ADb,
    asked: &meeting::Model,
    line: &str,
    status: PresenceStatus,
    note: &str,
) -> Result<(), DbErr> {
    let is_absent = status == PresenceStatus::Absent;
    let mut changed = vec![
        presence::Column::Status,
        presence::Column::CheckInAt,
        presence::Column::UpdatedAt,
    ];
    let note = Some(note).filter(|note| !note.is_empty());
    // Without a new reason, the one given before stays.
    changed.extend(note.map(|_| presence::Column::Note));

    let transaction = db.begin().await?;
    // The line written keeps a second click waiting: one absence is enough.
    presence::Entity::insert(presence::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        meeting_id: Set(asked.id.clone()),
        staff_user_id: Set(line.to_string()),
        check_in_at: Set((status == PresenceStatus::Present).then(now)),
        status: Set(status),
        note: Set(note.map(str::to_string)),
        created_at: Set(now()),
        updated_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([presence::Column::MeetingId, presence::Column::StaffUserId])
            .update_columns(changed)
            .to_owned(),
    )
    .exec_without_returning(&transaction)
    .await?;

    let reason = format!("Absent à la réunion : {}", asked.title);
    let written = search!(absence::Entity => StaffUserId eq line, Kind eq ABSENT);
    if is_absent {
        let known = written
            .filter(absence::Column::StartDate.eq(asked.scheduled_at))
            .into_select()
            .one(&transaction)
            .await?;
        if known.is_none() {
            absence::ActiveModel {
                guild_id: Set(asked.guild_id.clone()),
                staff_user_id: Set(line.to_string()),
                kind: Set(ABSENT.to_string()),
                start_date: Set(asked.scheduled_at),
                end_date: Set(Some(asked.scheduled_at + USUAL_LENGTH)),
                reason: Set(reason),
                status: Set(AbsenceStatus::Acknowledged),
                ..Default::default()
            }
            .insert(&transaction)
            .await?;
        }
    } else {
        absence::Entity::delete_many()
            .filter(absence::Column::StaffUserId.eq(line))
            .filter(absence::Column::Kind.eq(ABSENT))
            .filter(absence::Column::Reason.eq(reason))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await
}

/// What becomes of an answer already given by who is away.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Given {
    Stays,
    IsReplaced,
}

/// Excuses again who is away at the time of the meeting, whatever they answered.
pub async fn excuse_again(db: &ADb, guild_id: &str, planned: &meeting::Model) -> Result<(), DbErr> {
    excuse_absent(db, planned, Given::IsReplaced).await?;
    show_again(db, guild_id, planned).await;
    tell_plannings(guild_id);
    Ok(())
}

/// Excuses from a meeting who is away at that time.
pub(super) async fn excuse_absent(
    db: &ADb,
    planned: &meeting::Model,
    given: Given,
) -> Result<(), DbErr> {
    let accepted = [AbsenceStatus::Approved, AbsenceStatus::Acknowledged];
    let lasts = Condition::any()
        .add(absence::Column::EndDate.gte(planned.scheduled_at))
        .add(absence::Column::IsIndefinite.eq(true));
    let away = search!(absence::Entity =>
        GuildId eq planned.guild_id.as_str(), Status in (accepted),
        StartDate lte planned.scheduled_at, asc StartDate)
    .filter(lasts)
    .all(db)
    .await?;
    // Of two absences at the same time, the last one says why.
    let reasons: HashMap<&str, &absence::Model> = away
        .iter()
        .map(|absence| (absence.staff_user_id.as_str(), absence))
        .collect();
    let excused = reasons.into_iter().map(|(line, absence)| {
        let note = format!(
            "Absence automatique (Staff Panel): {} - {}",
            absence.kind, absence.reason
        );
        presence::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            meeting_id: Set(planned.id.clone()),
            staff_user_id: Set(line.to_string()),
            status: Set(PresenceStatus::Excused),
            check_in_at: Set(None),
            note: Set(Some(note)),
            created_at: Set(now()),
            updated_at: Set(now()),
        }
    });
    let excused: Vec<presence::ActiveModel> = excused.collect();
    if excused.is_empty() {
        return Ok(());
    }
    let mut known =
        OnConflict::columns([presence::Column::MeetingId, presence::Column::StaffUserId]);
    match given {
        Given::Stays => known.do_nothing(),
        Given::IsReplaced => known.update_columns([
            presence::Column::Status,
            presence::Column::Note,
            presence::Column::UpdatedAt,
        ]),
    };
    presence::Entity::insert_many(excused)
        .on_conflict(known)
        .exec_without_returning(db)
        .await?;
    Ok(())
}
