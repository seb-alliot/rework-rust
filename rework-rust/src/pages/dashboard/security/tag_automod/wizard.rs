//! The assistant of a rule, as `TagRuleWizard.svelte`: what it aims at, what
//! it does, who it touches today, its name. Opened by `?rule=new` (with
//! `&template=`) or `?rule={id}`; `tag_rule_wizard.js` leads its steps.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    Rule,
    labels::{Action, ESCALATIONS, actions},
};
use guild_automod::formulaires::tag_sanctions::lasts;
use pages_core::dashboard::shared::{forms::form_choices::Choice, writing::translated_texts::text};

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
    source: String,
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

impl Wizard {
    pub fn of(
        editing: Option<Rule>,
        template: Option<&str>,
        target: Option<Target>,
        jail_configured: bool,
        roles: &[Choice],
        here: &str,
    ) -> Self {
        let blank = json!({
            "name": "", "effect": "BLOCK", "targetType": "SERVER", "targetGuildId": null, "targetName": null, "targetIcon": null,
            "pattern": "", "matchMode": "EXACT", "action": "TICKET", "durationMin": 60, "roleId": null, "message": "",
            "escalateAfterMin": null, "escalateAction": null, "escalateDurationMin": null,
        });
        let filled = match template {
            Some("soft") => {
                json!({ "effect": "BLOCK", "targetType": "SERVER", "action": "TICKET", "escalateAfterMin": 1440, "escalateAction": "KICK" })
            }
            Some("ban") => {
                json!({ "effect": "BLOCK", "targetType": "SERVER", "action": "BAN", "durationMin": null })
            }
            Some("text") => {
                json!({ "effect": "BLOCK", "targetType": "TEXT", "matchMode": "CONTAINS", "action": "JAIL", "durationMin": null })
            }
            Some("friends") => json!({ "effect": "ALLOW", "targetType": "SERVER" }),
            _ => json!({}),
        };
        let is_edit = editing.is_some();
        let from_template = !is_edit
            && template
                .is_some_and(|template| ["soft", "ban", "text", "friends"].contains(&template));
        let mut draft = blank;
        if let (Value::Object(draft), Value::Object(filled)) = (&mut draft, filled) {
            draft.extend(filled);
        }
        if let Some(target) = target {
            draft["targetGuildId"] = json!(target.guild_id);
            draft["targetName"] = json!(target.name);
            draft["targetIcon"] = json!(target.icon_url);
        }
        if let Some(rule) = &editing {
            draft = json!({
                "name": rule.name, "effect": rule.effect, "targetType": rule.target_type, "targetGuildId": rule.target_guild_id,
                "targetName": rule.target_name, "targetIcon": rule.target_icon, "pattern": rule.pattern.clone().unwrap_or_default(),
                "matchMode": rule.match_mode, "action": rule.action, "durationMin": rule.duration_min, "roleId": rule.role_id,
                "message": rule.message.clone().unwrap_or_default(), "escalateAfterMin": rule.escalate_after_min,
                "escalateAction": rule.escalate_action, "escalateDurationMin": rule.escalate_duration_min,
            });
        }
        if let Value::Object(fields) = &mut draft {
            let source = if from_template
                || editing
                    .as_ref()
                    .is_some_and(|rule| rule.source == "TEMPLATE")
            {
                "TEMPLATE"
            } else {
                "MANUAL"
            };
            fields.insert("source".to_string(), Value::String(source.to_string()));
        }
        let read = |name: &str| match &draft[name] {
            Value::String(value) => value.clone(),
            Value::Number(value) => value.to_string(),
            _ => String::new(),
        };
        let effect = read("effect");
        let aimed = !read("targetGuildId").is_empty() || !read("pattern").is_empty();
        let step = if is_edit || (from_template && aimed) {
            if effect == "ALLOW" {
                "preview"
            } else {
                "response"
            }
        } else {
            "target"
        };
        let action = read("action");
        Self {
            title: text(if is_edit {
                "tam_wiz_title_edit"
            } else {
                "tam_wiz_title"
            }),
            sent_to: editing.as_ref().map_or_else(
                || format!("{here}/rules"),
                |rule| format!("{here}/rules/{}/write", rule.id),
            ),
            previewed_at: format!("{here}/preview"),
            servers: format!("{here}/servers"),
            is_edit,
            step,
            closes_to: here.to_string(),
            jail_configured,
            actions: actions(|_| true),
            escalations: actions(|action| ESCALATIONS.contains(&action)),
            roles: roles.to_vec(),
            escalate: !read("escalateAfterMin").is_empty() && !read("escalateAction").is_empty(),
            target_type: read("targetType"),
            pattern: read("pattern"),
            match_mode: read("matchMode"),
            lasts: lasts(&action),
            duration: read("durationMin"),
            role_id: read("roleId"),
            message: read("message"),
            escalate_after: read("escalateAfterMin"),
            escalate_action: read("escalateAction"),
            name: read("name"),
            action,
            effect,
            target_id: read("targetGuildId"),
            target_name: read("targetName"),
            target_icon: read("targetIcon"),
            escalate_duration: read("escalateDurationMin"),
            source: read("source"),
        }
    }
}
