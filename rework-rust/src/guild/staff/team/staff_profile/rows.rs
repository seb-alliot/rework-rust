//! What the file of a member of the staff is read from.
use std::future::Future;

use runique::prelude::*;

use super::Visibility;
use entities_servers::member_profile as profile;
use entities_team::{
    api_key, mentor_report as report, staff_absence as absence, staff_activity as activity,
    staff_blacklist as blacklist, staff_manager_note as note, staff_member,
    staff_warning as warning, testing_period as period,
};
use guild_core::{
    journal::{self, Written},
    network::{data_server, data_server_of},
    staff_rows::staff_by_id,
};
use guild_staff_file::line_named;
use guild_tutoring::trial_periods::people_of;

const DAYS_SHOWN: u64 = 60;
const ABSENCES_SHOWN: u64 = 12;
const NOTES_SHOWN: u64 = 12;

/// What the file is made of.
pub(super) struct Rows {
    pub staff: staff_member::Model,
    pub public_profile: Option<profile::Model>,
    pub warnings: Vec<warning::Model>,
    pub blacklist: Vec<blacklist::Model>,
    pub periods: Vec<period::Model>,
    pub reports: Vec<report::Model>,
    pub people: HashMap<String, staff_member::Model>,
    pub days: Vec<activity::Model>,
    pub keys: Vec<api_key::Model>,
    pub absences: Vec<absence::Model>,
    pub notes_written: Vec<note::Model>,
    pub notes_about: Vec<note::Model>,
    pub grade_history: Vec<Written>,
}

/// The rows `asked`, or none of them when they aren't `shown`.
async fn if_shown<T>(
    shown: bool,
    asked: impl Future<Output = Result<Vec<T>, DbErr>>,
) -> Result<Vec<T>, DbErr> {
    if shown { asked.await } else { Ok(Vec::new()) }
}

impl Rows {
    /// `named` is a Discord account, or the identifier of a line of the staff; `None`
    /// when they aren't in it.
    pub async fn of(
        db: &ADb,
        guild_id: &str,
        named: &str,
        visibility: Visibility,
    ) -> Result<Option<Self>, DbErr> {
        let data_id = data_server(db, guild_id).await;
        let data_id = data_id.as_str();
        let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
        let staff_data_id = staff_data_id.as_str();
        let Some(line) = line_named(db, staff_data_id, named).await? else {
            return Ok(None);
        };
        let line = line.as_str();
        let Some(staff) = search!(staff_member::Entity => Id eq line)
            .first(db)
            .await?
        else {
            return Ok(None);
        };
        let account = staff.user_id.as_str();
        let of_the_staff = async {
            tokio::try_join!(
                search!(warning::Entity =>
                    GuildId eq staff_data_id, StaffUserId eq line, desc CreatedAt)
                .all(db),
                search!(blacklist::Entity =>
                    GuildId eq data_id, StaffUserId eq line, desc CreatedAt)
                .all(db),
                search!(activity::Entity =>
                    GuildId eq staff_data_id, StaffUserId eq line, desc ActivityDate)
                .limit(DAYS_SHOWN)
                .all(db),
                // The periods stay with their own server, even inside a network.
                search!(period::Entity =>
                    GuildId eq guild_id, StaffUserId eq line, desc CreatedAt)
                .all(db),
                search!(profile::Entity => GuildId eq data_id, UserId eq account).first(db),
            )
        };
        let keys = search!(api_key::Entity =>
            GuildId eq guild_id, CreatedByUserId eq line, IsActive eq true, desc CreatedAt);
        let absences =
            search!(absence::Entity => GuildId eq data_id, StaffUserId eq line, desc CreatedAt);
        let written =
            search!(note::Entity => GuildId eq data_id, AuthorUserId eq line, desc CreatedAt);
        let about =
            search!(note::Entity => GuildId eq data_id, StaffUserId eq line, desc CreatedAt);
        let of_some = async {
            tokio::try_join!(
                if_shown(visibility.api_keys, keys.all(db)),
                if_shown(visibility.absences, absences.limit(ABSENCES_SHOWN).all(db)),
                if_shown(visibility.manager_notes, written.limit(NOTES_SHOWN).all(db)),
                if_shown(visibility.manager_notes, about.limit(NOTES_SHOWN).all(db)),
                journal::grades_of(db, guild_id, account),
            )
        };
        let (of_the_staff, of_some) = tokio::try_join!(of_the_staff, of_some)?;
        let (warnings, blacklist, days, periods, public_profile) = of_the_staff;
        let (keys, absences, notes_written, notes_about, grade_history) = of_some;

        let shown: Vec<&str> = periods.iter().map(|period| period.id.as_str()).collect();
        let reports = search!(report::Entity => PeriodId in (shown), desc CreatedAt).all(db);
        let has_reports = visibility.tutoring && !shown.is_empty();
        let reports = if_shown(has_reports, reports).await?;
        let people = if visibility.tutoring {
            staff_by_id(db, people_of(&periods, &reports).into_iter()).await?
        } else {
            HashMap::new()
        };
        Ok(Some(Self {
            staff,
            public_profile,
            warnings,
            blacklist,
            periods,
            reports,
            people,
            days,
            keys,
            absences,
            notes_written,
            notes_about,
            grade_history,
        }))
    }
}
