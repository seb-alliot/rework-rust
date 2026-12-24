//! `POST /api/dashboard/guilds/{guild_id}/tag-automod/rules` and
//! `PATCH /api/dashboard/guilds/{guild_id}/tag-automod/rules/{id}`: a rule on
//! the server tags members wear (`guild::automod::tag_automod::rules::add`,
//! `guild::automod::tag_automod::rules::change`).
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::tag_sanctions::{LONGEST_TAG, MOST_SANCTION_MINUTES, action_in};
use crate::{
    common::{
        format::is_discord_id,
        sent_values::{cut, length},
    },
    entities::tag_automod_rule,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const LONGEST_NAME: usize = 80;
const LONGEST_SERVER_NAME: usize = 100;
const LONGEST_MESSAGE: usize = 1500;
const LONGEST_REGEX: usize = 100;
/// A week at most before the bot checks whether the tag is still displayed.
const MOST_MINUTES_BEFORE_ESCALATION: i32 = 7 * 24 * 60;

const EFFECTS: [&str; 2] = ["BLOCK", "ALLOW"];
const SERVER: &str = "SERVER";
const TEXT: &str = "TEXT";
const REGEX: &str = "REGEX";
const MATCH_MODES: [&str; 3] = ["EXACT", "CONTAINS", REGEX];
/// Where a member may say a rule comes from. `WAVE` is the bot's alone.
const SOURCES: [&str; 2] = ["MANUAL", "TEMPLATE"];

/// The only place a server icon is accepted from.
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

#[form(
    schema = tag_automod_rule,
    fields = [
        name, enabled, effect, target_type, target_guild_id, target_name, target_icon, pattern,
        match_mode, action, duration_min, role_id, message, escalate_after_min, escalate_action,
        escalate_duration_min, source
    ]
)]
pub struct TagRule;

impl TagRule {
    pub const NAME: &'static str = "tag_rule";
}

#[async_trait]
impl RuniqueForm for TagRule {
    /// What is left empty of the four words with a usual value takes it.
    fn customize(form: &mut Forms) {
        for (name, why) in [
            ("name", "api.tag_rule_name_missing"),
            ("target_type", "api.tag_rule_target_missing"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        for name in ["effect", "match_mode", "action", "source"] {
            form.field_required(name, false);
        }
        form.field_attr("name", "maxlength", &LONGEST_NAME.to_string());
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let within = |most: i32| {
            let minutes = self.cleaned::<i32>(name).unwrap_or_default();
            minutes.clamp(1, most).to_string()
        };
        let kept = match name {
            _ if sent.is_empty() => return true,
            "target_type" if ![SERVER, TEXT].contains(&sent) => {
                return refuse(self.forms_mut(), name, "api.tag_rule_target_missing");
            }
            "name" => cut(sent, LONGEST_NAME).to_string(),
            "effect" if !EFFECTS.contains(&sent) => EFFECTS[0].to_string(),
            "match_mode" if !MATCH_MODES.contains(&sent) => MATCH_MODES[0].to_string(),
            "source" if !SOURCES.contains(&sent) => SOURCES[0].to_string(),
            "action" | "escalate_action" => action_in(sent).to_string(),
            "target_name" => cut(sent, LONGEST_SERVER_NAME).to_string(),
            "target_icon" if !sent.starts_with(DISCORD_IMAGES) => String::new(),
            "role_id" if !is_discord_id(sent) => String::new(),
            "message" => cut(sent, LONGEST_MESSAGE).to_string(),
            "duration_min" | "escalate_duration_min" => within(MOST_SANCTION_MINUTES),
            "escalate_after_min" => within(MOST_MINUTES_BEFORE_ESCALATION),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }

    /// The tags the rule is about: those of a server, or those a text matches.
    /// The other half is emptied.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let refused = |name: &str, why: String| Err(StrMap::from([(name.to_string(), why)]));
        if self.cleaned::<String>("target_type").as_deref() == Some(SERVER) {
            let server_id = self.cleaned::<String>("target_guild_id");
            if !server_id.is_some_and(|id| is_discord_id(&id)) {
                let why = t("api.tag_rule_server_invalid").into_owned();
                return refused("target_guild_id", why);
            }
            self.add_value("pattern", "").add_value("match_mode", "");
            return Ok(());
        }

        let Some(pattern) = self.cleaned::<String>("pattern") else {
            let why = t("api.tag_rule_pattern_missing").into_owned();
            return refused("pattern", why);
        };
        let is_regex = self.cleaned::<String>("match_mode").as_deref() == Some(REGEX);
        let longest = if is_regex { LONGEST_REGEX } else { LONGEST_TAG };
        if length(&pattern) > longest {
            let why = tf("api.tag_rule_pattern_too_long", &[longest]);
            return refused("pattern", why);
        }
        for name in ["target_guild_id", "target_name", "target_icon"] {
            self.add_value(name, "");
        }
        Ok(())
    }
}
