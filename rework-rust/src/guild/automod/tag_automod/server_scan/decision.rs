//! What a member risks for the server tag they wear: the harshest of the rules and the
//! detections that touch it.
// Bot: tagRules.ts, `decideTag`; tagAutomodService.ts, `isExempt`.
use runique::prelude::*;

use super::{
    super::fleet,
    tag_likeness::{Aim, is_in_kept_lists, looks_like},
};
use crate::formulaires::tag_sanctions::{ACTIONS, MILDEST_ACTION};
use base_database::db::{now, read_column};
use base_discord::{
    rights::permissions::{MANAGE_GUILD, MANAGE_MESSAGES},
    server_content::server::{Member, Server},
};
use base_writing::format::created_at_of_id;
use entities_measures::discord_external_guild as known_server;
use entities_protection::{tag_automod_config as config, tag_automod_rule as rule};
use guild_core::network::data_server;

/// How many servers have to warn against another for it to be on the shared list.
const FEWEST_WARNINGS: usize = 3;

/// What the server decided about the tags.
pub struct Settings {
    pub config: config::Model,
    rules: Vec<(rule::Model, Aim)>,
    own_tag: Option<String>,
}

/// The answer to a tag.
#[derive(Clone)]
pub struct Hit {
    pub trigger: &'static str,
    pub action: &'static str,
    pub duration_min: Option<i32>,
    /// The rule that decided, `None` for a detection.
    pub rule: Option<rule::Model>,
}

impl Hit {
    fn new(trigger: &'static str, action: &str, duration_min: Option<i32>) -> Self {
        Self {
            trigger,
            action: known_action(action),
            duration_min,
            rule: None,
        }
    }

    /// The answer of a rule that isn't saved yet.
    pub fn tried(action: &str) -> Self {
        Self::new("RESCAN", action, None)
    }
}

/// The mildest one for an action nobody knows.
pub fn known_action(action: &str) -> &'static str {
    let known = ACTIONS.into_iter().find(|known| *known == action);
    known.unwrap_or(MILDEST_ACTION)
}

pub fn severity(action: &str) -> usize {
    let place = ACTIONS.iter().position(|known| *known == action);
    place.unwrap_or_default()
}

impl Settings {
    /// `None` for a server that never saved any.
    pub async fn of(engine: &AEngine, guild_id: &str) -> Result<Option<Self>, DbErr> {
        let db = &engine.db;
        let data_id = data_server(db, guild_id).await;
        let (config, rules, own_tag) = tokio::try_join!(
            search!(config::Entity => GuildId eq guild_id).first(db),
            search!(rule::Entity => GuildId eq data_id.as_str(), Enabled eq true, asc CreatedAt)
                .all(db),
            read_column::<known_server::Entity, Option<String>>(
                db,
                known_server::Column::Tag,
                (known_server::Column::GuildId, guild_id),
            ),
        )?;
        let now = now();
        let rules = rules
            .into_iter()
            .filter(|rule| rule.expires_at.is_none_or(|end| end > now))
            .filter_map(|rule| Aim::of(&rule).map(|aim| (rule, aim)));
        Ok(config.map(|config| Self {
            config,
            rules: rules.collect(),
            own_tag: own_tag.flatten(),
        }))
    }

    /// Whether nothing is ever done to the member: who runs the server, and who it
    /// exempts.
    pub fn spares(&self, server: &Server, member: &Member) -> bool {
        let config = &self.config;
        let users = config.exempt_user_ids.as_deref().unwrap_or_default();
        let roles = config.exempt_role_ids.as_deref().unwrap_or_default();
        server.is_owner(member)
            || server.grants(member, MANAGE_GUILD)
            || server.grants(member, MANAGE_MESSAGES)
            || users.iter().any(|id| id == member.id())
            || roles.iter().any(|id| member.has_role(id))
    }

    /// Among `servers`, those the shared list warns against; none when it isn't followed.
    pub async fn flagged(
        &self,
        engine: &AEngine,
        servers: &[&str],
    ) -> Result<HashSet<String>, DbErr> {
        if !self.config.shared_list_enabled {
            return Ok(HashSet::new());
        }
        let warnings = fleet::warnings_about(&engine.db, servers).await?;
        let flagged = warnings
            .into_iter()
            .filter(|(_, warnings)| *warnings >= FEWEST_WARNINGS);
        Ok(flagged.map(|(server, _)| server).collect())
    }

    /// What `user_id` risks for wearing `tag` of `server_id`. The tag of the server
    /// itself, and one it allows, cost nothing.
    pub fn decide(
        &self,
        user_id: &str,
        (server_id, tag): (&str, &str),
        is_flagged: bool,
    ) -> Option<Hit> {
        let config = &self.config;
        if server_id == config.guild_id {
            return None;
        }
        let youngest = now() - runique::chrono::TimeDelta::days(config.new_account_days.into());
        let is_recent = config.new_account_enabled
            && created_at_of_id(user_id).is_some_and(|created| created > youngest);
        let recent = || {
            Hit::new(
                "NEW_ACCOUNT",
                &config.new_account_action,
                config.new_account_duration_min,
            )
        };
        let touching = || {
            let rules = self.rules.iter();
            rules.filter(|(_, aim)| aim.touches(server_id, tag))
        };
        if touching().any(|(rule, _)| rule.effect == "ALLOW") {
            // Even an allowed tag may not excuse a brand new account.
            return (is_recent && config.new_account_scope == "ANY").then(recent);
        }

        let mut hits: Vec<Hit> = touching()
            .filter(|(rule, _)| rule.effect == "BLOCK")
            .map(|(rule, _)| Hit {
                rule: Some(rule.clone()),
                ..Hit::new("RESCAN", &rule.action, rule.duration_min)
            })
            .collect();
        if is_flagged {
            hits.push(Hit::new(
                "SHARED_LIST",
                &config.shared_list_action,
                config.shared_list_duration_min,
            ));
        }
        let followed = config.preset_categories.as_deref().unwrap_or_default();
        let excluded = config.preset_excluded.as_deref().unwrap_or_default();
        if is_in_kept_lists(tag, followed, excluded) {
            hits.push(Hit::new(
                "PRESET_LIST",
                &config.preset_action,
                config.preset_duration_min,
            ));
        }
        if config.allowlist_only {
            hits.push(Hit::new(
                "ALLOWLIST",
                &config.allowlist_action,
                config.allowlist_duration_min,
            ));
        }
        if is_recent {
            hits.push(recent());
        }
        let own_tag = self.own_tag.as_deref().unwrap_or_default();
        if config.impersonation_enabled && looks_like(own_tag, tag) {
            hits.push(Hit::new(
                "IMPERSONATION",
                &config.impersonation_action,
                config.impersonation_duration_min,
            ));
        }
        // The first of the harshest.
        hits.into_iter()
            .rev()
            .max_by_key(|hit| severity(hit.action))
    }
}
