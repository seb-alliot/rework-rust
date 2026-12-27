//! The assistant of a rule, as `TagRuleWizard.svelte`: what it aims at, what
//! it does, who it touches today, its name. Opened by `?rule=new` (with
//! `&template=`) or `?rule={id}`; `tag_rule_wizard.js` leads its steps.
use runique::prelude::*;

use super::{
    Rule,
    labels::{Action, ESCALATIONS, actions},
};
use guild_automod::formulaires::tag_sanctions::lasts;
use tools::{forms::form_choices::Choice, writing::translated_texts::text};

#[derive(Serialize)]
pub struct Wizard {
    title: String,
    /// Where it is sent: `…/rules`, or `…/rules/{id}/write`.
    sent_to: String,
    /// Where it asks who the rule touches, and the servers to aim at.
    previewed_at: String,
    servers: String,
    is_edit: bool,
    /// The server aimed at, and what the assistant keeps without showing it.
    target_id: String,
    target_name: String,
    target_icon: String,
    escalate_duration: String,
    source: &'static str,
    /// The step it opens on.
    step: &'static str,
    /// The address once it is closed.
    closes_to: String,
    jail_configured: bool,
    actions: Vec<Action>,
    escalations: Vec<Action>,
    roles: Vec<Choice>,
    escalate: bool,
    /// The fields as they start.
    effect: String,
    target_type: String,
    pattern: String,
    match_mode: String,
    action: String,
    duration: String,
    role_id: String,
    message: String,
    escalate_after: String,
    escalate_action: String,
    name: String,
    lasts: bool,
}

/// The server a new rule aims at from the start.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Target {
    pub guild_id: String,
    pub name: Option<String>,
    pub icon_url: Option<String>,
}

/// The templates a rule may start from.
const TEMPLATES: [&str; 4] = ["soft", "ban", "text", "friends"];

/// The rule as the assistant opens on it; empty for what isn't set.
struct Draft {
    name: String,
    effect: String,
    target_type: String,
    target_guild_id: String,
    target_name: String,
    target_icon: String,
    pattern: String,
    match_mode: String,
    action: String,
    duration_min: Option<i64>,
    role_id: String,
    message: String,
    escalate_after_min: Option<i64>,
    escalate_action: String,
    escalate_duration_min: Option<i64>,
}

impl Draft {
    /// A new rule.
    fn started(template: Option<&str>, target: Option<Target>) -> Self {
        let (effect, target_type, match_mode, action, duration_min) = match template {
            Some("ban") => ("BLOCK", "SERVER", "EXACT", "BAN", None),
            Some("text") => ("BLOCK", "TEXT", "CONTAINS", "JAIL", None),
            Some("friends") => ("ALLOW", "SERVER", "EXACT", "TICKET", Some(60)),
            _ => ("BLOCK", "SERVER", "EXACT", "TICKET", Some(60)),
        };
        let is_soft = template == Some("soft");
        let target = target.unwrap_or_default();
        Self {
            name: String::new(),
            effect: effect.to_string(),
            target_type: target_type.to_string(),
            target_guild_id: target.guild_id,
            target_name: target.name.unwrap_or_default(),
            target_icon: target.icon_url.unwrap_or_default(),
            pattern: String::new(),
            match_mode: match_mode.to_string(),
            action: action.to_string(),
            duration_min,
            role_id: String::new(),
            message: String::new(),
            escalate_after_min: is_soft.then_some(1440),
            escalate_action: if is_soft { "KICK" } else { "" }.to_string(),
            escalate_duration_min: None,
        }
    }

    /// The rule being changed.
    fn of(rule: Rule) -> Self {
        Self {
            name: rule.name,
            effect: rule.effect,
            target_type: rule.target_type,
            target_guild_id: rule.target_guild_id.unwrap_or_default(),
            target_name: rule.target_name.unwrap_or_default(),
            target_icon: rule.target_icon.unwrap_or_default(),
            pattern: rule.pattern.unwrap_or_default(),
            match_mode: rule.match_mode,
            action: rule.action,
            duration_min: rule.duration_min,
            role_id: rule.role_id.unwrap_or_default(),
            message: rule.message.unwrap_or_default(),
            escalate_after_min: rule.escalate_after_min,
            escalate_action: rule.escalate_action.unwrap_or_default(),
            escalate_duration_min: rule.escalate_duration_min,
        }
    }
}

/// As its field holds it.
fn minutes(count: Option<i64>) -> String {
    count.map_or_else(String::new, |count| count.to_string())
}

impl Wizard {
    pub fn of(
        editing: Option<Rule>,
        template: Option<&str>,
        target: Option<Target>,
        jail_configured: bool,
        roles: &[Choice],
        here: &str,
    ) -> Self {
        let is_edit = editing.is_some();
        let from_template =
            !is_edit && template.is_some_and(|template| TEMPLATES.contains(&template));
        let source = if from_template
            || editing
                .as_ref()
                .is_some_and(|rule| rule.source == "TEMPLATE")
        {
            "TEMPLATE"
        } else {
            "MANUAL"
        };
        let sent_to = editing.as_ref().map_or_else(
            || format!("{here}/rules"),
            |rule| format!("{here}/rules/{}/write", rule.id),
        );
        let draft = editing.map_or_else(|| Draft::started(template, target), Draft::of);
        let aimed = !draft.target_guild_id.is_empty() || !draft.pattern.is_empty();
        let step = if is_edit || (from_template && aimed) {
            if draft.effect == "ALLOW" {
                "preview"
            } else {
                "response"
            }
        } else {
            "target"
        };
        Self {
            title: text(if is_edit {
                "tam_wiz_title_edit"
            } else {
                "tam_wiz_title"
            }),
            sent_to,
            previewed_at: format!("{here}/preview"),
            servers: format!("{here}/servers"),
            is_edit,
            step,
            closes_to: here.to_string(),
            jail_configured,
            actions: actions(|_| true),
            escalations: actions(|action| ESCALATIONS.contains(&action)),
            roles: roles.to_vec(),
            escalate: draft.escalate_after_min.is_some() && !draft.escalate_action.is_empty(),
            target_type: draft.target_type,
            pattern: draft.pattern,
            match_mode: draft.match_mode,
            lasts: lasts(&draft.action),
            duration: minutes(draft.duration_min),
            role_id: draft.role_id,
            message: draft.message,
            escalate_after: minutes(draft.escalate_after_min),
            escalate_action: draft.escalate_action,
            name: draft.name,
            action: draft.action,
            effect: draft.effect,
            target_id: draft.target_guild_id,
            target_name: draft.target_name,
            target_icon: draft.target_icon,
            escalate_duration: minutes(draft.escalate_duration_min),
            source,
        }
    }
}
