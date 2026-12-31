//! The file of a member of the staff, as the reader sees it.
use runique::prelude::*;

use super::{Visibility, figures::totals, public_profile::PublicProfile, rows::Rows};
use crate::team::{
    manager_notes::ManagerNote,
    member_sheet::{ShownDay, ShownWarning},
    members::BlacklistEntry,
};
use base_database::db::now;
use base_writing::format::IsoDate;
use entities_team::{api_key, testing_period::TestingPeriodStatus};
use guild_core::{
    journal::Written,
    staff_rows::{Absence, StaffMember},
    user::public_profile::roles::NamedRole,
};
use guild_tutoring::trial_periods::{PeriodInFull, periods_in_full};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProfileAnswer<'a> {
    staff_member: StaffMember<'a>,
    public_profile: Option<PublicProfile<'a>>,
    api_keys: Vec<OwnKey<'a>>,
    active_blacklist: Option<BlacklistEntry<'a>>,
    blacklist_history: Vec<BlacklistEntry<'a>>,
    warnings: Vec<ShownWarning<'a>>,
    testing_periods: Vec<PeriodInFull<'a>>,
    activities: Vec<ShownDay<'a>>,
    absences: Vec<Absence<'a>>,
    notes_written: Vec<ManagerNote<'a>>,
    notes_about: Vec<ManagerNote<'a>>,
    grade_history: &'a [Written],
    stats: Stats,
    is_blacklisted: bool,
    blacklist_reason: Option<&'a str>,
    blacklist_end_date: Option<IsoDate>,
    visibility: Visibility,
}

/// A key, by the ends the member recognises it by.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OwnKey<'a> {
    id: &'a str,
    display_key: &'a str,
    name: &'a str,
    permissions: &'a [String],
    last_used_at: Option<IsoDate>,
}

impl<'a> From<&'a api_key::Model> for OwnKey<'a> {
    fn from(key: &'a api_key::Model) -> Self {
        Self {
            id: &key.id,
            display_key: &key.display_key,
            name: &key.name,
            permissions: key.permissions.as_deref().unwrap_or_default(),
            last_used_at: key.last_used_at.map(IsoDate),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    total_messages: i64,
    total_voice_minutes: i64,
    active_warnings: usize,
    sanctions_issued: usize,
    tests_completed: usize,
}

impl Rows {
    /// The file without what `visibility` closes. `roles`: those of the member on the
    /// server.
    pub(super) fn shown<'a>(
        &'a self,
        roles: &'a [NamedRole],
        visibility: Visibility,
    ) -> ProfileAnswer<'a> {
        // The discipline is read whole, and nothing of it leaves when it is closed.
        let (warnings, blacklist) = if visibility.discipline {
            (self.warnings.as_slice(), self.blacklist.as_slice())
        } else {
            (&[][..], &[][..])
        };
        let now = now();
        let kept_out = blacklist
            .iter()
            .find(|entry| entry.is_active && entry.end_date.is_none_or(|end| end > now));
        let periods = if visibility.tutoring {
            periods_in_full(&self.periods, &self.reports, &self.people)
        } else {
            Vec::new()
        };
        let finished = self.periods.iter();
        let finished = finished.filter(|period| period.status != TestingPeriodStatus::Ongoing);
        let (total_messages, total_voice_minutes) = totals(&self.days);
        ProfileAnswer {
            staff_member: StaffMember::from(&self.staff),
            public_profile: self
                .public_profile
                .as_ref()
                .map(|profile| PublicProfile::of(profile, roles)),
            api_keys: self.keys.iter().map(OwnKey::from).collect(),
            active_blacklist: kept_out.map(BlacklistEntry::from),
            blacklist_history: blacklist.iter().map(BlacklistEntry::from).collect(),
            warnings: warnings.iter().map(ShownWarning::from).collect(),
            testing_periods: periods,
            activities: self.days.iter().map(ShownDay::from).collect(),
            absences: self.absences.iter().map(Absence::from).collect(),
            notes_written: self.notes_written.iter().map(ManagerNote::from).collect(),
            notes_about: self.notes_about.iter().map(ManagerNote::from).collect(),
            grade_history: &self.grade_history,
            stats: Stats {
                total_messages,
                total_voice_minutes,
                active_warnings: warnings.iter().filter(|one| one.is_active).count(),
                sanctions_issued: warnings.len() + blacklist.len(),
                tests_completed: finished.count(),
            },
            is_blacklisted: kept_out.is_some(),
            blacklist_reason: kept_out.map(|entry| entry.reason.as_str()),
            blacklist_end_date: kept_out.and_then(|entry| entry.end_date.map(IsoDate)),
            visibility,
        }
    }
}
