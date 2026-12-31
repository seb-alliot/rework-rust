//! The quarantines for a time.
// Bot: jailService.ts, `processJailReleases`.
use runique::prelude::*;

use super::AT_ONCE;
use crate::applied_sanctions::jail::{Release, Source, release};
use base_database::db::now;
use entities_protection::member_jail as jail;
use entities_sanctions::sanction;

pub(super) struct Due {
    /// The server the member is held on.
    pub(super) guild_id: String,
    /// The one whose record has it.
    data_id: String,
    user_id: String,
    source: String,
}

/// The first to end first.
pub(super) async fn due(db: &ADb) -> Result<Vec<Due>, DbErr> {
    let held: Vec<(String, String, String, Option<String>)> =
        search!(jail::Entity => ReleaseAt lte now(), asc ReleaseAt)
            .into_select()
            .select_only()
            .columns([
                jail::Column::GuildId,
                jail::Column::UserId,
                jail::Column::Source,
                jail::Column::SanctionId,
            ])
            .into_tuple()
            .all(db)
            .await?;
    if held.is_empty() {
        return Ok(Vec::new());
    }
    let sanction_ids: Vec<&str> = held
        .iter()
        .filter_map(|(_, _, _, sanction_id)| sanction_id.as_deref())
        .collect();
    // A quarantine doesn't say where it was given: its sanction does.
    let origins: HashMap<String, String> = search!(sanction::Entity => Id in (sanction_ids))
        .into_select()
        .select_only()
        .columns([sanction::Column::Id, sanction::Column::OriginGuildId])
        .filter(sanction::Column::OriginGuildId.is_not_null())
        .into_tuple::<(String, String)>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    let due = held
        .into_iter()
        .map(|(data_id, user_id, source, sanction_id)| Due {
            guild_id: sanction_id
                .and_then(|id| origins.get(&id).cloned())
                .unwrap_or_else(|| data_id.clone()),
            data_id,
            user_id,
            source,
        });
    Ok(due.collect())
}

pub(super) async fn release_due(db: &ADb, servers: &[&str]) -> Result<(), DbErr> {
    let waiting = due(db).await?.into_iter();
    let here = waiting.filter(|due| servers.contains(&due.guild_id.as_str()));
    for due in here.take(AT_ONCE as usize) {
        let note = if due.source == Source::AccountAge.name() {
            "Âge du compte atteint, quarantaine levée."
        } else {
            "Quarantaine expirée et levée automatiquement."
        };
        let end = Release {
            note,
            reason_on_discord: None,
        };
        let (guild_id, user_id) = (due.guild_id.as_str(), due.user_id.as_str());
        if let Err(error) = release(db, guild_id, &due.data_id, user_id, end).await {
            tracing::error!(?error, guild_id, user_id, "quarantaine échue non levée");
        }
    }
    Ok(())
}
