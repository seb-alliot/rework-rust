//! `POST /dashboard/{guild_id}/channel-health/config`: what makes a channel
//! crowded, quiet or dead (`pages::dashboard::configuration::channel_health`).
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{entities::channel_health_config, formulaires::shared::once_each};

// Only the columns the page shows: one sent empty would be emptied.
#[form(
    schema = channel_health_config,
    fields = [
        enabled, analysis_period_days, split_mode, archive_mode, overload_msg_per_hour,
        overload_unique_users, underused_msg_per_day, underused_unique_users, dead_msg_per_week,
        weekly_digest_enabled, weekly_digest_day
    ]
)]
pub struct ChannelHealthSettings;

/// Each number, its least value and its text.
const NUMBERS: [(&str, i64, &str); 6] = [
    ("analysis_period_days", 7, "period"),
    ("overload_msg_per_hour", 10, "overload_msg_hour"),
    ("overload_unique_users", 5, "overload_unique_users"),
    ("underused_msg_per_day", 1, "underused_msg_day"),
    ("underused_unique_users", 1, "underused_unique_users"),
    ("dead_msg_per_week", 0, "dead_msg_week"),
];
const LONGEST_PERIOD: i64 = 90;

const MODES: [(&str, &str); 2] = [("NOTIFY", "mode_notify_only"), ("AUTO", "mode_auto")];

/// From Sunday, `0` in the bot's settings.
const DAYS: [&str; 7] = [
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];

/// What a server starts with: the advised preset.
const NEVER_SAVED: [(&str, &str); 11] = [
    ("enabled", "true"),
    ("split_mode", "NOTIFY"),
    ("archive_mode", "NOTIFY"),
    ("analysis_period_days", "14"),
    ("overload_msg_per_hour", "120"),
    ("overload_unique_users", "80"),
    ("underused_msg_per_day", "5"),
    ("underused_unique_users", "3"),
    ("dead_msg_per_week", "2"),
    ("weekly_digest_enabled", "true"),
    ("weekly_digest_day", "1"),
];

fn text(name: &str) -> String {
    t(&format!("dashboard.channel_health_{name}")).into_owned()
}

impl ChannelHealthSettings {
    pub const NAME: &'static str = "channel_health";
    /// The channels left out, picked in a list: no field picks several values
    /// for an array column. `clean` writes them in theirs.
    pub const EXCLUDED: &'static str = "excluded_channels";

    /// Fills the fields for a server that never saved them.
    pub fn show_never_saved(&mut self) {
        for (name, value) in NEVER_SAVED {
            self.add_value(name, value);
        }
    }

    /// Gives the lists their choices, `channels` as `(id, name)`. After
    /// `from_model` or `request.form`, before `try_form`: `customize` can't know
    /// the server, nor turn an integer column into a list.
    pub fn offer(&mut self, channels: Vec<(String, String)>) {
        let days = DAYS
            .iter()
            .enumerate()
            .map(|(day, name)| (day.to_string(), text(&format!("day_{name}"))))
            .collect();
        let form = self.forms_mut();
        form.field_choices("weekly_digest_day", &text("field_digest_day"), days);
        form.field_choices(Self::EXCLUDED, &text("field_excluded_channels"), channels);
    }
}

#[async_trait]
impl RuniqueForm for ChannelHealthSettings {
    fn customize(form: &mut Forms) {
        for (name, least, label) in NUMBERS {
            let mut field = NumericField::integer(name).min_i64(least, "");
            if name == "analysis_period_days" {
                field = field.max_i64(LONGEST_PERIOD, "");
            }
            form.field(&field);
            form.field_label(name, &text(&format!("field_{label}")));
            // Asked by the browser, without the star of `field_required`. Sent
            // empty anyway, the column keeps its value.
            form.field_attr(name, "required", "");
        }
        for name in ["split_mode", "archive_mode"] {
            let modes = MODES
                .iter()
                .map(|(mode, label)| ((*mode).to_string(), text(label)))
                .collect();
            form.field_choices(name, &text(&format!("field_{name}")), modes);
            form.field_required(name, false);
        }
        for name in ["enabled", "weekly_digest_enabled", "weekly_digest_day"] {
            form.field_required(name, false);
        }
        form.field_label("enabled", &text("field_enabled"));
        form.field_label("weekly_digest_enabled", &text("field_digest_enabled"));
        form.field(&ChoiceField::new(Self::EXCLUDED).multiple());
        form.field_label(Self::EXCLUDED, &text("field_excluded_channels"));
        form.field_attr(
            Self::EXCLUDED,
            "aria-describedby",
            "channel-health-excluded-help",
        );
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let channels = once_each(self.cleaned_enums::<String>(Self::EXCLUDED));
        // A column that is no field: `save` writes it from here.
        self.add_value("excluded_channel_ids", &json!(channels).to_string());
        Ok(())
    }
}
