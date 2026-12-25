//! `POST /dashboard/{guild_id}/analytics/alerts/save/{id}`: a rule that warns when a
//! figure passes a threshold, as its dialog holds it. `guild::analytics::alerts` saves
//! it, and holds its own route to the same rules.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base::common::{web::sent_values::cut_text, writing::format::is_discord_id};
use entities_measures::analytics_alert_rule;
use form_shared::{
    leave_labels_to_page, once_each, sent_in_camel_case,
    settings_parts::{field_text, ids_sent, several_ids, toggle},
};

const NAMED: &str = "name";
const METRIC: &str = "metric";
const CONDITION: &str = "condition";
const WINDOW: &str = "window";
const THRESHOLD: &str = "threshold";
const SILENCE: &str = "cooldown_hours";
/// The channel that is watched.
const WATCHED: &str = "channel_id";
const CHANNEL: &str = "notify_channel_id";
const MEMBERS: &str = "notify_user_ids";

const HIGHEST_THRESHOLD: f64 = 1_000_000.0;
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

/// What a rule says, whichever way it was sent.
pub struct Said<'a> {
    pub name: &'a str,
    pub metric: &'a str,
    pub condition: &'a str,
    pub window: &'a str,
    pub threshold: Option<f64>,
    /// Whether it watches a channel.
    pub has_channel: bool,
    /// Whether a channel or members are told.
    pub has_recipients: bool,
}

impl Said<'_> {
    /// The name of the first field that is wrong.
    pub fn wrong_field(&self) -> Option<&'static str> {
        let is_threshold = |sent: f64| (0.0..=HIGHEST_THRESHOLD).contains(&sent);
        if self.name.is_empty() {
            Some(NAMED)
        } else if !METRICS.contains(&self.metric) {
            Some(METRIC)
        } else if !CONDITIONS.contains(&self.condition) {
            Some(CONDITION)
        } else if !WINDOWS.contains(&self.window) || !self.is_weighed_over() {
            Some(WINDOW)
        } else if !self.threshold.is_some_and(is_threshold) {
            Some(THRESHOLD)
        } else if self.lacks_channel() {
            Some("channelId")
        } else if !self.has_recipients {
            Some("recipients")
        } else {
            None
        }
    }

    /// Whether the measure can be weighed over that span: the rhythm of a channel only
    /// by the hour, and by the hour only what is counted that often.
    fn is_weighed_over(&self) -> bool {
        if self.metric == CHANNEL_RATE {
            return self.window == "hour";
        }
        self.window != "hour" || COUNTED_BY_THE_HOUR.contains(&self.metric)
    }

    fn lacks_channel(&self) -> bool {
        self.metric == CHANNEL_RATE && !self.has_channel
    }
}

impl AlertRule {
    pub const NAME: &'static str = "alert";
    pub const LONGEST_NAME: usize = 80;
    pub const MOST_MEMBERS_TOLD: usize = 10;
    /// Two weeks.
    pub const LONGEST_SILENCE_HOURS: i32 = 24 * 14;
    /// Why a rule is refused.
    pub const INVALID: &'static str = "api.analytics_alert_invalid";
}

#[async_trait]
impl RuniqueForm for AlertRule {
    fn customize(form: &mut Forms) {
        // As they are written: `clean` says what is missing.
        for name in [NAMED, METRIC, CONDITION, WINDOW] {
            form.field(&TextField::plaintext(name));
        }
        form.field(&NumericField::float(THRESHOLD));
        form.field_required(SILENCE, false);
        several_ids(form, MEMBERS);
        toggle(form, "enabled");
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = field_text(self.forms(), name);
        let kept = match name {
            NAMED => cut_text(sent, Self::LONGEST_NAME).to_string(),
            // As in JavaScript, an empty text is 0.
            THRESHOLD if sent.is_empty() => "0".to_string(),
            SILENCE => {
                let hours = self.cleaned::<i32>(name).unwrap_or_default();
                hours.clamp(1, Self::LONGEST_SILENCE_HOURS).to_string()
            }
            WATCHED | CHANNEL if !is_discord_id(sent) => String::new(),
            MEMBERS => {
                let ids = ids_sent(self.forms(), name).into_iter();
                let mut ids = once_each(ids.filter(|id| is_discord_id(id)));
                ids.truncate(Self::MOST_MEMBERS_TOLD);
                json!(ids).to_string()
            }
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let form = self.forms();
        let said = Said {
            name: field_text(form, NAMED),
            metric: field_text(form, METRIC),
            condition: field_text(form, CONDITION),
            window: field_text(form, WINDOW),
            threshold: self.cleaned(THRESHOLD),
            has_channel: !field_text(form, WATCHED).is_empty(),
            has_recipients: !field_text(form, CHANNEL).is_empty()
                || field_text(form, MEMBERS) != "[]",
        };
        // What the page asks for in its own words comes first.
        let (field, why) = if said.lacks_channel() {
            (WATCHED, "dashboard.anx_alert_err_channel")
        } else if !said.has_recipients {
            (CHANNEL, "dashboard.anx_alert_err_recipients")
        } else if let Some(field) = said.wrong_field() {
            (field, Self::INVALID)
        } else {
            return Ok(());
        };
        Err(StrMap::from([(field.to_string(), t(why).into_owned())]))
    }
}
