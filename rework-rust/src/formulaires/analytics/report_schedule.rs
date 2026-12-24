//! `POST /api/dashboard/guilds/{guild_id}/analytics/reports` and
//! `PUT /api/dashboard/guilds/{guild_id}/analytics/reports/{id}`: a report sent
//! at regular times (`guild::analytics::report_schedules::add`,
//! `guild::analytics::report_schedules::change`).
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    common::format::is_discord_id,
    entities::analytics_report_schedule,
    formulaires::shared::{
        ids_in, leave_labels_to_page, refuse, sent_in_camel_case, texts_kept_in,
    },
};

const MOST_MEMBERS_TOLD: usize = 10;
const INVALID: &str = "api.analytics_report_invalid";

const SECTIONS: [&str; 7] = [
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

impl ReportSchedule {
    pub const NAME: &'static str = "report";
}

#[async_trait]
impl RuniqueForm for ReportSchedule {
    fn customize(form: &mut Forms) {
        if let Some(field) = form.field_mut("frequency") {
            field.set_required(true, Some(&t(INVALID)));
        }
        for name in ["weekday", "month_day", "hour"] {
            form.field_required(name, false);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        // As in JavaScript, an empty text is 0.
        let whole = |least, most| {
            let sent = self.cleaned::<i32>(name).unwrap_or_default();
            sent.clamp(least, most).to_string()
        };
        let kept = match name {
            "frequency" if !["weekly", "monthly"].contains(&sent) => {
                return refuse(self.forms_mut(), name, INVALID);
            }
            "channel_id" if !is_discord_id(sent) => String::new(),
            "user_ids" => json!(ids_in(sent, MOST_MEMBERS_TOLD)).to_string(),
            // 0 is Sunday.
            "weekday" => whole(0, 6),
            "month_day" => whole(1, 28),
            // In the server's time zone.
            "hour" => whole(0, 23),
            "sections" => {
                let known = texts_kept_in(sent, |section| SECTIONS.contains(&section));
                let known = known.filter(|known| !known.is_empty());
                json!(known.unwrap_or_else(|| USUAL_SECTIONS.map(str::to_string).to_vec()))
                    .to_string()
            }
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }

    /// A report goes to a channel, to members, or to both.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let has_channel = self.cleaned::<String>("channel_id").is_some();
        if has_channel || self.form.fields()["user_ids"].value() != "[]" {
            return Ok(());
        }
        let why = t(INVALID).into_owned();
        Err(StrMap::from([("channel_id".to_string(), why)]))
    }
}
