//! The role of their tier, on one member.
use runique::{prelude::*, utils::aliases::ADb};

use crate::change_settings::tied_roles;
use base_discord::{
    DiscordError,
    members::roles,
    server_content::server::{self, Member},
};
use entities_progression::ranked_config;

#[derive(Clone, Copy, PartialEq)]
pub enum Outcome {
    Unchanged,
    Changed,
    /// Discord refused: most often a role placed above the bot's.
    Refused,
}

/// The roles a server gives its tiers.
pub struct TierRoles {
    /// As `(tier, role)`.
    by_tier: Vec<(String, String)>,
    /// Whether a member loses the role of the tier they left.
    is_exclusive: bool,
}

impl TierRoles {
    /// `None` when the tiers give no role.
    pub async fn given(
        db: &ADb,
        guild_id: &str,
        settings: Option<&ranked_config::Model>,
    ) -> Result<Option<Self>, DbErr> {
        let Some(settings) = settings.filter(|settings| settings.tier_roles_enabled) else {
            return Ok(None);
        };
        let by_tier = tied_roles(db, guild_id).await?;
        Ok((!by_tier.is_empty()).then_some(Self {
            by_tier,
            is_exclusive: settings.tier_roles_exclusive,
        }))
    }

    /// Leaves the member with the role of the tier `tier_key`.
    pub async fn give(&self, guild_id: &str, member: &Member, tier_key: &str) -> Outcome {
        let tied = self.by_tier.iter().find(|(tier, _)| tier == tier_key);
        let wanted = tied.map(|(_, role_id)| role_id.as_str());
        let given = wanted.filter(|role_id| !member.has_role(role_id));
        let others = self.by_tier.iter().map(|(_, role_id)| role_id.as_str());
        let taken: Vec<&str> = others
            .filter(|role_id| self.is_exclusive && Some(*role_id) != wanted)
            .filter(|role_id| member.has_role(role_id))
            .collect();
        if given.is_none() && taken.is_empty() {
            return Outcome::Unchanged;
        }
        let user_id = member.id();
        // Apart: a role the bot can't take must not keep the new one from being given.
        let mut outcome = Outcome::Changed;
        let nothing: &[&str] = &[];
        for (given, taken) in [(nothing, taken.as_slice()), (given.as_slice(), nothing)] {
            if given.is_empty() && taken.is_empty() {
                continue;
            }
            if let Err(error) = roles::give_and_take(guild_id, user_id, given, taken, "").await {
                tracing::warn!(%error, guild_id, user_id, "rôles de palier non mis à jour");
                outcome = Outcome::Refused;
            }
        }
        outcome
    }

    /// The same for a member known by their identifier; nothing for who left.
    pub async fn give_to(
        &self,
        guild_id: &str,
        user_id: &str,
        tier_key: &str,
    ) -> Result<Outcome, DiscordError> {
        Ok(match server::ask_member(guild_id, user_id).await? {
            Some(member) => self.give(guild_id, &member, tier_key).await,
            None => Outcome::Unchanged,
        })
    }

    /// The same for who has nothing to answer: what fails goes to the log.
    pub async fn give_or_log(&self, guild_id: &str, user_id: &str, tier_key: &str) -> Outcome {
        self.give_to(guild_id, user_id, tier_key)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, guild_id, user_id, "membre illisible, rôles inchangés");
                Outcome::Unchanged
            })
    }
}
