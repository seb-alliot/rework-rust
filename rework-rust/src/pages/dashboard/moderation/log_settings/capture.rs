//! What is kept of the changes of the server, its state before and after:
//! `audit_capture_settings` of `components/logs/display_settings.html`.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::address_of;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_discord_logs::structural_changes;
use tools::{
    answers::{refusal_texts, route_answers::read_answer_or_why},
    forms::{
        form_choices::{Choice, with_missing_choices},
        htmx_forms::sent_field,
    },
    writing::translated_texts::text,
};

/// The switches, as the bot names them, and their label.
const KINDS: [(&str, &str); 4] = [
    ("captureMessages", "audit_capture_messages"),
    ("captureMembers", "audit_capture_members"),
    ("captureRoles", "audit_capture_roles"),
    ("captureChannels", "audit_capture_channels"),
];

/// `/audit-events/config`, as our route answers it.
#[derive(Deserialize)]
struct Answer {
    config: Config,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    enabled: bool,
    retention_days: i64,
    capture_messages: bool,
    capture_members: bool,
    capture_roles: bool,
    capture_channels: bool,
    ignored_channel_ids: Option<Vec<String>>,
    ignored_user_ids: Option<Vec<String>>,
}

#[derive(Default, Serialize)]
pub struct Capture {
    address: String,
    /// Why there is nothing to set.
    error: Option<String>,
    is_on: bool,
    kinds: Vec<Kind>,
    days: i64,
    channels: Vec<Choice>,
    ignored_channels: Vec<String>,
    /// One by line.
    ignored_members: String,
}

#[derive(Serialize)]
struct Kind {
    name: &'static str,
    label: String,
    is_on: bool,
}

impl Capture {
    pub async fn ask(visit: &Visit) -> Self {
        let answer = structural_changes::read_settings(visit.engine(), visit.member.clone());
        let (answer, channels) = tokio::join!(
            read_answer_or_why::<Answer>(answer),
            server_choices::writable_channels(visit),
        );
        let address = address_of(visit.guild_id(), "capture");
        let config = match answer {
            Ok(Answer { config }) => config,
            Err(refusal) => {
                return Self {
                    address,
                    error: Some(refusal_texts::refusal_text(refusal)),
                    ..Self::default()
                };
            }
        };
        let are_on = [
            config.capture_messages,
            config.capture_members,
            config.capture_roles,
            config.capture_channels,
        ];
        let kinds = KINDS.into_iter().zip(are_on);
        let ignored_channels = config.ignored_channel_ids.unwrap_or_default();
        let kept: Vec<_> = ignored_channels.iter().cloned().map(Some).collect();
        let kept: Vec<_> = kept.iter().collect();
        Self {
            address,
            error: None,
            is_on: config.enabled,
            kinds: kinds
                .map(|((name, label), is_on)| Kind {
                    name,
                    label: text(label),
                    is_on,
                })
                .collect(),
            days: config.retention_days,
            channels: with_missing_choices(channels.unwrap_or_default(), &kept, "#"),
            ignored_channels,
            ignored_members: config.ignored_user_ids.unwrap_or_default().join("\n"),
        }
    }
}

fn listed<'a>(request: &'a Page, name: &str, between: char) -> Vec<&'a str> {
    let ids = sent_field(request, name).split(between).map(str::trim);
    ids.filter(|id| !id.is_empty()).collect()
}

/// What the bot is sent.
pub fn body(request: &Page) -> Value {
    let is_on = |name: &str| !sent_field(request, name).is_empty();
    let mut body = json!({
        "enabled": is_on("enabled"),
        "ignoredChannelIds": listed(request, "ignoredChannelIds", ','),
        "ignoredUserIds": listed(request, "ignoredUserIds", '\n'),
    });
    for (name, _) in KINDS {
        body[name] = json!(is_on(name));
    }
    // Left empty, it stays as it is.
    if let Ok(days) = sent_field(request, "retentionDays").trim().parse::<i64>() {
        body["retentionDays"] = json!(days);
    }
    body
}
