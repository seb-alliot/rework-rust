//! `/staff/members`: the whole staff, each with their active warnings,
//! their blacklist, their ongoing trial periods and their grade in each pole.
//!
//! The pages of the absences and of the planning only ask whether someone is
//! blacklisted or on trial: without the section, that much stays and the
//! reason goes.
//!
//! Adding someone, changing their grade and suspending them stay with the bot:
//! they give and take Discord roles.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::member_sheet::ShownWarning;
use crate::{
    DIRECTORY, enter,
    organisation::{
        grades_from_discord,
        poles::{PlaceInPole, ShownPole},
    },
    record_write, refused,
};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::{
    staff_blacklist as blacklist, staff_hierarchy as pole, staff_member,
    staff_member_hierarchy_grade as pole_grade, staff_warning as warning, testing_period as period,
    testing_period::TestingPeriodStatus,
};
use guild_core::{
    access::InGuild, features::sections::Sections, network::data_server, staff_rows::StaffMember,
};
use guild_tutoring::{by_owner, trial_periods::ShownPeriod};

const DISCIPLINE: &str = "discipline";
const TUTORING: &str = "tutoring";

#[derive(Serialize)]
pub struct MembersAnswer<'a> {
    pub members: Vec<MemberInFull<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberInFull<'a> {
    #[serde(flatten)]
    member: StaffMember<'a>,
    warnings: Vec<ShownWarning<'a>>,
    blacklist_entries: Vec<Value>,
    testing_periods: Vec<Value>,
    hierarchy_grades: Vec<GradeOfMember<'a>>,
}

#[derive(Serialize)]
struct GradeOfMember<'a> {
    #[serde(flatten)]
    place: PlaceInPole<'a>,
    hierarchy: Option<ShownPole<'a>>,
}

