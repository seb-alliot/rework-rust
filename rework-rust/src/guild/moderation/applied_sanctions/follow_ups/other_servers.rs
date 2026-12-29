//! The servers that asked to be told of the sanctions given on the others.
// Bot: sanctionService.ts, `propagateSanction`.
use runique::{prelude::*, utils::aliases::ADb};

use super::notices::kind_label;
use base_database::db::{now, read_column};
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::server::{self, Server},
};
use base_writing::format::iso_date;
use entities_sanctions::sanction;
use entities_servers::guild::{self, Column, Entity};
use guild_core::language;

const COLOR: u32 = 0xfee75c;

pub(super) async fn tell(db: &ADb, guild_id: &str, given: &sanction::Model) {
    if let Err(error) = tell_each(db, guild_id, given).await {
        tracing::warn!(%error, guild_id, "sanction non annoncée aux autres serveurs");
    }
}

async fn tell_each(db: &ADb, guild_id: &str, given: &sanction::Model) -> Result<(), DbErr> {
    let shares =
        read_column::<guild::Entity, bool>(db, Column::PropagateSanctions, (Column::Id, guild_id))
            .await?;
    if shares != Some(true) {
        return Ok(());
    }
    let others: Vec<(String, Option<String>, Option<String>)> = Entity::find()
        .select_only()
        .columns([Column::Id, Column::SanctionAlertChannelId, Column::Language])
        .filter(Column::Id.ne(guild_id))
        .filter(Column::SanctionSyncEnabled.eq(true))
        .filter(Column::SanctionAlertChannelId.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let source = server::server(guild_id).await.ok();
    let source = source.as_deref().and_then(Option::as_ref);
    let source = source.map_or(guild_id, |server| server.name.as_str());
    for (other_id, channel_id, chosen) in &others {
        let Some(channel_id) = channel_id else {
            continue;
        };
        let Ok(server) = server::server(other_id).await else {
            continue;
        };
        let has_channel = |server: &Server| server.channel(channel_id).is_some();
        if !(*server).as_ref().is_some_and(has_channel) {
            continue;
        }
        let lang = language::spoken(other_id, chosen.as_deref()).await;
        let text = |key: &str| {
            lang.get(&format!("bot.y5_sanctionService_{key}"))
                .into_owned()
        };
        let target = given.target_tag.as_deref().unwrap_or(&given.target_user_id);
        let reason = match given.reason.as_str() {
            "" => text("no_reason"),
            reason => reason.to_string(),
        };
        let embed = Embed {
            title: text("propagation_title"),
            description: Some(text("propagation_desc")),
            color: COLOR,
            fields: vec![
                (
                    text("field_user"),
                    format!("{target} (<@{}>)", given.target_user_id),
                    true,
                ),
                (
                    text("field_type"),
                    kind_label(&given.kind, lang).into_owned(),
                    true,
                ),
                (text("field_reason"), reason, false),
                (text("field_source"), source.to_string(), true),
            ],
            timestamp: iso_date(&now()),
            ..Embed::default()
        };
        if let Err(error) = post(channel_id, &Message::embed(embed)).await {
            tracing::debug!(%error, other_id, "sanction non annoncée sur un autre serveur");
        }
    }
    Ok(())
}
