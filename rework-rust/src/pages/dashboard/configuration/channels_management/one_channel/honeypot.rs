//! The channel whose only visitors are robots.
use runique::prelude::*;

use crate::answer;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use forms_channels_management::{DURATIONS, GRACES, MONTH, SANCTIONS};
use tools::{
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub struct Honeypot {
    is_on: bool,
    channel_id: Option<String>,
    channels: Vec<Choice>,
    sanction: String,
    sanctions: Vec<SelectOption>,
    mute_durations: Vec<SelectOption>,
    ban_durations: Vec<SelectOption>,
    graces: Vec<SelectOption>,
    shows_count: bool,
    count_hint: String,
    invites_back: bool,
    notice_title: Option<String>,
    notice_text: Option<String>,
    notice_hint: String,
    warning: String,
}

pub async fn load(visit: &Visit) -> Option<Honeypot> {
    let (answer, channels) =
        tokio::join!(answer::ask(visit), server_choices::writable_channels(visit));
    let answer = answer?;
    let saved = answer.honeypot_duration_min;
    let durations = |without: &str, longest: Option<(i64, &'static str)>| {
        let mut options = vec![SelectOption::of("", without, saved.is_none())];
        options.extend(DURATIONS.into_iter().chain(longest).map(|(minutes, name)| {
            SelectOption::of(&minutes.to_string(), name, saved == Some(minutes))
        }));
        options
    };
    let count = number(answer.honeypot_catch_count);
    Some(Honeypot {
        is_on: answer.honeypot_enabled,
        channels: with_missing_choices(
            channels.unwrap_or_default(),
            &[&answer.honeypot_channel_id],
            "",
        ),
        channel_id: answer.honeypot_channel_id,
        sanctions: SANCTIONS
            .iter()
            .map(|(value, name)| SelectOption::of(value, name, *value == answer.honeypot_sanction))
            .collect(),
        sanction: answer.honeypot_sanction,
        mute_durations: durations("cmx_hp_28d", None),
        ban_durations: durations("cmx_hp_permanent", Some(MONTH)),
        graces: GRACES
            .iter()
            .map(|(seconds, name)| {
                let picked = *seconds == answer.honeypot_grace_seconds;
                SelectOption::of(&seconds.to_string(), name, picked)
            })
            .collect(),
        shows_count: answer.honeypot_show_count,
        count_hint: text_with("cmx_hp_show_count_hint", &[("count", &count)]),
        invites_back: answer.honeypot_reinvite,
        notice_title: answer.honeypot_notice_title,
        notice_text: answer.honeypot_notice_desc,
        // The mark itself: it is the word the bot replaces.
        notice_hint: text_with("cmx_hp_notice_hint", &[("sanction", "{sanction}")]),
        warning: text_with(
            "cm_security_warning_body2",
            &[("strong", &text("cm_security_warning_strong"))],
        ),
    })
}
