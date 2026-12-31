//! An incident as it shows: the message of a fake member, and the answers under it.
use runique::translation::Lang;

use base_discord::requests::{
    messages::{
        Message,
        components::{Button, Component, Style},
    },
    webhooks::{Appearance, WebhookKey, send},
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
};

use super::steps::Step;

/// `sim:{session}:{step}:{action}[:{minutes}]`
pub const BUTTON: &str = "sim:";
/// How long a mute can last, in minutes.
const MUTES: [i32; 3] = [10, 60, 1440];
const DAY: i32 = 1440;
const LONGEST: usize = 1900;

/// Posts the incident of the step at `index`, and answers with the message. An exercise
/// notifies nobody: a raid is played with its `@everyone`.
pub async fn post(
    webhook: &WebhookKey,
    session_id: &str,
    index: usize,
    step: &Step,
    lang: Lang,
) -> Result<String, Failed> {
    let content = cut_text(&step.content, LONGEST);
    let message = Message::text(content).with_components(buttons(session_id, index, lang));
    let avatar_url = step.author_avatar_url.as_deref();
    let shown = Appearance {
        name: Some(&step.author_name),
        avatar_url: avatar_url.filter(|url| !url.is_empty()),
        ..Appearance::default()
    };
    Ok(send(webhook, &message, shown).await?.id)
}

fn buttons(session_id: &str, index: usize, lang: Lang) -> Vec<Component> {
    let button = |style, action: &str, name: &str| {
        let label = said(lang, &format!("x9_sim_btn_{name}"));
        Button::new(
            style,
            format!("{BUTTON}{session_id}:{index}:{action}"),
            label,
        )
    };
    let mutes = MUTES.map(|minutes| {
        let label = if minutes >= DAY {
            let days = (minutes / DAY).to_string();
            said_with(lang, "x9_sim_btn_mute_days", &[("n", &days)])
        } else {
            said_with(lang, "x9_sim_btn_mute_min", &[("n", &minutes.to_string())])
        };
        let id = format!("{BUTTON}{session_id}:{index}:MUTE:{minutes}");
        Button::new(Style::Secondary, id, label)
    });
    vec![
        Component::buttons(vec![
            button(Style::Secondary, "IGNORE", "ignore"),
            button(Style::Secondary, "DELETE", "delete"),
            button(Style::Primary, "WARN", "warn"),
            button(Style::Primary, "REPLY", "reply"),
        ]),
        Component::buttons(mutes.into()),
        Component::buttons(vec![
            button(Style::Danger, "KICK", "kick"),
            button(Style::Danger, "BAN", "ban"),
            button(Style::Secondary, "ESCALATE", "escalate"),
        ]),
    ]
}
