//! A temporary channel as Discord has it, and the rules written on it.
pub mod bot;
pub mod held;
pub mod locking;
pub mod roles_let_in;
pub mod staff;
pub mod visibility;

use base_discord::{
    DiscordError,
    requests::changes::Target,
    server_content::{
        channel_changes::{ChannelSettings, settings_of},
        channel_rules::{self, RuleChange},
        server::{bot_id, kind},
    },
};
use guild_temp_voice::rights::{ChannelRules, Rule, Said};
use runique::prelude::tracing;

/// The rules a category gave its channels at their birth.
#[derive(Clone)]
pub struct Category {
    pub id: String,
    pub rules: Vec<Rule>,
}

impl Category {
    /// `None` when it is gone, or isn't a category.
    pub async fn read(category_id: &str) -> Result<Option<Self>, DiscordError> {
        match settings_of(category_id).await {
            Ok(found) if found.kind == Some(kind::CATEGORY) => Ok(Some(Self {
                id: category_id.to_string(),
                rules: rules_in(&found),
            })),
            Ok(_) | Err(DiscordError::Refused(404)) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

fn rules_in(settings: &ChannelSettings) -> Vec<Rule> {
    settings.rules.iter().flatten().map(Rule::from).collect()
}

/// The channel, read once and followed through what is written on it: a rule written twice
/// in a row starts from what the first writing left. To use within its turn.
pub struct OnDiscord {
    pub id: String,
    pub name: String,
    /// 0 for any number.
    pub seats: u32,
    pub rules: ChannelRules,
    pub category: Option<Category>,
}

impl OnDiscord {
    pub async fn read(guild_id: &str, channel_id: &str) -> Result<Self, DiscordError> {
        let settings = settings_of(channel_id).await?;
        let category = match &settings.parent_id {
            Some(category_id) => Category::read(category_id).await?,
            None => None,
        };
        Self::of(guild_id, channel_id, settings, category).await
    }

    /// The same for a channel of a category already read, `None` when it isn't in it.
    pub async fn read_in(
        category: &Category,
        guild_id: &str,
        channel_id: &str,
    ) -> Result<Option<Self>, DiscordError> {
        let settings = settings_of(channel_id).await?;
        if settings.parent_id.as_deref() != Some(&category.id) {
            return Ok(None);
        }
        let category = Some(category.clone());
        let channel = Self::of(guild_id, channel_id, settings, category).await?;
        Ok(Some(channel))
    }

    async fn of(
        guild_id: &str,
        channel_id: &str,
        settings: ChannelSettings,
        category: Option<Category>,
    ) -> Result<Self, DiscordError> {
        Ok(Self {
            id: channel_id.to_string(),
            rules: ChannelRules {
                guild_id: guild_id.to_string(),
                bot_id: bot_id().await?,
                rules: rules_in(&settings),
            },
            seats: settings.user_limit.unwrap_or(0),
            name: settings.name.unwrap_or_default(),
            category,
        })
    }

    /// What the category says of a role or a member by name.
    pub fn in_category(&self, id: &str) -> Said {
        let mut rules = self.category.iter().flat_map(|category| &category.rules);
        let rule = rules.find(|rule| rule.id == id);
        rule.map_or((0, 0), |rule| (rule.allow, rule.deny))
    }

    pub fn everyone_in_category(&self) -> Said {
        self.in_category(&self.rules.guild_id)
    }

    pub fn has_rule_about(&self, id: &str) -> bool {
        self.rules.rules.iter().any(|rule| rule.id == id)
    }

    /// Changes what the channel says of `target`; nothing is asked when it says so already.
    pub async fn write(
        &mut self,
        target: Target<'_>,
        change: RuleChange,
    ) -> Result<(), DiscordError> {
        const NO_REASON: &str = "";

        let now = self.rules.of(target.id());
        let (allow, deny) = change.over(now);
        if (allow, deny) == now {
            return Ok(());
        }
        channel_rules::change(&self.id, target, now, change, NO_REASON).await?;
        let rules = &mut self.rules.rules;
        if let Some(rule) = rules.iter_mut().find(|rule| rule.id == target.id()) {
            (rule.allow, rule.deny) = (allow, deny);
        } else {
            rules.push(Rule {
                id: target.id().to_string(),
                is_about_role: matches!(target, Target::Role(_)),
                allow,
                deny,
            });
        }
        Ok(())
    }

    /// [`Self::write`] where a refusal stops nothing: whether it is written. Only then may
    /// where the right comes from be remembered.
    pub async fn try_to_write(&mut self, target: Target<'_>, change: RuleChange) -> bool {
        let written = self.write(target, change).await;
        if let Err(error) = &written {
            let (channel_id, about) = (&self.id, target.id());
            tracing::warn!(%error, channel_id, about, "règle du salon vocal refusée");
        }
        written.is_ok()
    }
}
