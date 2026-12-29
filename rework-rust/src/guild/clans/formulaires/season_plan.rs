//! `POST /dashboard/{guild_id}/clans/seasons`: when the season starts and ends. By hand:
//! each instant is written as a day, a time and the zone of the browser, none of which
//! is a column. `guild::clans::settings::save_settings` saves both.
use runique::chrono::NaiveTime;
use runique::prelude::*;

use form_shared::settings_parts::field_text;

/// When the season starts and ends, on the clock of `timezone`.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SeasonPlan {
    pub form: Forms,
}

impl SeasonPlan {
    pub const NAME: &'static str = "clan_planning";

    pub fn starts_at(&self) -> Option<NaiveDateTime> {
        self.moment("startDate", "startTime")
    }

    pub fn ends_at(&self) -> Option<NaiveDateTime> {
        self.moment("endDate", "endTime")
    }

    /// The zone of the browser; empty without script.
    pub fn zone(&self) -> &str {
        field_text(&self.form, "timezone")
    }

    /// Midnight when only the day is written.
    fn moment(&self, day: &str, time: &str) -> Option<NaiveDateTime> {
        let day = NaiveDate::parse_from_str(field_text(&self.form, day), "%Y-%m-%d").ok()?;
        let time = match field_text(&self.form, time) {
            "" => NaiveTime::MIN,
            // Browsers may add the seconds.
            time => NaiveTime::parse_from_str(time.get(..5)?, "%H:%M").ok()?,
        };
        Some(day.and_time(time))
    }
}

impl FormAccess for SeasonPlan {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["startDate", "startTime", "endDate", "endTime", "timezone"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for SeasonPlan {}
