//! How old an account must be to join.
use runique::{
    chrono::{Months, TimeDelta},
    prelude::*,
    translation::Lang,
};

use entities_protection::raid_protection_config::Model;
use guild_moderation::bot_texts::said;

#[derive(Clone, Copy)]
pub(super) enum Minimum {
    Days(u32),
    Months(u32),
}

impl Minimum {
    /// `None` for a server that asks for none.
    pub(super) fn of(settings: &Model) -> Option<Self> {
        let count = u32::try_from(settings.account_age_min_value).ok()?;
        if !settings.account_age_guard_enabled || count == 0 {
            return None;
        }
        Some(if settings.account_age_min_unit == "MONTHS" {
            Self::Months(count)
        } else {
            Self::Days(count)
        })
    }

    /// The latest an account old enough at `date` was made. A month before the 31st of
    /// March is the last day of February.
    pub(super) fn before(self, date: NaiveDateTime) -> Option<NaiveDateTime> {
        match self {
            Self::Days(count) => date.checked_sub_signed(TimeDelta::days(count.into())),
            Self::Months(count) => date.checked_sub_months(Months::new(count)),
        }
    }

    /// When an account made at `date` is old enough.
    pub(super) fn after(self, date: NaiveDateTime) -> Option<NaiveDateTime> {
        match self {
            Self::Days(count) => date.checked_add_signed(TimeDelta::days(count.into())),
            Self::Months(count) => date.checked_add_months(Months::new(count)),
        }
    }

    pub(super) fn said(self, lang: Lang) -> String {
        match self {
            Self::Days(count) => days(count.into(), lang),
            Self::Months(count) => {
                let count = count.to_string();
                said(
                    lang,
                    "y5_accountAgeGuardService_months",
                    &[("count", &count)],
                )
            }
        }
    }
}

pub(super) fn days(count: i64, lang: Lang) -> String {
    let key = if count > 1 {
        "y5_accountAgeGuardService_day_many"
    } else {
        "y5_accountAgeGuardService_day_one"
    };
    said(lang, key, &[("count", &count.to_string())])
}
