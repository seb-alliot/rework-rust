//! What the member was called, what they applied for, and the server of their tag.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
};

use base_database::data_server::data_server_of;
use base_discord::server_content::previews;
use base_discord_people::identities::{of_server, server_icon};
use base_writing::format::IsoDate;
use entities_measures::{discord_external_guild as known, member_profile_history as history};
use entities_questionnaires::recruitment_candidature as candidature;

const MOST_CHANGES: u64 = 100;
const ICON: u16 = 64;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Change {
    id: String,
    field: String,
    old_value: Option<String>,
    new_value: Option<String>,
    recorded_at: IsoDate,
}

/// Their former names and pictures, the latest first.
pub(super) async fn names_and_pictures(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Vec<Change>, DbErr> {
    let changes = search!(history::Entity =>
        GuildId eq data_id, UserId eq user_id, desc RecordedAt)
    .limit(MOST_CHANGES)
    .all(db)
    .await?;
    let changes = changes.into_iter().map(|change| Change {
        id: change.id,
        field: change.field,
        old_value: change.old_value,
        new_value: change.new_value,
        recorded_at: IsoDate(change.recorded_at),
    });
    Ok(changes.collect())
}

/// An application to the staff.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Candidature {
    id: String,
    status: &'static str,
    notes: String,
    created_at: IsoDate,
    data: Value,
    auto_rejected: bool,
    auto_reject_reason: Option<String>,
    rejection_reason: Option<String>,
    oral_result: Option<&'static str>,
    reapply_after: Option<IsoDate>,
}

pub(super) async fn candidatures(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Vec<Candidature>, DbErr> {
    let data_id = data_server_of(db, guild_id, candidature::Entity).await;
    let sent = search!(candidature::Entity =>
        GuildId eq data_id, DiscordId eq user_id, desc CreatedAt)
    .all(db)
    .await?;
    let sent = sent.into_iter().map(|sent| Candidature {
        id: sent.id,
        status: sent.status.db_value(),
        notes: sent.notes.unwrap_or_default(),
        created_at: IsoDate(sent.created_at),
        data: sent.data,
        auto_rejected: sent.auto_rejected,
        auto_reject_reason: sent.auto_reject_reason,
        rejection_reason: sent.rejection_reason,
        oral_result: sent.oral_result.map(|result| result.db_value()),
        reapply_after: sent.reapply_after.map(IsoDate),
    });
    Ok(sent.collect())
}

/// The name and the icon of a server the bot may not be in: from the bot, from what was
/// learned of it, else from the page Discord makes public.
pub(super) async fn server_named(
    db: &ADb,
    server_id: &str,
) -> Result<(Option<String>, Option<String>), DbErr> {
    if let Some((name, icon)) = of_server(server_id, ICON).await {
        return Ok((Some(name), icon));
    }
    let icon_of = |icon: Option<String>| icon.map(|icon| server_icon(server_id, &icon, ICON));
    let kept = search!(known::Entity => GuildId eq server_id)
        .first(db)
        .await?;
    if let Some(kept) = kept.filter(|kept| !kept.name.is_empty()) {
        return Ok((Some(kept.name), icon_of(kept.icon)));
    }
    // A server that isn't public says nothing.
    let shown = previews::recent(server_id).await.ok();
    let shown = shown.as_deref().and_then(Option::as_ref);
    Ok(shown.map_or((None, None), |shown| {
        (Some(shown.name.clone()), icon_of(shown.icon.clone()))
    }))
}
