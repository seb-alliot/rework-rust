//! Automations: the alerts on a threshold, « tell me when the messages drop
//! by 30 % », each read as a sentence, with the times they rang; and the
//! scheduled reports, a weekly or monthly summary sent in a channel or in
//! private. Each rule and each report is edited in its own dialog.
mod alert_form;
mod alerts;
mod bot_answers;
mod report_form;
mod reports;

use runique::prelude::{serde_json::Value, *};

use super::filters::{Choice, Options};
use crate::overview::Ask;
use bot_answers::Named;
use guild_staff as staff;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer, writing::translated_texts::text,
};

pub use alerts::{Alerts, alerts};
pub use reports::{Reports, reports};

/// Who can be told, shared by every form of the page.
#[derive(Serialize)]
struct Recipients {
    channels: Vec<Choice>,
    staff: Vec<Choice>,
}

/// What the switch of a rule or of a report asks for: the other way.
fn switched(is_on: bool) -> &'static str {
    if is_on { "disable" } else { "enable" }
}

fn named(pairs: &[(&str, &str)]) -> Vec<Named> {
    pairs
        .iter()
        .map(|(id, label)| Named {
            id: String::from(*id),
            label: text(label),
        })
        .collect()
}

fn label_of(pairs: &[(&str, &str)], id: &str) -> String {
    pairs
        .iter()
        .find(|(known, _)| *known == id)
        .map_or_else(|| id.to_string(), |(_, label)| text(label))
}

/// The channels and the staff a message can go to.
async fn recipients(ask: &Ask<'_>, options: &Options) -> Recipients {
    let staff = read_answer::<Value>(staff::team::members::read(
        ask.visit.engine(),
        ask.visit.member.clone(),
    ))
    .await
    .unwrap_or_default();
    let listed = staff
        .as_array()
        .or_else(|| staff.get("members").and_then(Value::as_array))
        .cloned()
        .unwrap_or_default();
    let said = |member: &Value, key: &str| {
        member
            .get(key)
            .and_then(Value::as_str)
            .filter(|said| !said.is_empty())
            .map(str::to_string)
    };
    Recipients {
        channels: options.text_channels(),
        staff: listed
            .iter()
            .filter_map(|member| {
                let id = said(member, "userId").or_else(|| said(member, "id"))?;
                let is_member =
                    (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
                is_member.then(|| Choice {
                    name: said(member, "displayName")
                        .or_else(|| said(member, "username"))
                        .or_else(|| said(member, "userTag"))
                        .unwrap_or_else(|| id.clone()),
                    id,
                    color: None,
                })
            })
            .collect(),
    }
}

/// `#name · category`, or `#id` for a channel the bot no longer lists.
fn channel_name(channels: &[Choice], id: &str) -> String {
    channels
        .iter()
        .find(|channel| channel.id == id)
        .map_or_else(|| format!("#{id}"), |channel| channel.name.clone())
}
