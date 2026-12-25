//! `POST /dashboard/{guild_id}/security/filters/tags/rules` and
//! `POST /dashboard/{guild_id}/security/filters/tags/rules/{rule_id}/write`: a rule on
//! the server tags members wear, as the assistant holds it. Saved by
//! `guild::automod::tag_automod::rules::{add, save_sent}`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use super::tag_sanctions::{
    ACTIONS, LONGEST_TAG, MILDEST_ACTION, MOST_SANCTION_MINUTES, choice_field, lasts, minutes,
};
use base::common::{
    web::sent_values::{cut_text, length},
    writing::format::is_discord_id,
};
use entities_protection::tag_automod_rule;
use form_shared::{
    leave_labels_to_page, sent_in_camel_case,
    settings_parts::{field_text, is_saved},
};

const LONGEST_SERVER_NAME: usize = 100;
const LONGEST_MESSAGE: usize = 1500;
const LONGEST_REGEX: usize = 100;
/// A week at most before the bot checks whether the tag is still displayed.
const MOST_MINUTES_BEFORE_ESCALATION: i32 = 7 * 24 * 60;
const USUAL_MINUTES_BEFORE_ESCALATION: &str = "1440";
const USUAL_ESCALATION: &str = "KICK";
/// The member is gone: nothing comes next.
const LAST_ACTIONS: [&str; 3] = ["KICK", "SOFTBAN", "BAN"];

const EFFECTS: [&str; 2] = ["BLOCK", "ALLOW"];
const SERVER: &str = "SERVER";
const TARGETS: [&str; 2] = [SERVER, "TEXT"];
const EXACT: &str = "EXACT";
const REGEX: &str = "REGEX";
const MATCH_MODES: [&str; 3] = [EXACT, "CONTAINS", REGEX];
/// Where a member may say a rule comes from. `WAVE` is the bot's alone.
const SOURCES: [&str; 2] = [TagRule::BY_HAND, "TEMPLATE"];

/// The only place a server icon is accepted from.
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

const ESCALATION: [&str; 3] = [
    "escalate_after_min",
    "escalate_action",
    "escalate_duration_min",
];

#[form(
    schema = tag_automod_rule,
    fields = [
        name, effect, target_type, target_guild_id, target_name, target_icon, pattern,
        match_mode, action, duration_min, role_id, message, escalate_after_min, escalate_action,
        escalate_duration_min, source
    ]
)]
pub struct TagRule;

impl TagRule {
    pub const NAME: &'static str = "tag_rule";
    pub const LONGEST_NAME: usize = 80;
    pub const BY_HAND: &'static str = "MANUAL";

    /// Empties what the assistant doesn't ask: the rule may have held it before.
    /// `escalates`: its switch, which no column holds. After `request.form`.
    pub fn settle(&mut self, escalates: bool) {
        let action = field_text(self.forms(), "action").to_string();
        if !lasts(&action) {
            self.add_value("duration_min", "");
        }
        if !escalates || LAST_ACTIONS.contains(&action.as_str()) {
            for name in ESCALATION {
                self.add_value(name, "");
            }
            return;
        }
        for (name, usual) in [
            ("escalate_after_min", USUAL_MINUTES_BEFORE_ESCALATION),
            ("escalate_action", USUAL_ESCALATION),
        ] {
            if field_text(self.forms(), name).is_empty() {
                self.add_value(name, usual);
            }
        }
    }

    /// Aims at the text `tag`, one of those written at once.
    pub fn aim_at(&mut self, tag: &str, name: &str) {
        self.add_value("name", name);
        self.add_value("pattern", tag);
        if field_text(self.forms(), "match_mode") == REGEX {
            self.add_value("match_mode", EXACT);
        }
    }

    /// Whether it gives a role without saying which.
    pub fn lacks_role(&self) -> bool {
        self.text("action") == "ROLE" && self.text("role_id").is_empty()
    }

    /// The regular expression it holds, for the bot to check: it is the one that runs it.
    pub fn regex(&self) -> Option<String> {
        let is_regex = self.text("target_type") != SERVER && self.text("match_mode") == REGEX;
        is_regex.then(|| self.text("pattern"))
    }

