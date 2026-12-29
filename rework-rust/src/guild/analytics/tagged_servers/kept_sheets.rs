//! What was learned of the servers, kept for the next readings.
use std::time::Duration;

use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::OnConflict;

use super::described::{Described, described};
use base_database::db::{create_or_change, now, set_if_present};
use base_discord::server_content::previews::Preview;
use entities_measures::{discord_asset_source as asset, discord_external_guild as known};

/// Discord isn't waited for longer by the list of the tags; it still answers
/// for the next reading.
const PATIENCE: Duration = Duration::from_secs(2);

/// Keeps what was just learned, with the emojis and the stickers Discord shows:
/// they tell where those posted here come from.
pub(super) async fn keep(
    db: &ADb,
    server_id: &str,
    described: &Described,
    preview: Option<&Preview>,
) -> Result<(), DbErr> {
    let count = |count: Option<i64>| count.and_then(|count| i32::try_from(count).ok());
    let now = now();
    let row = known::ActiveModel {
        guild_id: Set(server_id.to_string()),
        name: Set(described.name.clone().unwrap_or_default()),
        icon: Set(described.icon.clone()),
        description: Set(described.description.clone()),
        member_count: Set(count(described.member_count)),
        online_count: Set(count(described.online_count)),
        source: Set(described.source.clone()),
        bot_present: set_if_present(described.bot_present.then_some(true)),
        last_seen_at: Set(now),
        resolved_at: Set(now),
        ..Default::default()
    };
    let key = [known::Column::GuildId];
    let Some(preview) = preview else {
        create_or_change(db, row, &key).await?;
        return Ok(());
    };

    let emojis = preview.emojis.iter().map(|emoji| {
        let animated = emoji.animated;
        (&emoji.id, "emoji", &emoji.name, animated)
    });
    let stickers = preview
        .stickers
        .iter()
        .map(|sticker| (&sticker.id, "sticker", &sticker.name, false));
    let assets: Vec<asset::ActiveModel> = emojis
        .chain(stickers)
        .map(|(id, kind, name, animated)| asset::ActiveModel {
            id: Set(id.clone()),
            kind: Set(kind.to_string()),
            name: Set(Some(name.clone())),
            animated: Set(animated),
            source_guild_id: Set(Some(server_id.to_string())),
            source_guild_name: Set(Some(preview.name.clone())),
            source_guild_icon: Set(preview.icon.clone()),
            status: Set("resolved".to_string()),
            checked_at: Set(Some(now)),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        })
        .collect();
    let ids: Vec<String> = emojis_and_stickers(preview);
    let saving = db.begin().await?;
    create_or_change(&saving, row, &key).await?;
    if !assets.is_empty() {
        asset::Entity::insert_many(assets)
            .on_conflict(
                OnConflict::column(asset::Column::Id)
                    .do_nothing()
                    .to_owned(),
            )
            .exec_without_returning(&saving)
            .await?;
        // Those already seen learn where they come from.
        asset::Entity::update_many()
            .set(asset::ActiveModel {
                source_guild_id: Set(Some(server_id.to_string())),
                source_guild_name: Set(Some(preview.name.clone())),
                source_guild_icon: Set(preview.icon.clone()),
                status: Set("resolved".to_string()),
                checked_at: Set(Some(now)),
                updated_at: Set(now),
                ..Default::default()
            })
            .filter(asset::Column::Id.is_in(ids))
            .filter(asset::Column::Status.ne("resolved"))
            .exec(&saving)
            .await?;
    }
    saving.commit().await
}

fn emojis_and_stickers(preview: &Preview) -> Vec<String> {
    let emojis = preview.emojis.iter().map(|emoji| emoji.id.clone());
    let stickers = preview.stickers.iter().map(|sticker| sticker.id.clone());
    emojis.chain(stickers).collect()
}

/// Reads on Discord the servers of `unknown`, which are waited for a moment, then
/// those of `old`, for the next reading.
pub(super) async fn learn(engine: &AEngine, unknown: Vec<String>, old: Vec<String>) {
    if unknown.is_empty() && old.is_empty() {
        return;
    }
    let is_awaited = !unknown.is_empty();
    let (told, all_known) = tokio::sync::oneshot::channel();
    let engine = engine.clone();
    tokio::spawn(async move {
        learn_all(&engine.db, &unknown).await;
        // Nobody waits any more when it took too long.
        let _ = told.send(());
        learn_all(&engine.db, &old).await;
    });
    if is_awaited {
        // Past it, the list shows the servers without their name.
        let _ = tokio::time::timeout(PATIENCE, all_known).await;
    }
}

async fn learn_all(db: &ADb, ids: &[String]) {
    for id in ids {
        if let Err(error) = described(db, id).await {
            tracing::warn!(%error, server_id = id, "fiche de serveur non gardée");
        }
    }
}
