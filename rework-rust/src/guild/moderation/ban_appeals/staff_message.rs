//! The message of an appeal where the staff reads them: published, then written again.
use runique::{prelude::*, utils::aliases::ADb};

use super::{server_rules::ServerRules, staff_card::card};
use base_discord::{
    requests::messages::{edit, is_there, post},
    server_content::channels,
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use entities_sanctions::{
    ban_appeal::{ActiveModel, BanAppealStatus, Model},
    ban_appeal_sanction::{self as contested, Model as Contested},
};
use entities_team::staff_server_link as link;
use guild_core::language;

/// Where the staff handles the appeals.
pub(super) fn staff_page() -> String {
    format!("{}/security/sanctions/appeals", SETTINGS.dashboard_url)
}

/// The sanctions the appeal contests, in the order they were picked.
pub(super) async fn items_of(db: &ADb, appeal_id: &str) -> Result<Vec<Contested>, DbErr> {
    search!(contested::Entity => AppealId eq appeal_id, asc CreatedAt)
        .all(db)
        .await
}

/// Writes the appeal where the staff reads them. The appeal is taken without it: what
/// fails is logged.
pub(super) async fn publish(
    db: &ADb,
    guild_id: &str,
    rules: &ServerRules,
    appeal: &Model,
    items: &[Contested],
) {
    let Some(channel_id) = rules.staff_channel() else {
        return;
    };
    let published = async {
        if !is_of_staff(db, guild_id, channel_id).await? {
            tracing::warn!(guild_id, channel_id, "salon des appels introuvable");
            return Ok(());
        }
        let lang = language::spoken_on(db, guild_id).await;
        let message_id = post(channel_id, &card(appeal, items, lang)).await?;
        ActiveModel {
            id: Set(appeal.id.clone()),
            staff_channel_id: Set(Some(channel_id.to_string())),
            staff_message_id: Set(Some(message_id)),
            ..Default::default()
        }
        .update(db)
        .await?;
        Ok::<_, Failure>(())
    };
    if let Err(error) = published.await {
        let appeal_id = &appeal.id;
        tracing::error!(?error, appeal_id, "appel non annoncé au staff");
    }
}

/// Whether the channel is on the server, or on the one its staff works on.
async fn is_of_staff(db: &ADb, guild_id: &str, channel_id: &str) -> Result<bool, Failure> {
    let Some(channel) = channels::read(channel_id).await? else {
        return Ok(false);
    };
    let Some(place) = channel.guild_id.as_deref() else {
        return Ok(false);
    };
    if !channel.takes_messages() {
        return Ok(false);
    }
    if place == guild_id {
        return Ok(true);
    }
    let linked = search!(link::Entity => MainGuildId eq guild_id, StaffGuildId eq place)
        .count(db)
        .await?;
    Ok(linked > 0)
}

/// Writes the message of the staff again, after a verdict or an answer.
pub(super) async fn refresh(db: &ADb, guild_id: &str, appeal: &Model) {
    let (Some(channel_id), Some(message_id)) = (
        appeal.staff_channel_id.as_deref(),
        appeal.staff_message_id.as_deref(),
    ) else {
        return;
    };
    let refreshed = async {
        if !is_there(channel_id, message_id).await? {
            return Ok(());
        }
        let items = items_of(db, &appeal.id).await?;
        let lang = language::spoken_on(db, guild_id).await;
        edit(channel_id, message_id, &card(appeal, &items, lang)).await?;
        Ok::<_, Failure>(())
    };
    if let Err(error) = refreshed.await {
        let appeal_id = &appeal.id;
        tracing::warn!(?error, appeal_id, "message d'un appel non mis à jour");
    }
}

/// Whether the staff still has to decide.
pub(super) fn is_open(status: &BanAppealStatus) -> bool {
    matches!(
        status,
        BanAppealStatus::Pending | BanAppealStatus::NeedsInfo
    )
}
