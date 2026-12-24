//! `POST /api/dashboard/guilds/{guild_id}/analytics/alerts` and
//! `PUT /api/dashboard/guilds/{guild_id}/analytics/alerts/{id}`: a rule that
//! warns when a figure passes a threshold (`guild::analytics::alerts::add`,
//! `guild::analytics::alerts::change`).
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    common::{format::is_discord_id, sent_values::cut},
    entities::analytics_alert_rule,
    formulaires::shared::{ids_in, leave_labels_to_page, refuse, sent_in_camel_case},
};

const LONGEST_NAME: usize = 80;
const MOST_MEMBERS_TOLD: usize = 10;
/// Two weeks.
const LONGEST_SILENCE_HOURS: i32 = 24 * 14;
const INVALID: &str = "api.analytics_alert_invalid";

const CONDITIONS: [&str; 4] = ["drop_pct", "rise_pct", "above", "below"];
const WINDOWS: [&str; 3] = ["hour", "day", "week"];
/// What the bot counts hour by hour.
const COUNTED_BY_THE_HOUR: [&str; 6] = [
    "messages",
    "voiceMinutes",
    "activeMembers",
    "joins",
    "leaves",
    "netJoins",
];
/// The rhythm of a channel, weighed by the hour only.
const CHANNEL_RATE: &str = "channelRate";
const METRICS: [&str; 10] = [
    "messages",
    "voiceMinutes",
    "activeMembers",
    "joins",
    "leaves",
    "netJoins",
    "sanctions",
    CHANNEL_RATE,
    "unansweredRate",
    "pulseScore",
];

#[form(
    schema = analytics_alert_rule,
    fields = [
        name, metric, condition, window, threshold, channel_id, notify_channel_id,
        notify_user_ids, enabled, cooldown_hours
    ]
)]
pub struct AlertRule;

impl AlertRule {
    pub const NAME: &'static str = "alert";
}

#[async_trait]
impl RuniqueForm for AlertRule {
    fn customize(form: &mut Forms) {
        let why = t(INVALID);
        form.field(
            &NumericField::float("threshold")
                .min(0.0, &why)
                .max(1_000_000.0, &why),
        );
        for name in ["name", "metric", "condition", "window"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&why));
            }
        }
        form.field_attr("name", "maxlength", &LONGEST_NAME.to_string())
            .field_required("cooldown_hours", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let is_wrong = match name {
            "metric" => !METRICS.contains(&sent),
            "condition" => !CONDITIONS.contains(&sent),
            "window" => !WINDOWS.contains(&sent),
            _ => false,
        };
        let kept = match name {
            _ if is_wrong => return refuse(self.forms_mut(), name, INVALID),
            "name" => cut(sent, LONGEST_NAME).to_string(),
            // As in JavaScript, an empty text is 0.
            "threshold" if sent.is_empty() => "0".to_string(),
            "channel_id" | "notify_channel_id" if !is_discord_id(sent) => String::new(),
            "notify_user_ids" => json!(ids_in(sent, MOST_MEMBERS_TOLD)).to_string(),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let metric = self.cleaned::<String>("metric").unwrap_or_default();
        let is_rate = metric == CHANNEL_RATE;
        let is_by_the_hour = self.cleaned::<String>("window").as_deref() == Some("hour");
        let is_weighed_over = if is_by_the_hour {
            is_rate || COUNTED_BY_THE_HOUR.contains(&metric.as_str())
        } else {
            !is_rate
        };
        let is_told = self.cleaned::<String>("notify_channel_id").is_some()
            || self.form.fields()["notify_user_ids"].value() != "[]";

        let wrong = if !is_weighed_over {
            "window"
        } else if is_rate && self.cleaned::<String>("channel_id").is_none() {
            "channel_id"
        } else if !is_told {
            "notify_channel_id"
        } else {
            let usual = if is_by_the_hour { 1 } else { 24 };
            let silence = self.cleaned::<i32>("cooldown_hours").unwrap_or(usual);
            let silence = silence.clamp(1, LONGEST_SILENCE_HOURS);
            self.add_value("cooldown_hours", &silence.to_string());
            return Ok(());
        };
        Err(StrMap::from([(wrong.to_string(), t(INVALID).into_owned())]))
    }
}
