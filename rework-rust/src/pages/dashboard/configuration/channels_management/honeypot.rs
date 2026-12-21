//! The channel whose only visitors are robots.
use runique::prelude::*;

use super::answer;
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, SelectOption, keeping},
    member_visit::Visit,
    translated_texts::{number, text, text_with},
};

const SANCTIONS: [(&str, &str); 6] = [
    ("TIMEOUT", "cm_opt_timeout_default"),
    ("BAN", "cm_opt_ban_perm"),
    ("SOFTBAN", "cm_opt_softban"),
    ("KICK", "cm_opt_kick_simple"),
    ("WARN", "cm_opt_warn_simple"),
    ("JAIL", "cm_opt_jail"),
];
/// In minutes. Discord mutes a member for 28 days at most.
const DURATIONS: [(i64, &str); 3] = [
    (60, "arx_duration_1h"),
    (1440, "arx_duration_1d"),
    (10_080, "arx_duration_7d"),
];
const MONTH: (i64, &str) = (43_200, "arx_duration_30d");
/// In seconds.
const GRACES: [(i64, &str); 5] = [
    (0, "cmx_hp_immediate"),
    (30, "cmx_hp_ask_30s"),
    (60, "cmx_hp_ask_1m"),
    (120, "cmx_hp_ask_2m"),
    (300, "cmx_hp_ask_5m"),
];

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
    warning: String,
}

pub async fn load(visit: &Visit) -> Option<Honeypot> {
    let (answer, channels) =
        tokio::join!(answer::ask(visit), form_choices::writable_channels(visit));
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
        channels: keeping(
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
        warning: text_with(
            "cm_security_warning_body2",
            &[("strong", &text("cm_security_warning_strong"))],
        ),
    })
}