/// What is told of each member, by their line in the staff.
type ToldOf = HashMap<String, Vec<Value>>;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let open = Sections::of(db, &member, DIRECTORY).await?;
    let sees = |section: &str| member.access.can_manage_settings() || open.rights(section).can_view;
    let (sees_discipline, sees_tutoring) = (sees(DISCIPLINE), sees(TUTORING));
    let data_id = data_server(db, &member.guild_id).await;
    grades_from_discord::follow(&engine, &member.guild_id, &data_id).await;

    let staff = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(staff_member::Column::Grade)
        .order_by_asc(staff_member::Column::CreatedAt)
        .all(db)
        .await?;
    if staff.is_empty() {
        return Ok(Json(json!({ "members": [] })).into_response());
    }
    let lines: Vec<&str> = staff.iter().map(|member| member.id.as_str()).collect();
    let warnings = async {
        if !sees_discipline {
            return Ok(Vec::new());
        }
        warning::Entity::find()
            .filter(warning::Column::StaffUserId.is_in(lines.iter().copied()))
            .filter(warning::Column::IsActive.eq(true))
            .all(db)
            .await
    };
    let blacklisted = blacklist_entries(db, &lines, sees_discipline);
    let periods = ongoing_periods(db, &lines, sees_tutoring);
    let grades = pole_grade::Entity::find()
        .filter(pole_grade::Column::StaffMemberId.is_in(lines.iter().copied()))
        .order_by_asc(pole_grade::Column::CreatedAt)
        .all(db);
    let (warnings, mut blacklisted, mut periods, grades) =
        tokio::try_join!(warnings, blacklisted, periods, grades)?;

    // Each pole is read once, however many members it has.
    let pole_ids: HashSet<&str> = grades
        .iter()
        .map(|grade| grade.hierarchy_id.as_str())
        .collect();
    let known_poles = if pole_ids.is_empty() {
        Vec::new()
    } else {
        pole::Entity::find()
            .filter(pole::Column::Id.is_in(pole_ids))
            .all(db)
            .await?
    };
    let known_poles: HashMap<&str, _> = known_poles
        .iter()
        .map(|pole| (pole.id.as_str(), ShownPole::from(pole)))
        .collect();

    let mut warnings = by_owner(&warnings, |warning| &warning.staff_user_id);
    let mut grades = by_owner(&grades, |grade| &grade.staff_member_id);
    let members = staff
        .iter()
        .map(|member| {
            let line = member.id.as_str();
            let warnings = warnings.remove(line).unwrap_or_default();
            let grades = grades.remove(line).unwrap_or_default();
            MemberInFull {
                member: member.into(),
                warnings: warnings.into_iter().map(ShownWarning::from).collect(),
                blacklist_entries: blacklisted.remove(line).unwrap_or_default(),
                testing_periods: periods.remove(line).unwrap_or_default(),
                hierarchy_grades: grades
                    .into_iter()
                    .map(|grade| GradeOfMember {
                        place: grade.into(),
                        hierarchy: known_poles.get(grade.hierarchy_id.as_str()).copied(),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Json(MembersAnswer { members }).into_response())
}

fn told_of(rows: impl Iterator<Item = (String, Value)>) -> ToldOf {
    let mut told = ToldOf::new();
    for (line, shown) in rows {
        told.entry(line).or_default().push(shown);
    }
    told
}

/// The active entries of the blacklist about `lines`. Not `in_full`, only what tells that there is one is read.
async fn blacklist_entries(db: &ADb, lines: &[&str], in_full: bool) -> Result<ToldOf, DbErr> {
    use blacklist::{Column, Entity};
    let entries = Entity::find()
        .filter(Column::StaffUserId.is_in(lines.iter().copied()))
        .filter(Column::IsActive.eq(true));
    if in_full {
        let entries = entries.all(db).await?;
        return Ok(told_of(entries.iter().map(|entry| {
            let shown = json!(BlacklistEntry::from(entry));
            (entry.staff_user_id.clone(), shown)
        })));
    }
    let entries = entries
        .select_only()
        .columns([Column::StaffUserId, Column::Id, Column::IsActive])
        .into_tuple::<(String, String, bool)>()
        .all(db)
        .await?;
    Ok(told_of(entries.into_iter().map(|(line, id, is_active)| {
        (line, json!({ "id": id, "isActive": is_active }))
    })))
}

/// The ongoing trial periods of `lines`, in the same way.
async fn ongoing_periods(db: &ADb, lines: &[&str], in_full: bool) -> Result<ToldOf, DbErr> {
    use period::{Column, Entity};
    let periods = Entity::find()
        .filter(Column::StaffUserId.is_in(lines.iter().copied()))
        .filter(Column::Status.eq(TestingPeriodStatus::Ongoing));
    if in_full {
        let periods = periods.all(db).await?;
        return Ok(told_of(periods.iter().map(|period| {
            let shown = json!(ShownPeriod::from(period));
            (period.staff_user_id.clone(), shown)
        })));
    }
    let periods = periods
        .select_only()
        .columns([Column::StaffUserId, Column::Id])
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    let status = TestingPeriodStatus::Ongoing.db_value();
    let periods = periods.into_iter();
    Ok(told_of(periods.map(|(line, id)| {
        (line, json!({ "id": id, "status": status }))
    })))
}

/// An entry of the blacklist.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BlacklistEntry<'a> {
    id: &'a str,
    guild_id: &'a str,
    staff_user_id: &'a str,
    issued_by_user_id: &'a str,
    reason: &'a str,
    start_date: IsoDate,
    end_date: Option<IsoDate>,
    is_active: bool,
    notes: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a blacklist::Model> for BlacklistEntry<'a> {
    fn from(entry: &'a blacklist::Model) -> Self {
        Self {
            id: &entry.id,
            guild_id: &entry.guild_id,
            staff_user_id: &entry.staff_user_id,
            issued_by_user_id: &entry.issued_by_user_id,
            reason: &entry.reason,
            start_date: IsoDate(entry.start_date),
            end_date: entry.end_date.map(IsoDate),
            is_active: entry.is_active,
            notes: entry.notes.as_deref(),
            created_at: IsoDate(entry.created_at),
            updated_at: IsoDate(entry.updated_at),
        }
    }
}

#[derive(Deserialize)]
pub struct AccountInPath {
    user_id: String,
}

#[derive(Serialize)]
pub struct MemberAnswer<'a> {
    pub member: StaffMember<'a>,
}

/// `POST /staff/members/{user_id}/tutor`: makes the member a tutor, or no
/// longer one.
pub async fn switch_tutor(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(AccountInPath { user_id }): Path<AccountInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let Some((line, is_tutor)) = staff_member::Entity::find()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::IsTutor])
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(staff_member::Column::UserId.eq(user_id.as_str()))
        .into_tuple::<(String, bool)>()
        .one(db)
        .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "api.staff_member_not_found"));
    };
    let staff = staff_member::ActiveModel {
        is_tutor: Set(!is_tutor),
        id: Set(line),
        ..Default::default()
    }
    .update(db)
    .await?;

    let (action, state) = if staff.is_tutor {
        ("Activation tuteur", "ON")
    } else {
        ("Désactivation tuteur", "OFF")
    };
    let details = format!("Statut tuteur modifié pour {user_id}: {state}");
    record_write(&engine, &member, action, &details).await;
    Ok(Json(MemberAnswer {
        member: (&staff).into(),
    })
    .into_response())
}
