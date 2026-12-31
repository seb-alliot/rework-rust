//! What the staff reads about a member and their tag, and the texts of the bot around it.
// Bot: tagAutomodService.ts, `applyTagHit`, `tagActionLabel`; tagRules.ts,
// `renderTagMessage`.
use runique::prelude::*;

use super::{
    super::fleet::warnings_about,
    applied::{Deciding, Escalation, Outcome, Worn},
    decision::{Hit, severity},
};
use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message},
    server_content::server::Member,
};
use base_discord_people::identities::any_avatar_of;
use base_writing::format::iso_date;
use guild_discord_logs::event_channel::publish;

const EVENT: &str = "automod_tag";
const AVATAR_SIZE: u16 = 128;

const FAILED_COLOR: u32 = 0xef4444;
const TESTED_COLOR: u32 = 0x94a3b8;
const SANCTION_COLOR: u32 = 0xf97316;
const USUAL_COLOR: u32 = 0x6366f1;

impl Deciding<'_> {
    /// Writes to the channel of the alerts; one out of reach is only logged.
    pub async fn tell_staff(
        &self,
        member: &Member,
        worn: &Worn<'_>,
        hit: &Hit,
        outcome: Outcome,
        escalation: Option<Escalation>,
    ) {
        let (guild_id, db) = (self.server.id(), &self.engine.db);
        let said = |key: &str| self.lang.get(&format!("defaults.tag_alert_{key}"));
        let is_tested = outcome == Outcome::Tested;
        let has_failed = outcome == Outcome::Failed;
        let mut fields = vec![
            (
                said("member").into_owned(),
                format!("<@{}> `{}`", member.id(), member.user.tag()),
                false,
            ),
            (said("tag").into_owned(), format!("`{}`", worn.tag), true),
            (
                said("server").into_owned(),
                worn.server_name
                    .clone()
                    .unwrap_or_else(|| format!("`{}`", worn.server_id)),
                true,
            ),
            (
                said("trigger").into_owned(),
                said("rescan").into_owned(),
                true,
            ),
            (
                said("action").into_owned(),
                self.action_label(hit.action, hit.duration_min),
                true,
            ),
        ];
        if let Some(rule) = &hit.rule {
            fields.push((said("rule").into_owned(), rule.name.clone(), true));
        }
        if let Some(next) = escalation {
            let next_action = self.action_label(next.action, next.duration_min);
            let value = self.lang.format(
                "defaults.tag_alert_escalation_value",
                &[next_action, minutes(next.after_min)],
            );
            fields.push((said("escalation").into_owned(), value, false));
        }
        let warnings = warnings_about(db, &[worn.server_id]).await;
        let warnings = warnings.unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "signalements d'un tag non comptés");
            HashMap::new()
        });
        let footer = warnings.get(worn.server_id).map(|count| {
            let key = if *count > 1 {
                "defaults.tag_alert_fleet_many"
            } else {
                "defaults.tag_alert_fleet_one"
            };
            self.lang.format(key, &[count.to_string()])
        });
        let title = said("title");
        let embed = Embed {
            title: if is_tested {
                format!("{title}{}", said("test"))
            } else {
                title.into_owned()
            },
            description: has_failed.then(|| said("failed").into_owned()),
            color: match outcome {
                Outcome::Failed => FAILED_COLOR,
                Outcome::Tested => TESTED_COLOR,
                _ if severity(hit.action) >= severity("WARN") => SANCTION_COLOR,
                _ => USUAL_COLOR,
            },
            fields,
            footer,
            thumbnail: Some(any_avatar_of(guild_id, member, AVATAR_SIZE)),
            timestamp: iso_date(&now()),
            ..Embed::default()
        };
        let chosen = self.settings.config.alert_channel_id.as_deref();
        publish(db, guild_id, EVENT, chosen, Message::embed(embed)).await;
    }

    /// The action, with how long it lasts.
    pub fn action_label(&self, action: &str, duration_min: Option<i32>) -> String {
        let key = format!("defaults.tag_action_{}", action.to_lowercase());
        match (action, duration_min.filter(|minutes| *minutes > 0)) {
            ("BAN" | "JAIL", None) => self.lang.get(&format!("{key}_for_good")).into_owned(),
            ("BAN" | "JAIL" | "TIMEOUT", Some(lasts)) => {
                format!("{} {}", self.lang.get(&key), minutes(lasts))
            }
            _ => self.lang.get(&key).into_owned(),
        }
    }

    /// `template` with `{user}`, `{tag}`, `{server}` and `{delay}` filled.
    pub fn filled(&self, template: &str, member: &Member, worn: &Worn<'_>, hit: &Hit) -> String {
        let after = hit.rule.as_ref().and_then(|rule| rule.escalate_after_min);
        let delay = after.map_or_else(
            || self.lang.get("defaults.tag_delay_none").into_owned(),
            minutes,
        );
        let server = worn.server_name.as_deref().unwrap_or(worn.server_id);
        template
            .replace("{user}", &format!("<@{}>", member.id()))
            .replace("{tag}", worn.tag)
            .replace("{server}", server)
            .replace("{delay}", &delay)
    }
}

/// `90 min`, `2 h`, `3 j`, as the bot writes them.
fn minutes(count: i32) -> String {
    match count {
        days if days % 1440 == 0 => format!("{} j", days / 1440),
        hours if hours % 60 == 0 => format!("{} h", hours / 60),
        _ => format!("{count} min"),
    }
}
