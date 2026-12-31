//! `POST /dashboard/{guild_id}/daily-questions/series/new` and `…/{series_id}/save`: where
//! and when the questions of a series are posted, and what a right answer earns. Saved by
//! `guild_daily_questions::series_changes::save_sent`.
use std::ops::RangeInclusive;

use runique::{
    chrono::{NaiveDateTime, TimeDelta, TimeZone},
    chrono_tz::Tz,
    prelude::*,
    translation::t,
};

use base_writing::{format::iso_date, sent_values::length};
use entities_community_life::daily_question_series::{self, Column};
use form_shared::{
    leave_labels_to_page, refuse,
    sent_columns::as_typed,
    sent_in_camel_case,
    settings_parts::{field_text, toggle},
};

const NAMED: &str = "name";
const CHANNEL: &str = "channel_id";
const NEXT: &str = "next_run_at";
/// The zone the date is written in: that of the browser, once its script said so.
const ZONE: &str = "timezone";
const LONGEST_NAME: usize = 80;

/// The numbers of a series: their column, the name they are sent under, their limits.
pub(crate) const NUMBERS: [(Column, &str, RangeInclusive<i32>); 5] = [
    (Column::IntervalHours, "intervalHours", 1..=720),
    (Column::RevealAfterHours, "revealAfterHours", 1..=720),
    (Column::RewardCoins, "rewardCoins", 0..=100_000),
    (Column::RewardXp, "rewardXp", 0..=100_000),
    (Column::RewardClanPoints, "rewardClanPoints", 0..=100_000),
];
/// Their fields, in the same order.
const NUMBER_FIELDS: [&str; 5] = [
    "interval_hours",
    "reveal_after_hours",
    "reward_coins",
    "reward_xp",
    "reward_clan_points",
];

#[form(
    schema = daily_question_series,
    fields = [
        name, channel_id, next_run_at, interval_hours, reveal_after_hours, reward_coins,
        reward_xp, reward_clan_points, allow_member_submissions, enabled
    ]
)]
pub struct SeriesDetails;

impl SeriesDetails {
    pub const NAME: &'static str = "series";
    pub(crate) const NAME_INVALID: &'static str = "api.qotd_name_invalid";
    pub(crate) const DATE_INVALID: &'static str = "api.qotd_date_invalid";
    pub(crate) const OUT_OF_RANGE: &'static str = "api.qotd_out_of_range";

    /// The name kept for `sent`; `None` when it is empty or too long.
    pub(crate) fn kept_name(sent: &str) -> Option<String> {
        let name = sent.trim();
        (!name.is_empty() && length(name) <= LONGEST_NAME).then(|| name.to_string())
    }

    pub fn name(&self) -> String {
        self.cleaned(NAMED).unwrap_or_default()
    }

    pub fn channel_id(&self) -> String {
        self.cleaned(CHANNEL).unwrap_or_default()
    }

    /// The date written, in UTC. One that the change to summer time skips is that of an
    /// hour later.
    fn next_run(&self) -> Option<NaiveDateTime> {
        let written = self.cleaned::<NaiveDateTime>(NEXT)?;
        let zone: Tz = field_text(self.forms(), ZONE).parse().ok()?;
        let read = |written: NaiveDateTime| zone.from_local_datetime(&written).earliest();
        let at = read(written).or_else(|| read(written + TimeDelta::hours(1)))?;
        Some(at.naive_utc())
    }
}

#[async_trait]
impl RuniqueForm for SeriesDetails {
    fn customize(form: &mut Forms) {
        as_typed(form, &[NAMED]);
        form.field(&HiddenField::new(ZONE));
        let out_of_range = t(Self::OUT_OF_RANGE);
        for (name, (_, _, limits)) in NUMBER_FIELDS.iter().zip(NUMBERS) {
            let field = NumericField::integer(name)
                .min_i64(i64::from(*limits.start()), &out_of_range)
                .max_i64(i64::from(*limits.end()), &out_of_range);
            form.field(&field);
        }
        for name in ["allow_member_submissions", "enabled"] {
            toggle(form, name);
        }
        let required = [
            (NAMED, Self::NAME_INVALID),
            (CHANNEL, "api.qotd_name_and_channel_needed"),
            (NEXT, Self::DATE_INVALID),
        ];
        let numbers = NUMBER_FIELDS.map(|name| (name, Self::OUT_OF_RANGE));
        for (name, why) in required.into_iter().chain(numbers) {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t(why).as_ref()));
            }
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            NAMED => {
                let Some(kept) = Self::kept_name(field_text(self.forms(), name)) else {
                    return refuse(self.forms_mut(), name, Self::NAME_INVALID);
                };
                self.add_value(name, &kept);
            }
            NEXT => {
                let Some(at) = self.next_run() else {
                    return refuse(self.forms_mut(), name, Self::DATE_INVALID);
                };
                self.add_value(name, &iso_date(&at));
            }
            _ => {}
        }
        true
    }
}
