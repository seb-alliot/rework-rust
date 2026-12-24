//! The rules, as the page shows them.
use runique::prelude::*;

use super::bot_answers::{FoundServers, Rule};
use crate::{
    labels::{action_label, action_text, minutes_written},
    wizard::Target,
};
use base::common::writing::format::is_discord_id;
use guild_automod::tag_automod;
use guild_core::access::Own;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    page::member_visit::Visit,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct ShownRule {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) icon_url: Option<String>,
    icon: &'static str,
    target: String,
    enabled: bool,
    allowed: bool,
    pub(super) action: String,
    escalation: String,
    fleet: String,
    edit: String,
    deleted: String,
    delete_label: String,
}

pub(super) fn shown_rule(rule: &Rule, here: &str) -> ShownRule {
    let is_server = rule.target_type == "SERVER";
    let target = if is_server {
        rule.target_name
            .clone()
            .or_else(|| rule.target_guild_id.clone())
            .unwrap_or_default()
    } else {
        let mode = text(match rule.match_mode.as_str() {
            "REGEX" => "tam_wiz_match_regex",
            "CONTAINS" => "tam_wiz_match_contains",
            _ => "tam_wiz_match_exact",
        });
        format!(
            "{} · {}",
            rule.pattern.clone().unwrap_or_default(),
            mode.to_lowercase()
        )
    };
    let escalation = match (&rule.escalate_action, rule.escalate_after_min) {
        (Some(action), Some(after)) if after > 0 => text_with(
            "tam_badge_escalate",
            &[
                ("action", &action_label(action)),
                ("delay", &minutes_written(after)),
            ],
        ),
        _ => String::new(),
    };
    ShownRule {
        id: rule.id.clone(),
        name: rule.name.clone(),
        icon_url: rule.target_icon.clone().filter(|_| is_server),
        icon: if is_server { "globe" } else { "tag" },
        target,
        enabled: rule.enabled,
        allowed: rule.effect == "ALLOW",
        action: action_text(&rule.action, rule.duration_min),
        escalation,
        fleet: if rule.fleet_blocks > 1 {
            text_with(
                "tam_fleet_blocks",
                &[("count", &rule.fleet_blocks.to_string())],
            )
        } else {
            String::new()
        },
        edit: format!("{here}?rule={}", rule.id),
        deleted: text_with("tam_rule_deleted", &[("name", &rule.name)]),
        delete_label: text_with("tam_delete_rule", &[("name", &rule.name)]),
    }
}

/// The server `asked` names, as Kotbo knows it; without its name if it doesn't.
pub(super) async fn aimed_at(visit: &Visit, asked: Option<&str>) -> Option<Target> {
    let id = asked.filter(|id| is_discord_id(id))?;
    let found = read_answer::<FoundServers>(async {
        let path = format!("/tag-automod/search?q={id}");
        tag_automod::servers::read_found(
            visit.engine(),
            Own(visit.member.clone()),
            query_in(&path)?,
        )
        .await
    })
    .await
    .unwrap_or_default();
    let known = found
        .servers
        .into_iter()
        .find(|server| server.guild_id == id);
    Some(known.unwrap_or_else(|| Target {
        guild_id: id.to_string(),
        ..Target::default()
    }))
}
