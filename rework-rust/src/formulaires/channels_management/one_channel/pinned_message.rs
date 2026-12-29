//! `POST …/channels-management/sticky`: a message the bot posts again to keep it the
//! last of its channel. By hand: the bot posts it as it is saved, and says when
//! Discord doesn't take it.
use runique::chrono::{NaiveDateTime, SecondsFormat};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::refuse_unknown_channel;
use form_shared::refuse;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PinnedMessage {
    pub form: Forms,
}

/// The limits of the bot (`stickyMessageService.ts`).
#[derive(Serialize)]
pub struct PinnedLimits {
    content: u32,
    json: u32,
    messages: i64,
    cooldown: i64,
    idle: i64,
}

pub const PINNED_LIMITS: PinnedLimits = PinnedLimits {
    content: 2000,
    json: 65_536,
    messages: 200,
    cooldown: 3600,
    idle: 10_080,
};

const CHANNEL: &str = "channelId";
const EXPIRES: &str = "expiresAt";
/// The zone its end is written in: that of the browser, which its script sends.
const ZONE: &str = "timezone";
const CONTENT: &str = "content";
const JSON: &str = "jsonPayload";
const AS_JSON: &str = "jsonEnabled";
const SWITCHES: [&str; 4] = ["enabled", "embedEnabled", AS_JSON, "webhookEnabled"];
/// What it may do without, and its longest.
const OPTIONAL: [(&str, u32); 4] = [
    ("embedTitle", 256),
    (JSON, PINNED_LIMITS.json),
    ("webhookName", 80),
    ("webhookAvatarUrl", 512),
];
/// Their least and their most.
const NUMBERS: [(&str, i64, i64); 3] = [
    ("messageThreshold", 1, PINNED_LIMITS.messages),
    ("cooldownSeconds", 0, PINNED_LIMITS.cooldown),
    ("idleRepostMinutes", 0, PINNED_LIMITS.idle),
];

impl PinnedMessage {
    pub const NAME: &'static str = "pinned_message";

    fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }

    /// A browser sends its line breaks as `\r\n`.
    fn text(&self, name: &str) -> Option<String> {
        Some(self.cleaned::<String>(name)?.replace("\r\n", "\n"))
    }

    /// What the bot is sent. `read`: the instant of a time written in the zone of that
    /// name.
    pub fn body(&self, read: impl Fn(&str, NaiveDateTime) -> DateTime<Utc>) -> Value {
        let zone = self.text(ZONE).unwrap_or_default();
        let expires = self.cleaned::<NaiveDateTime>(EXPIRES);
        let expires = expires.map(|at| read(&zone, at));
        let mut body = json!({
            CHANNEL: self.text(CHANNEL),
            CONTENT: self.text(CONTENT).unwrap_or_default(),
            "embedColor": self.text("embedColor"),
            EXPIRES: expires.map(|at| at.to_rfc3339_opts(SecondsFormat::Millis, true)),
        });
        for name in SWITCHES {
            body[name] = self.is_on(name).into();
        }
        for (name, _) in OPTIONAL {
            body[name] = self.text(name).into();
        }
        for (name, ..) in NUMBERS {
            body[name] = self.cleaned::<i64>(name).into();
        }
        body
    }
}

impl FormAccess for PinnedMessage {
    impl_form_access!();

    // Drawn by the page, once for each message. What is turned off is sent too, or
    // it would be lost.
    fn register_fields(form: &mut Forms) {
        form.field(&HiddenField::new(CHANNEL));
        if let Some(channel) = form.field_mut(CHANNEL) {
            let why = t("dashboard.cm_sticky_channel_required");
            channel.set_required(true, Some(&why));
        }
        for name in SWITCHES {
            form.field(&BooleanField::new(name).checked_value("on"));
        }
        form.field(&TextField::plaintext(CONTENT).max_length(PINNED_LIMITS.content, ""));
        for (name, longest) in OPTIONAL {
            form.field(&TextField::plaintext(name).max_length(longest, ""));
        }
        form.field(&ColorField::new("embedColor"));
        form.field(&DateTimeField::new(EXPIRES));
        form.field(&HiddenField::new(ZONE));
        for (name, least, most) in NUMBERS {
            let number = NumericField::integer(name)
                .min_i64(least, "")
                .max_i64(most, "");
            form.field(&number.required());
        }
    }
}

#[async_trait]
impl RuniqueForm for PinnedMessage {
    async fn clean_field(&mut self, name: &str) -> bool {
        let as_json = self.is_on(AS_JSON);
        match name {
            CHANNEL => refuse_unknown_channel(self, CHANNEL),
            CONTENT if !as_json && self.text(CONTENT).is_none() => refuse(
                self.forms_mut(),
                CONTENT,
                "dashboard.cm_sticky_content_required",
            ),
            JSON if as_json && self.text(JSON).is_none() => {
                refuse(self.forms_mut(), JSON, "dashboard.cm_sticky_json_required")
            }
            _ => true,
        }
    }
}
