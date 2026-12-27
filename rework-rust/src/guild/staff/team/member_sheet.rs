//! `GET /staff/members/{user_id}`: the sheet of one member of the staff: their
//! line, their active warnings, their last days of activity and their trial
//! periods.
//!
//! Everyone reads their own sheet whole. A colleague's needs the directory,
//! and shows the warnings and the trial periods only to who may see those
//! sections.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{DIRECTORY, line_named, section_closed};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::{
    mentor_report as report, staff_activity as activity, staff_member, staff_warning as warning,
    testing_period as period,
};
use guild_core::{
    access::InGuild,
    features::sections::Sections,
    network::data_server,
    staff_rows::{StaffMember, staff_by_id},
};
use guild_tutoring::trial_periods::{PeriodInFull, people_of, periods_in_full};

const DISCIPLINE: &str = "discipline";
const TUTORING: &str = "tutoring";
/// The days of activity the sheet shows and counts.
const DAYS_SHOWN: u64 = 30;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberSheetAnswer<'a> {
    pub member: Option<StaffMember<'a>>,
    pub warnings: Vec<ShownWarning<'a>>,
    pub activities: Vec<ShownDay<'a>>,
    pub testing_periods: Vec<PeriodInFull<'a>>,
    pub stats: MemberSheetStats,
}

#[derive(Default, Serialize)]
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
        return Ok(Json(MemberSheetAnswer::default()).into_response());
    };
    let rows = Rows::of(
        db,
        &member,
        &data_id,
        &line,
        sees(DISCIPLINE),
        sees(TUTORING),
    )
    .await?;
    Ok(Json(rows.shown()).into_response())
}

/// What the sheet is made of.
struct Rows {
    staff: Option<staff_member::Model>,
    warnings: Vec<warning::Model>,
    activities: Vec<activity::Model>,
    periods: Vec<period::Model>,
    reports: Vec<report::Model>,
    people: HashMap<String, staff_member::Model>,
}

impl Rows {
    /// What the reader may not see isn't read either.
    async fn of(
        db: &ADb,
        member: &InGuild,
        data_id: &str,
        line: &str,
        sees_discipline: bool,
        sees_tutoring: bool,
    ) -> Result<Self, DbErr> {
        let warnings = async {
            if !sees_discipline {
                return Ok(Vec::new());
            }
            warning::Entity::find()
                .filter(warning::Column::GuildId.eq(data_id))
                .filter(warning::Column::StaffUserId.eq(line))
                .filter(warning::Column::IsActive.eq(true))
                .all(db)
                .await
        };
        // The periods stay with their own server, even inside a network.
        let periods = async {
            if !sees_tutoring {
                return Ok(Vec::new());
            }
            period::Entity::find()
                .filter(period::Column::GuildId.eq(member.guild_id.as_str()))
                .filter(period::Column::StaffUserId.eq(line))
                .all(db)
                .await
        };
        let (staff, warnings, activities, periods) = tokio::try_join!(
            staff_member::Entity::find_by_id(line).one(db),
            warnings,
            activity::Entity::find()
                .filter(activity::Column::GuildId.eq(data_id))
                .filter(activity::Column::StaffUserId.eq(line))
                .order_by_desc(activity::Column::ActivityDate)
                .limit(DAYS_SHOWN)
                .all(db),
            periods,
        )?;
        let reports = if periods.is_empty() {
            Vec::new()
        } else {
            let ids = periods.iter().map(|period| period.id.as_str());
            report::Entity::find()
                .filter(report::Column::PeriodId.is_in(ids))
                .all(db)
                .await?
        };
        let people = staff_by_id(db, people_of(&periods, &reports).into_iter()).await?;
        Ok(Self {
            staff,
            warnings,
            activities,
            periods,
            reports,
            people,
        })
    }

    fn shown(&self) -> MemberSheetAnswer<'_> {
        let sum = |count: fn(&activity::Model) -> i32| {
            self.activities
                .iter()
                .map(|day| i64::from(count(day)))
                .sum()
        };
        MemberSheetAnswer {
            member: self.staff.as_ref().map(StaffMember::from),
            warnings: self.warnings.iter().map(ShownWarning::from).collect(),
            activities: self.activities.iter().map(ShownDay::from).collect(),
            testing_periods: periods_in_full(&self.periods, &self.reports, &self.people),
            stats: MemberSheetStats {
                total_messages: sum(|day| day.message_count),
                total_voice_minutes: sum(|day| day.voice_minutes),
                active_warnings: self.warnings.len(),
            },
        }
    }
}

/// A warning given to a member of the staff.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownWarning<'a> {
    id: &'a str,
    guild_id: &'a str,
    staff_user_id: &'a str,
    issued_by_user_id: &'a str,
    reason: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
    expires_at: Option<IsoDate>,
    is_active: bool,
    notes: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a warning::Model> for ShownWarning<'a> {
    fn from(warning: &'a warning::Model) -> Self {
        Self {
            id: &warning.id,
            guild_id: &warning.guild_id,
            staff_user_id: &warning.staff_user_id,
            issued_by_user_id: &warning.issued_by_user_id,
            reason: &warning.reason,
            kind: &warning.kind,
            expires_at: warning.expires_at.map(IsoDate),
            is_active: warning.is_active,
            notes: warning.notes.as_deref(),
            created_at: IsoDate(warning.created_at),
            updated_at: IsoDate(warning.updated_at),
        }
    }
}

/// What a member did on a day.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDay<'a> {
    id: &'a str,
    guild_id: &'a str,
    staff_user_id: &'a str,
    activity_date: IsoDate,
    message_count: i32,
    voice_minutes: i32,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a activity::Model> for ShownDay<'a> {
    fn from(day: &'a activity::Model) -> Self {
        Self {
            id: &day.id,
            guild_id: &day.guild_id,
            staff_user_id: &day.staff_user_id,
            activity_date: IsoDate(day.activity_date),
            message_count: day.message_count,
            voice_minutes: day.voice_minutes,
            created_at: IsoDate(day.created_at),
            updated_at: IsoDate(day.updated_at),
        }
    }
}
