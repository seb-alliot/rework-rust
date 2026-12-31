//! The roles that open the cell, given outside the bot: whoever manages the roles could
//! enter it unseen. The journal of the server tells each change, whoever makes it, the bot
//! included: one given by anybody but the owner is taken back, and each is told.
// Bot: events/wellbeingRoleWatch.ts.
use base_discord::{members::roles, server_content::server};
use base_memory::short_memory::ShortMemory;
use discord_shared::{checks::failures::Failed, language::said, module::Heard};
use guild_core::{journal, language};
use guild_wellbeing::{
    alerts::{self, Alert, MEMBERSHIP_CHANGE},
    listed,
};
use runique::prelude::*;
use twilight_model::{
    gateway::event::Event,
    guild::audit_log::{AffectedRole, AuditLogChange, AuditLogEventType},
};

use crate::config_of;

/// What was just taken back here: the journal tells it too, and it was already told.
static TAKEN_BACK: LazyLock<ShortMemory<()>> =
    LazyLock::new(|| ShortMemory::new(Duration::from_secs(60)));

pub async fn on_entry(heard: &Heard) -> Result<(), Failed> {
    let (Event::GuildAuditLogEntryCreate(entry), Some(guild_id)) = (&heard.event, &heard.guild_id)
    else {
        return Ok(());
    };
    if !matches!(entry.action_type, AuditLogEventType::MemberRoleUpdate) {
        return Ok(());
    }
    let Some(target_id) = entry.target_id.map(|id| id.to_string()) else {
        return Ok(());
    };
    let changed: Vec<(&AffectedRole, bool)> = entry
        .changes
        .iter()
        .flat_map(|change| match change {
            AuditLogChange::RoleAdded { new, .. } => with(new, true),
            AuditLogChange::RoleRemoved { new, .. } => with(new, false),
            _ => Vec::new(),
        })
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let db = &heard.engine.db;
    let Some(config) = config_of(db, guild_id).await? else {
        return Ok(());
    };
    let group_of = |role_id: &str| {
        let is_in = |roles: &Option<Vec<String>>| listed(roles).iter().any(|id| id == role_id);
        if is_in(&config.team_role_ids) {
            Some(("cellule", "group_team"))
        } else if is_in(&config.director_role_ids) {
            Some(("direction", "group_direction"))
        } else {
            None
        }
    };

    let author_id = entry.user_id.map(|id| id.to_string());
    for (role, is_added) in changed {
        let role_id = role.id.to_string();
        let Some((group, group_text)) = group_of(&role_id) else {
            continue;
        };
        let change = Change {
            guild_id,
            target_id: &target_id,
            role_id: &role_id,
        };
        if !is_added && change.is_own(author_id.as_deref()).await? {
            continue;
        }
        let is_taken_back = is_added && change.take_back(db, author_id.as_deref()).await?;

        let details = match (is_added, is_taken_back) {
            (false, _) => format!("Rôle de {group} retiré à {target_id}."),
            (true, false) => format!("Rôle de {group} donné à {target_id}."),
            (true, true) => format!(
                "Rôle de {group} donné à {target_id} — annulé : seul le propriétaire peut le donner."
            ),
        };
        note(db, guild_id, author_id.as_deref(), &details).await;

        let author = author_id.as_deref().map(alerts::mention);
        let author = author.unwrap_or_else(|| alerts::text_of("alert_unknown_author", &[]));
        let group = alerts::text_of(&format!("alert_{group_text}"), &[]);
        let text = match (is_added, is_taken_back) {
            (false, _) => "alert_membership_removed",
            (true, false) => "alert_membership_added",
            (true, true) => "alert_membership_reverted",
        };
        let target = alerts::mention(&target_id);
        let values = [
            ("author", &*author),
            ("target", &*target),
            ("group", &*group),
        ];
        let alert = Alert {
            event: MEMBERSHIP_CHANGE,
            actor_id: author_id.as_deref().unwrap_or_default(),
            text: alerts::text_of(text, &values),
            also_told: Vec::new(),
        };
        alerts::send(db, &config, alert);
    }
    Ok(())
}

fn with(roles: &[AffectedRole], is_added: bool) -> Vec<(&AffectedRole, bool)> {
    roles.iter().map(|role| (role, is_added)).collect()
}

/// A role of the cell given to a member, or taken from them.
struct Change<'a> {
    guild_id: &'a str,
    target_id: &'a str,
    role_id: &'a str,
}

impl Change<'_> {
    fn key(&self) -> String {
        format!("{}:{}:{}", self.guild_id, self.target_id, self.role_id)
    }

    /// Whether it is the role just taken back here.
    async fn is_own(&self, author_id: Option<&str>) -> Result<bool, Failed> {
        let key = self.key();
        if TAKEN_BACK.recall(&key).is_none() || author_id != Some(&*server::bot_id().await?) {
            return Ok(false);
        }
        TAKEN_BACK.forget(&key);
        Ok(true)
    }

    /// Takes the role back, unless the owner gave it. `false` when it stays: the alert
    /// must not reassure wrongly.
    async fn take_back(&self, db: &ADb, author_id: Option<&str>) -> Result<bool, Failed> {
        let server = server::server(self.guild_id).await?;
        let Some(server) = &*server else {
            return Ok(false);
        };
        if author_id.is_some_and(|id| server.belongs_to(id)) {
            return Ok(false);
        }
        TAKEN_BACK.keep(&self.key(), ());
        let lang = language::spoken_on(db, self.guild_id).await;
        let reason = said(lang, "x2_wellbeing_rolewatch_revert_reason");
        let taken = roles::take(self.guild_id, self.target_id, self.role_id, &reason).await;
        if let Err(error) = &taken {
            let role_id = self.role_id;
            tracing::error!(%error, role_id, "rôle de la cellule non retiré");
        }
        Ok(taken.is_ok())
    }
}

async fn note(db: &ADb, guild_id: &str, author_id: Option<&str>, details: &str) {
    let author = match author_id {
        Some(id) => {
            let member = server::member(guild_id, id).await.ok();
            let member = member.as_deref().and_then(Option::as_ref);
            let name = member.map_or(id, |member| member.user.username.as_str());
            format!("{name} ({id})")
        }
        None => "Auteur inconnu".to_owned(),
    };
    let entry = journal::Entry {
        module: "Suivi confidentiel",
        action: "Appartenance Cellule de suivi",
        details,
        kind: "Sécurité",
        channel_id: None,
    };
    let context = alerts::server_name(guild_id).await;
    if let Err(error) = journal::write(db, guild_id, author, entry, context).await {
        tracing::error!(%error, "changement d'un rôle de la cellule non journalisé");
    }
}
