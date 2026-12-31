//! The members count together, one number each.
use runique::prelude::*;

use super::{counting_status, played::Played};
use crate::scores::counting as scores;
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::requests::messages::{self, Message};
use base_writing::format::is_script_space;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
};
use entities_community_life::fun_game_state::{ActiveModel, Column, Entity, Model};
use guild_core::language::spoken_on;

enum Mistake {
    WrongNumber,
    TwiceInARow,
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|digit| digit.is_ascii_digit())
}

pub async fn play(played: &Played<'_>, starts_over: bool) -> Result<(), Failed> {
    let text = played.text();
    // Whatever else is said there isn't a move.
    if !is_number(text) {
        return Ok(());
    }
    let (db, guild_id) = (played.db(), played.guild_id);
    let before = guild_fun::games(db, guild_id).await?;
    let next = before.counting_current + 1;
    let mistake = if text.parse() != Ok(next) {
        Some(Mistake::WrongNumber)
    } else if before.counting_last_user_id.as_ref() == Some(&played.user_id) {
        Some(Mistake::TwiceInARow)
    } else {
        None
    };
    if let Some(mistake) = mistake {
        return punish(played, &before, &mistake, starts_over).await;
    }

    let moved_on = Entity::update_many()
        .set(ActiveModel {
            counting_current: Set(next),
            counting_last_user_id: Set(Some(played.user_id.clone())),
            counting_last_message_id: Set(Some(played.message_id.clone())),
            counting_updated_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        // The dashboard may have started the count again meanwhile.
        .filter(Column::CountingCurrent.eq(before.counting_current))
        .exec(db)
        .await?;
    if moved_on.rows_affected == 0 {
        let values = [("user", played.user.as_str())];
        let why = said_with(played.lang().await, "y1_fun_counting_too_slow", &values);
        played.refuse(why).await;
        return Ok(());
    }

    scores::count_success(db, guild_id, &played.user_id, next).await?;
    let counted = BusinessEvent::CountingCounted {
        channel_id: played.channel_id.clone(),
        user_id: played.user_id.clone(),
        before: before.counting_current.into(),
        after: next.into(),
    };
    announce(guild_id, &counted);
    counting_status::wait_again(played);
    played.react("✅").await;
    if next % 100 == 0 {
        played.react("🎉").await;
        played.react("💯").await;
        let number = next.to_string();
        let values = [("number", number.as_str())];
        let text = said_with(played.lang().await, "y1_fun_counting_milestone", &values);
        played.say(text).await;
    } else if next % 10 == 0 {
        played.react("⭐").await;
    }
    Ok(())
}

/// Starts the count over, or only takes the message away, as the server chose.
async fn punish(
    played: &Played<'_>,
    before: &Model,
    mistake: &Mistake,
    starts_over: bool,
) -> Result<(), Failed> {
    let (db, guild_id) = (played.db(), played.guild_id);
    scores::count_mistake(db, guild_id, &played.user_id).await?;
    counting_status::wait_again(played);
    let lang = played.lang().await;
    let reached = before.counting_current;
    if !starts_over {
        let text = match mistake {
            Mistake::WrongNumber => "y1_fun_counting_wrong",
            Mistake::TwiceInARow => "y1_fun_counting_twice",
        };
        let next = (reached + 1).to_string();
        let values = [("user", played.user.as_str()), ("next", &next)];
        played.refuse(said_with(lang, text, &values)).await;
        return Ok(());
    }

    Entity::update_many()
        .set(ActiveModel {
            counting_current: Set(0),
            counting_last_user_id: Set(None),
            counting_last_message_id: Set(None),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .exec(db)
        .await?;
    let broken = BusinessEvent::CountingBroken {
        channel_id: played.channel_id.clone(),
        user_id: played.user_id.clone(),
        count: reached.into(),
    };
    announce(guild_id, &broken);
    played.react("❌").await;
    let text = match mistake {
        Mistake::WrongNumber => {
            let count = reached.to_string();
            let values = [("user", played.user.as_str()), ("count", &count)];
            said_with(lang, "y1_fun_counting_wrong_reset", &values)
        }
        Mistake::TwiceInARow => said(lang, "y1_fun_counting_twice_reset"),
    };
    played.reply(Message::text(text)).await;
    Ok(())
}

/// Recalls the count when its last number was edited into `content`, or deleted: who comes
/// next would be wrong. Once for each number.
pub async fn recall_if_changed(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    message_id: &str,
    content: Option<&str>,
) -> Result<(), Failed> {
    let count = Entity::find_by_id(guild_id)
        .select_only()
        .column(Column::CountingCurrent)
        .filter(Column::CountingLastMessageId.eq(message_id))
        .into_tuple::<i32>()
        .one(db)
        .await?;
    let Some(count) = count else {
        return Ok(());
    };
    // Discord tells an edition for a message only pinned too.
    let is_the_same = content.is_some_and(|content| {
        let content = content.trim_matches(is_script_space);
        is_number(content) && content.parse() == Ok(count)
    });
    if is_the_same {
        return Ok(());
    }
    let recalled = Entity::update_many()
        .set(ActiveModel {
            counting_last_message_id: Set(None),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::CountingLastMessageId.eq(message_id))
        .exec(db)
        .await?;
    if recalled.rows_affected == 0 {
        return Ok(());
    }
    let (count, next) = (count.to_string(), (count + 1).to_string());
    let values = [("count", count.as_str()), ("next", &next)];
    let text = said_with(
        spoken_on(db, guild_id).await,
        "fun_counting_tampered",
        &values,
    );
    if let Err(error) = messages::post(channel_id, &Message::text(text)).await {
        tracing::debug!(%error, guild_id, "rappel du comptage refusé");
    }
    Ok(())
}
