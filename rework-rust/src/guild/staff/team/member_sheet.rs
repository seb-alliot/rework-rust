//! `GET /staff/members/{user_id}`: the sheet of one member of the staff: their
//! line, their active warnings, their last days of activity and their trial
//! periods.
//!
//! Everyone reads their own sheet whole. A colleague's needs the directory,
//! and shows the warnings and the trial periods only to who may see those
//! sections.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{DIRECTORY, line_named, section_closed};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_team::{
    mentor_report as report, staff_activity as activity, staff_member, staff_warning as warning,
    testing_period as period,
};
use guild_core::{
    access::InGuild, features::sections::Sections, network::data_server, staff_rows as rows,
    staff_rows::staff_by_id,
};
use guild_tutoring::trial_periods::{shown_period, shown_report};

const DISCIPLINE: &str = "discipline";
const TUTORING: &str = "tutoring";
/// The days of activity the sheet shows and counts.
const DAYS_SHOWN: u64 = 30;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberSheetAnswer<'a> {
    pub member: Option<Value>,
    pub warnings: Vec<Value>,
    pub activities: Vec<ShownDay<'a>>,
    pub testing_periods: Vec<Value>,
    pub stats: MemberSheetStats,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberSheetStats {
    pub total_messages: i64,
    pub total_voice_minutes: i64,
    pub active_warnings: usize,
}

/// `GET /staff/members/{user_id}`; `user_id` is a Discord account or the
/// identifier of a line of the staff. Someone who isn't in the staff gets an
/// empty sheet, not a 404.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let open = Sections::of(db, &member, DIRECTORY).await?;
    let sees_all = user_id == member.session.user_id || member.access.can_manage_settings();
    let sees = |section: &str| sees_all || open.rights(section).can_view;
    if !sees(DIRECTORY) {
        return Err(section_closed());
    }

    let data_id = data_server(db, &member.guild_id).await;
    let Some(line) = line_named(db, &data_id, &user_id).await? else {
        return Ok(Json(json!({
            "member": null,
            "warnings": [],
            "activities": [],
            "testingPeriods": [],
            "stats": { "totalMessages": 0, "totalVoiceMinutes": 0, "activeWarnings": 0 },
        }))
        .into_response());
    };
    let line = line.as_str();
    let (staff, warnings, activities, periods) = tokio::try_join!(
        staff_member::Entity::find_by_id(line).one(db),
        warning::Entity::find()
            .filter(warning::Column::GuildId.eq(data_id.as_str()))
            .filter(warning::Column::StaffUserId.eq(line))
            .filter(warning::Column::IsActive.eq(true))
            .all(db),
        activity::Entity::find()
            .filter(activity::Column::GuildId.eq(data_id.as_str()))
            .filter(activity::Column::StaffUserId.eq(line))
            .order_by_desc(activity::Column::ActivityDate)
            .limit(DAYS_SHOWN)
            .all(db),
        // The periods stay with their own server, even inside a network.
        period::Entity::find()
            .filter(period::Column::GuildId.eq(member.guild_id.as_str()))
            .filter(period::Column::StaffUserId.eq(line))
            .all(db),
    )?;
    let reports = if periods.is_empty() {
        Vec::new()
    } else {
        report::Entity::find()
            .filter(report::Column::PeriodId.is_in(periods.iter().map(|period| period.id.as_str())))
            .all(db)
            .await?
    };
    // Gathered before the query: a closure kept across an `.await` is not
    // general enough for the handler.
    let people: Vec<&str> = periods
        .iter()
        .flat_map(|period| {
            [
                Some(period.staff_user_id.as_str()),
                period.mentor_id.as_deref(),
            ]
        })
        .flatten()
        .chain(reports.iter().map(|report| report.author_id.as_str()))
        .collect();
    let people = staff_by_id(db, people.into_iter()).await?;

    let total_messages: i64 = activities
        .iter()
        .map(|day| i64::from(day.message_count))
        .sum();
    let total_voice_minutes: i64 = activities
        .iter()
        .map(|day| i64::from(day.voice_minutes))
        .sum();
    let active_warnings = if sees(DISCIPLINE) { warnings.len() } else { 0 };
    let warnings: Vec<_> = warnings
        .iter()
        .filter(|_| sees(DISCIPLINE))
        .map(shown_warning)
        .collect();
    let activities: Vec<_> = activities.iter().map(shown_day).collect();
    let periods: Vec<Value> = periods
        .iter()
        .filter(|_| sees(TUTORING))
        .map(|period| {
            let reports: Vec<Value> = reports
                .iter()
                .filter(|report| report.period_id == period.id)
                .map(|report| {
                    let mut shown = shown_report(report);
                    shown["author"] = people.get(&report.author_id).map(rows::staff_member).into();
                    shown
                })
                .collect();
            let mentor = period.mentor_id.as_ref().and_then(|id| people.get(id));
            let mut shown = shown_period(period);
            shown["reports"] = reports.into();
            shown["mentor"] = mentor.map(rows::staff_member).into();
            shown["staffMember"] = people
                .get(&period.staff_user_id)
                .map(rows::staff_member)
                .into();
            shown
        })
        .collect();

    Ok(Json(MemberSheetAnswer {
        member: staff.as_ref().map(rows::staff_member),
        warnings,
        activities,
        testing_periods: periods,
        stats: MemberSheetStats {
            total_messages,
            total_voice_minutes,
            active_warnings,
        },
    })
    .into_response())
}

pub(crate) fn shown_warning(warning: &warning::Model) -> Value {
    json!({
        "id": warning.id,
        "guildId": warning.guild_id,
        "staffUserId": warning.staff_user_id,
        "issuedByUserId": warning.issued_by_user_id,
        "reason": warning.reason,
        "type": warning.kind,
        "expiresAt": warning.expires_at.as_ref().map(iso_date),
        "isActive": warning.is_active,
        "notes": warning.notes,
        "createdAt": iso_date(&warning.created_at),
        "updatedAt": iso_date(&warning.updated_at),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDay<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub staff_user_id: &'a str,
    pub activity_date: String,
    pub message_count: i32,
    pub voice_minutes: i32,
    pub created_at: String,
    pub updated_at: String,
}

fn shown_day(day: &activity::Model) -> ShownDay<'_> {
    ShownDay {
        id: &day.id,
        guild_id: &day.guild_id,
        staff_user_id: &day.staff_user_id,
        activity_date: iso_date(&day.activity_date),
        message_count: day.message_count,
        voice_minutes: day.voice_minutes,
        created_at: iso_date(&day.created_at),
        updated_at: iso_date(&day.updated_at),
    }
}
