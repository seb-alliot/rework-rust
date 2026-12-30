//! A drop falls: what it holds is drawn, then announced with its button.
use runique::prelude::*;

use super::{
    super::settings::{ITEM, ShownKind, ShownServerSettings, shown_kind},
    chance,
    items::{self, Item},
    look,
    modes::Mode,
};
use base_database::db::now;
use base_discord::{
    requests::messages::{Mentions, post_or_why, remove},
    server_content::channels,
};
use base_web::response::Failure;
use entities_games::{
    drop::{ActiveModel, Column, Entity},
    drop_config, rpg_item,
};
use guild_core::{language, network::data_server_of};

pub(super) async fn publish(
    db: &ADb,
    data_id: &str,
    server: &ShownServerSettings<'_>,
    config: &drop_config::Model,
    mode: Mode,
    channel_id: &str,
) -> Result<(), Failure> {
    let (guild_id, kind) = (config.guild_id.as_str(), config.kind.as_str());
    let settings = shown_kind(config);
    if channels::to_write_in(guild_id, channel_id).await?.is_none() {
        tracing::warn!(guild_id, kind, channel_id, "salon du drop injoignable");
        return Ok(());
    }
    // Drawn now and kept with the drop: the message names it, and a click can't change it.
    let item = if kind == ITEM {
        let Some(item) = drawn_item(db, guild_id, &settings).await? else {
            tracing::warn!(guild_id, "aucun objet à donner pour ce drop");
            return Ok(());
        };
        Some(item)
    } else {
        None
    };

    let jackpot = kind != ITEM && chance::is_jackpot(server)?;
    let mut amount = chance::amount(mode.amounts(&settings))?;
    if jackpot {
        amount = chance::jackpot_of(amount, server);
    }
    let row = ActiveModel {
        guild_id: Set(data_id.to_string()),
        config_id: Set(config.id.clone()),
        kind: Set(kind.to_string()),
        item_id: Set(item.as_ref().map(|item| item.id.clone())),
        mode: Set(mode.name().to_string()),
        channel_id: Set(channel_id.to_string()),
        amount: Set(amount),
        jackpot: Set(jackpot),
        max_claims: Set(mode.most_claims(&settings)),
        expires_at: Set(now() + mode.lasts(&settings, server.drop_lifetime_minutes)),
        delete_after_minutes: Set(server.drop_delete_after_minutes),
        ..Default::default()
    };
    let drop = row.insert(db).await?;

    let lang = language::spoken_on(db, guild_id).await;
    let mut message = look::open(&drop, lang, item.as_ref().map(|item| item.label.as_str()));
    let role_id = server.drop_mention_role_id;
    if let Some(role_id) = role_id.filter(|_| jackpot || !server.drop_mention_jackpot_only) {
        message.content = Some(format!("<@&{role_id}>"));
        message = message.notifying(Mentions::of_role(role_id));
    }
    let message_id = match post_or_why(channel_id, &message).await {
        Ok(message_id) => message_id,
        Err(refusal) => {
            let why = refusal.in_full();
            tracing::error!(why, guild_id, kind, channel_id, "drop non publié");
            // Without a message, nobody could ever click on it.
            Entity::delete_by_id(drop.id.as_str()).exec(db).await?;
            return Ok(());
        }
    };
    let named = Entity::update_many()
        .set(ActiveModel {
            message_id: Set(Some(message_id.clone())),
            ..Default::default()
        })
        .filter(Column::Id.eq(drop.id.as_str()))
        .exec(db)
        .await?;
    if named.rows_affected == 0 {
        // Its settings were deleted meanwhile, and the drop with them.
        remove(channel_id, &message_id, "").await?;
        return Ok(());
    }
    let mode = mode.name();
    tracing::info!(guild_id, kind, mode, jackpot, amount, "drop publié");
    Ok(())
}

async fn drawn_item(
    db: &ADb,
    guild_id: &str,
    settings: &ShownKind<'_>,
) -> Result<Option<Item>, DbErr> {
    let item_ids: Vec<&str> = settings.items.iter().map(|item| item.item_id).collect();
    let data_id = data_server_of(db, guild_id, rpg_item::Entity).await;
    let items = items::worth_giving(db, guild_id, &data_id, &item_ids).await?;
    let weight_of = |id: &str| {
        let listed = settings.items.iter().find(|listed| listed.item_id == id);
        listed.map_or(1, |listed| listed.weight)
    };
    let items = items.into_iter().map(|item| {
        let weight = weight_of(&item.id);
        (item, weight)
    });
    chance::weighed(items.collect())
}