    /// The rule as the bot reads one that isn't saved.
    pub fn draft(&self) -> Value {
        json!({
            "name": self.text("name"),
            "effect": self.text("effect"),
            "targetType": self.text("target_type"),
            "targetGuildId": self.cleaned::<String>("target_guild_id"),
            "targetName": self.cleaned::<String>("target_name"),
            "targetIcon": self.cleaned::<String>("target_icon"),
            "pattern": self.cleaned::<String>("pattern"),
            "matchMode": self.cleaned::<String>("match_mode"),
            "action": self.text("action"),
            "durationMin": self.cleaned::<i32>("duration_min"),
            "roleId": self.cleaned::<String>("role_id"),
            "message": self.cleaned::<String>("message"),
            "escalateAfterMin": self.cleaned::<i32>("escalate_after_min"),
            "escalateAction": self.cleaned::<String>("escalate_action"),
            "escalateDurationMin": self.cleaned::<i32>("escalate_duration_min"),
            "source": self.text("source"),
        })
    }

    /// What the text field `name` holds, once checked.
    pub fn text(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }
}

#[async_trait]
impl RuniqueForm for TagRule {
    fn customize(form: &mut Forms) {
        for name in [
            "name",
            "target_guild_id",
            "target_name",
            "target_icon",
            "pattern",
            "role_id",
            "message",
            "source",
        ] {
            form.field(&TextField::plaintext(name));
        }
        for (name, values) in [
            ("effect", EFFECTS.as_slice()),
            ("target_type", TARGETS.as_slice()),
            ("match_mode", MATCH_MODES.as_slice()),
            ("action", ACTIONS.as_slice()),
            ("escalate_action", ACTIONS.as_slice()),
        ] {
            form.field(&choice_field(name, values.iter().copied()));
        }
        for name in [
            "duration_min",
            "escalate_after_min",
            "escalate_duration_min",
        ] {
            form.field(&minutes(name));
        }
        for (name, why) in [
            ("name", "api.tag_rule_name_missing"),
            ("target_type", "api.tag_rule_target_missing"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if !is_saved(self.forms(), name) {
            return true;
        }
        let sent = field_text(self.forms(), name);
        let within = |most: i32| {
            let minutes = self.cleaned::<i32>(name);
            minutes.map_or_else(String::new, |minutes| Ord::min(minutes, most).to_string())
        };
        let kept = match name {
            "name" => cut_text(sent, Self::LONGEST_NAME).to_string(),
            "effect" if sent.is_empty() => EFFECTS[0].to_string(),
            "action" if sent.is_empty() => MILDEST_ACTION.to_string(),
            "source" if !SOURCES.contains(&sent) => Self::BY_HAND.to_string(),
            "target_name" => cut_text(sent, LONGEST_SERVER_NAME).to_string(),
            "target_icon" if !sent.starts_with(DISCORD_IMAGES) => String::new(),
            "role_id" if !is_discord_id(sent) => String::new(),
            "message" => cut_text(sent, LONGEST_MESSAGE).to_string(),
            "duration_min" | "escalate_duration_min" => within(MOST_SANCTION_MINUTES),
            "escalate_after_min" => within(MOST_MINUTES_BEFORE_ESCALATION),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }

    /// The tags the rule is about: those of a server, or those a text matches.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let refused = |name: &str, why: String| Err(StrMap::from([(name.to_string(), why)]));
        if self.text("target_type") == SERVER {
            if !is_discord_id(&self.text("target_guild_id")) {
                let why = t("api.tag_rule_server_invalid").into_owned();
                return refused("target_guild_id", why);
            }
            self.add_value("pattern", "").add_value("match_mode", "");
            return Ok(());
        }

        let pattern = self.text("pattern");
        if pattern.is_empty() {
            let why = t("api.tag_rule_pattern_missing").into_owned();
            return refused("pattern", why);
        }
        let is_regex = self.text("match_mode") == REGEX;
        let longest = if is_regex { LONGEST_REGEX } else { LONGEST_TAG };
        if length(&pattern) > longest {
            let why = tf("api.tag_rule_pattern_too_long", &[longest]);
            return refused("pattern", why);
        }
        self.add_value("target_guild_id", "");
        // The name and the icon of the server aimed at before stay as they were.
        for name in ["target_name", "target_icon"] {
            self.forms_mut().field_disabled(name, true);
        }
        Ok(())
    }
}
