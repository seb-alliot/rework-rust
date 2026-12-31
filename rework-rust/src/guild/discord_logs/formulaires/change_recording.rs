//! `POST /dashboard/{guild_id}/logs/audit`: which changes are kept, for how long,
//! and what is left out. The bot saves them: it holds them in its memory.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use entities_measures::audit_logger_config;
use form_shared::{dashboard_text, once_each};

const DAYS: &str = "retention_days";
/// The most days the bot keeps the changes (`auditDiffService.ts`).
const LONGEST_KEPT: i64 = 3_650;

/// The switches: their label and the name the bot gives them.
const SWITCHES: [(&str, &str, &str); 5] = [
    ("enabled", "audit_config_enabled", "enabled"),
    (
        "capture_messages",
        "audit_capture_messages",
        "captureMessages",
    ),
    ("capture_members", "audit_capture_members", "captureMembers"),
    ("capture_roles", "audit_capture_roles", "captureRoles"),
    (
        "capture_channels",
        "audit_capture_channels",
        "captureChannels",
    ),
];

#[form(
    schema = audit_logger_config,
    fields = [
        enabled, retention_days, capture_messages, capture_members, capture_roles,
        capture_channels
    ]
)]
pub struct ChangeRecording;

impl ChangeRecording {
    pub const NAME: &'static str = "change_recording";
    /// The channels left out, picked in a list, and the members, one by line: no
    /// field writes several values in an array column.
    pub const IGNORED_CHANNELS: &'static str = "ignored_channels";
    pub const IGNORED_MEMBERS: &'static str = "ignored_members";

    /// Gives the list its choices, `channels` as `(id, name)`.
    pub fn offer(&mut self, channels: Vec<(String, String)>) {
        let label = dashboard_text("audit_ignored_channels");
        self.forms_mut()
            .field_choices(Self::IGNORED_CHANNELS, &label, channels);
    }

    /// What the bot is sent.
    pub fn body(&self) -> Value {
        let members = self
            .cleaned::<String>(Self::IGNORED_MEMBERS)
            .unwrap_or_default();
        let members = members.lines().map(str::trim).filter(|id| !id.is_empty());
        let channels = self.cleaned_enums::<String>(Self::IGNORED_CHANNELS);
        let mut body = json!({
            "ignoredChannelIds": once_each(channels),
            "ignoredUserIds": once_each(members.map(str::to_string)),
        });
        for (name, _, for_bot) in SWITCHES {
            body[for_bot] = json!(self.cleaned::<bool>(name).unwrap_or_default());
        }
        // Left empty, it stays as it is.
        if let Some(days) = self.cleaned::<i32>(DAYS) {
            body["retentionDays"] = json!(days);
        }
        body
    }
}

#[async_trait]
impl RuniqueForm for ChangeRecording {
    fn customize(form: &mut Forms) {
        for (name, label, _) in SWITCHES {
            form.field_label(name, "")
                .field_required(name, false)
                .field_attr(name, "aria-label", &dashboard_text(label));
        }
        form.field(
            &NumericField::integer(DAYS)
                .min_i64(0, "")
                .max_i64(LONGEST_KEPT, ""),
        );
        // Asked by the browser, without the star of `field_required`.
        form.field_label(DAYS, &dashboard_text("audit_retention_days"))
            .field_required(DAYS, false)
            .field_attr(DAYS, "required", "")
            .field_attr(DAYS, "aria-describedby", "retention-help");
        form.field(&ChoiceField::new(Self::IGNORED_CHANNELS).multiple());
        form.field_label(
            Self::IGNORED_CHANNELS,
            &dashboard_text("audit_ignored_channels"),
        );
        form.field(&TextField::plaintext(Self::IGNORED_MEMBERS).rows(3));
        form.field_label(
            Self::IGNORED_MEMBERS,
            &dashboard_text("audit_ignored_users"),
        )
        .field_placeholder(
            Self::IGNORED_MEMBERS,
            &dashboard_text("commands_ph_user_id"),
        )
        .field_attr(
            Self::IGNORED_MEMBERS,
            "aria-describedby",
            "ignored-members-help",
        );
    }
}
