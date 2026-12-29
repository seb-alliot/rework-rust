//! The event planned on Discord for an open lottery: it starts at the draw.
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use super::cover;
use base_database::db::now;
use base_discord::server_content::server;
use base_scheduling::background::run_in_background;
use entities_games::lottery::{ActiveModel, Column, Entity, Model};
use guild_core::mirrored_events::{self, Mirrored, Told};

const LASTS: TimeDelta = TimeDelta::hours(1);

async fn wanted(lottery: &Model) -> Option<Mirrored> {
    if lottery.status != "OPEN" {
        return None;
    }
    let server = server::server(&lottery.guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let channel_id = lottery.channel_id.as_deref();
    let channel = server.and_then(|server| server.channel(channel_id?));
    let told = Told {
        title: &lottery.title,
        description: Some(&lottery.description),
        guild_id: &lottery.guild_id,
        channel_id,
        channel_name: channel.map_or("", |channel| channel.name.as_str()),
        message_id: lottery.message_id.as_deref(),
    };
    Some(Mirrored {
        image: cover::of(lottery).await,
        ..Mirrored::leading_to(&told, lottery.ends_at, LASTS)
    })
}

/// Keeps the identifier of the planned event; `false` when the lottery changed meanwhile.
async fn keep(db: &ADb, lottery: &Model, planned_id: Option<String>) -> Result<bool, DbErr> {
    let known = match lottery.discord_event_id.as_deref() {
        Some(id) => Column::DiscordEventId.eq(id),
        None => Column::DiscordEventId.is_null(),
    };
    let kept = Entity::update_many()
        .set(ActiveModel {
            discord_event_id: Set(planned_id),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(lottery.id.as_str()))
        .filter(Column::Status.eq(lottery.status.as_str()))
        .filter(known)
        .exec(db)
        .await?;
    Ok(kept.rows_affected > 0)
}

/// Brings the planned event to what the lottery is now: made, moved or taken away.
pub(in crate::announcement) async fn follow(db: &ADb, lottery_id: &str) -> Result<(), DbErr> {
    let Some(lottery) = super::read(db, lottery_id).await? else {
        return Ok(());
    };
    let wanted = wanted(&lottery).await;
    let current = lottery.discord_event_id.as_deref();
    let of_lottery = &lottery;
    let save = |planned_id| keep(db, of_lottery, planned_id);
    mirrored_events::follow(&lottery.guild_id, current, wanted.as_ref(), save).await;
    Ok(())
}

/// The same aside: Discord limits events strictly, and the staff doesn't have to wait.
pub(crate) fn follow_aside(db: &ADb, lottery_id: &str) {
    let (db, lottery_id) = (db.clone(), lottery_id.to_string());
    run_in_background("événement planifié d'une loterie", async move {
        follow(&db, &lottery_id).await
    });
}
