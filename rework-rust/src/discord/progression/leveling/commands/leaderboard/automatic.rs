//! Writing the ranking again every hour in a channel: the TypeScript bot does it, from
//! what is noted here.
use runique::prelude::*;

use super::{super::signed, Asked};
use base_database::db::create_or_change;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
};
use entities_progression::auto_leaderboard::{ActiveModel, Column, Entity};

/// `message_id` is the ranking just shown: the one written again.
pub(super) async fn change(
    asked: &Asked<'_>,
    is_wanted: bool,
    message_id: String,
) -> Result<(), Failed> {
    let call = asked.call;
    if !call.is_privileged {
        let denied = said(call.lang, "c5_leaderboard_perm_denied");
        call.follow_up_privately(&signed(":error:", &denied).await)
            .await?;
        return Ok(());
    }
    let Some(channel_id) = call.channel_ids.first() else {
        return Ok(());
    };
    let text = if is_wanted {
        note(asked, channel_id, message_id).await?;
        "c5_leaderboard_autorefresh_enabled"
    } else {
        Entity::delete_many()
            .filter(Column::GuildId.eq(asked.guild_id))
            .filter(Column::ChannelId.eq(channel_id.as_str()))
            .filter(Column::Kind.eq(asked.kind.name()))
            .exec(&call.engine.db)
            .await?;
        "c5_leaderboard_autorefresh_disabled"
    };
    let told = said_with(call.lang, text, &[("type", asked.kind.name())]);
    call.follow_up_privately(&signed(":success:", &told).await)
        .await?;
    Ok(())
}

async fn note(asked: &Asked<'_>, channel_id: &str, message_id: String) -> Result<(), DbErr> {
    let style = if asked.is_text { "embed" } else { "image" };
    let row = ActiveModel {
        guild_id: Set(asked.guild_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        kind: Set(asked.kind.name().to_string()),
        message_id: Set(Some(message_id)),
        style: Set(style.to_string()),
        period_days: Set(i32::try_from(asked.days).unwrap_or(i32::MAX)),
        enabled: Set(true),
        ..Default::default()
    };
    let key = [Column::GuildId, Column::ChannelId, Column::Kind];
    create_or_change(&asked.call.engine.db, row, &key).await?;
    Ok(())
}
