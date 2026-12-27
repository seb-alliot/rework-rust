//! The profile the form holds, the steps to a bot of one's own, and what is asked
//! before some of them.
use runique::prelude::*;

use super::{OwnBot, bot_answers::Config};
use forms_custom_bot::{ACTIVITIES, STATUSES};
use tools::writing::translated_texts::{text, text_with};

/// What the form holds when the page opens.
#[derive(Serialize)]
pub(super) struct Profile {
    name: String,
    avatar: String,
    banner: String,
    bio: String,
    pub(super) status: String,
    pub(super) activity_type: String,
    activity_text: String,
    activity_url: String,
    pub(super) host: String,
    pub(super) client_id: String,
    /// The name the preview shows without one.
    fallback_name: String,
    activity_label: String,
    status_dot: &'static str,
}

impl Profile {
    /// Takes its texts out of `config`.
    pub(super) fn of(config: &mut Config) -> Self {
        let is_on = config.enabled;
        let status = config.bot_status.take();
        let status = status.unwrap_or_else(|| "ONLINE".into());
        let activity_type = config.activity_type.take();
        let activity_type = activity_type.unwrap_or_else(|| "NONE".into());
        let activity_text = config.activity_text.take().unwrap_or_default();
        let activity_label = ACTIVITIES
            .iter()
            .find(|(value, _)| *value == activity_type)
            .filter(|(value, _)| is_on && *value != "NONE" && !activity_text.is_empty())
            .map(|(_, label)| format!("{} {activity_text}", text(label)))
            .unwrap_or_default();
        let status_dot = STATUSES
            .iter()
            .find(|(value, ..)| *value == status)
            .filter(|_| is_on)
            .map_or("online", |(.., dot)| *dot);
        Self {
            name: config.bot_name.take().unwrap_or_default(),
            avatar: config.bot_avatar_url.take().unwrap_or_default(),
            banner: config.bot_banner_url.take().unwrap_or_default(),
            bio: config.bot_bio.take().unwrap_or_default(),
            fallback_name: if is_on {
                text("cbx_name_ph")
            } else {
                "Kotbo".into()
            },
            status,
            activity_type,
            activity_text,
            activity_url: config.activity_url.take().unwrap_or_default(),
            host: config.custom_dashboard_url.take().unwrap_or_default(),
            client_id: config.bot_client_id.take().unwrap_or_default(),
            activity_label,
            status_dot,
        }
    }
}

#[derive(Serialize)]
pub(super) struct Choice {
    value: &'static str,
    label: String,
    dot: &'static str,
    picked: bool,
}

impl Choice {
    pub(super) fn of(value: &'static str, label: &str, dot: &'static str, picked: &str) -> Self {
        Self {
            value,
            label: text(label),
            dot,
            picked: value == picked,
        }
    }
}

#[derive(Serialize)]
pub(super) struct Step {
    key: &'static str,
    number: usize,
    title: String,
    is_done: bool,
    is_current: bool,
    /// A step done is folded, unless it is the current one.
    is_open: bool,
}

pub(super) fn steps(config: &Config, own: &OwnBot, domain_state: &str) -> Vec<Step> {
    let done = [
        ("token", text("cbd_s_token"), config.bot_token.is_some()),
        ("start", text("cbd_s_start"), config.is_running),
        (
            "domain",
            format!("{} ({})", text("cbd_s_domain"), text("cbd_optional")),
            domain_state == "active",
        ),
        ("invite", text("cbd_s_invite"), own.bot_in_guild),
        ("switch", text("cbd_s_switch"), own.switched),
    ];
    let current = done.iter().find(|(_, _, is_done)| !is_done);
    let current = current.map_or("switch", |(key, ..)| *key);
    let steps = (1..).zip(done).map(|(number, (key, title, is_done))| Step {
        key,
        number,
        title,
        is_done,
        is_current: key == current,
        is_open: key == current || !is_done,
    });
    steps.collect()
}

/// The address that adds a bot to this server, with what it needs.
pub(super) fn invite_url(client_id: &str, permissions: &str, guild_id: &str) -> String {
    let is_id =
        |value: &str| !value.is_empty() && value.chars().all(|digit| digit.is_ascii_digit());
    if !is_id(client_id) || !is_id(permissions) {
        return String::new();
    }
    format!(
        "https://discord.com/oauth2/authorize?client_id={client_id}&scope=bot+applications.commands&permissions={permissions}&guild_id={guild_id}&disable_guild_select=true"
    )
}

/// A question with its consequences, for `confirm()`.
pub(super) fn question(title: &str, description: &str, impacts: &[String]) -> String {
    let mut said = format!("{}\n\n{}", text(title), text(description));
    for impact in impacts {
        said.push_str("\n• ");
        said.push_str(impact);
    }
    said
}

/// Asked before the server passes to its own bot.
pub(super) fn switch_question(domain_state: &str, host: &str) -> String {
    let dashboard = if domain_state == "active" {
        text_with("cbd_switch_impact_dashboard", &[("host", host)])
    } else {
        text("cbd_switch_impact_nodash")
    };
    question(
        "cbd_switch_confirm",
        "cbd_switch_confirm_desc",
        &[
            text("cbd_switch_impact_kotbo"),
            dashboard,
            text("cbd_switch_impact_back"),
        ],
    )
}
