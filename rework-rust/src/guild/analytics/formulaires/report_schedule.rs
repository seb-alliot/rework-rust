//! `POST /dashboard/{guild_id}/analytics/reports/save/{id}`: a report sent at regular
//! times, as its dialog holds it. `guild::analytics::report_schedules` works out its
//! next sending and saves it, and holds its own route to the same rules.
use std::ops::RangeInclusive;

use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base::common::writing::format::is_discord_id;
use entities_measures::analytics_report_schedule;
use form_shared::{
    leave_labels_to_page, once_each, sent_in_camel_case,
    settings_parts::{field_text, ids_sent, several_ids, toggle},
    texts_in,
};

const FREQUENCY: &str = "frequency";
const WEEKDAY: &str = "weekday";
const MONTH_DAY: &str = "month_day";
const HOUR: &str = "hour";
const SECTIONS: &str = "sections";
const CHANNEL: &str = "channel_id";
const MEMBERS: &str = "user_ids";
const ENABLED: &str = "enabled";

const KNOWN_SECTIONS: [&str; 7] = [
    "kotbo_work",
    "overview",
    "top_members",
    "top_channels",
    "anomalies",
    "moderation",
    "responses",
];
/// The sections of a report that names none.
const USUAL_SECTIONS: [&str; 5] = [
    "kotbo_work",
    "overview",
    "top_members",
    "top_channels",
    "anomalies",
];

#[form(
    schema = analytics_report_schedule,
    fields = [
        frequency, channel_id, user_ids, weekday, month_day, hour, sections, enabled
    ]
)]
pub struct ReportSchedule;

#[derive(Clone, Copy, PartialEq)]
pub enum Frequency {
    Weekly,
    Monthly,
}

impl Frequency {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "weekly" => Some(Self::Weekly),
            "monthly" => Some(Self::Monthly),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }
}

/// A schedule once checked, whichever way it was sent.
pub struct Schedule {
    pub frequency: Frequency,
    /// 0 is Sunday.
    pub weekday: i32,
    pub month_day: i32,
    /// In the server's time zone.
    pub hour: i32,
    pub channel_id: Option<String>,
    pub user_ids: Vec<String>,
    pub sections: Vec<String>,
    pub enabled: bool,
}

/// The numbers a time may be, and the usual one.
pub type Time = (RangeInclusive<i32>, i32);

impl ReportSchedule {
    pub const NAME: &'static str = "report";
    pub const MOST_MEMBERS_TOLD: usize = 10;
    pub const WEEKDAYS: Time = (0..=6, 1);
    pub const MONTH_DAYS: Time = (1..=28, 1);
    pub const HOURS: Time = (0..=23, 9);
    /// Why a schedule is refused.
    pub const INVALID: &'static str = "api.analytics_report_invalid";

    /// The sections among `sent` that a report knows, each once; the usual ones
    /// without any.
    pub fn sections_among<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
        let known = sent.filter(|section| KNOWN_SECTIONS.contains(section));
        let known = once_each(known.map(str::to_string));
        if known.is_empty() {
            USUAL_SECTIONS.map(str::to_string).to_vec()
        } else {
            known
        }
    }

    /// What was written, once the form is valid.
    pub fn schedule(&self) -> Option<Schedule> {
        let form = self.forms();
        let whole = |name: &str| self.cleaned::<i32>(name).unwrap_or_default();
        Some(Schedule {
            frequency: Frequency::named(field_text(form, FREQUENCY))?,
            weekday: whole(WEEKDAY),
            month_day: whole(MONTH_DAY),
            hour: whole(HOUR),
            channel_id: self.cleaned(CHANNEL),
            user_ids: texts_in(field_text(form, MEMBERS)),
            sections: texts_in(field_text(form, SECTIONS)),
            enabled: self.cleaned(ENABLED).unwrap_or_default(),
        })
    }
}

#[async_trait]
impl RuniqueForm for ReportSchedule {
    fn customize(form: &mut Forms) {
        for name in [FREQUENCY, WEEKDAY, MONTH_DAY, HOUR] {
            form.field_required(name, false);
        }
        for name in [SECTIONS, MEMBERS] {
            several_ids(form, name);
        }
        toggle(form, ENABLED);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let time = |(limits, usual): Time| {
            let sent = self.cleaned::<i32>(name).unwrap_or(usual);
            sent.clamp(*limits.start(), *limits.end()).to_string()
        };
        let kept = match name {
            WEEKDAY => time(Self::WEEKDAYS),
            MONTH_DAY => time(Self::MONTH_DAYS),
            HOUR => time(Self::HOURS),
            CHANNEL if !is_discord_id(field_text(self.forms(), name)) => String::new(),
            MEMBERS => {
                let ids = ids_sent(self.forms(), name).into_iter();
                let mut ids = once_each(ids.filter(|id| is_discord_id(id)));
                ids.truncate(Self::MOST_MEMBERS_TOLD);
                json!(ids).to_string()
            }
            SECTIONS => match ids_sent(self.forms(), name) {
                none if none.is_empty() => "[]".to_string(),
                sent => {
                    let sent = sent.iter().map(String::as_str);
                    json!(Self::sections_among(sent)).to_string()
                }
            },
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }

    /// A report goes to a channel, to members, or to both.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let form = self.forms();
        let (field, why) = if field_text(form, SECTIONS) == "[]" {
            (SECTIONS, "dashboard.anx_rep_err_sections")
        } else if field_text(form, CHANNEL).is_empty() && field_text(form, MEMBERS) == "[]" {
            (CHANNEL, "dashboard.anx_alert_err_recipients")
        } else if Frequency::named(field_text(form, FREQUENCY)).is_none() {
            (FREQUENCY, Self::INVALID)
        } else {
            return Ok(());
        };
        Err(StrMap::from([(field.to_string(), t(why).into_owned())]))
    }
}
