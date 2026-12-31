//! Each word starts with the last letter of the one before, laid by somebody else.
use runique::{
    prelude::*,
    sea_orm::{TransactionTrait, TryInsertResult},
};

use super::{
    played::Played,
    words::{chained, letter_after},
};
use crate::scores::{Game, count_point};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
};
use entities_community_life::{
    fun_game_state::{ActiveModel, Column, Entity, Model},
    fun_word_chain_word as laid,
};

pub async fn play(played: &Played<'_>, starts_over: bool) -> Result<(), Failed> {
    let text = played.text();
    let Some(word) = chained(text) else {
        return Ok(());
    };
    let (db, guild_id) = (played.db(), played.guild_id);
    let before = guild_fun::games(db, guild_id).await?;
    let expected = letter_after(before.word_chain_last_word.as_deref());
    let is_twice = before.word_chain_last_user_id.as_ref() == Some(&played.user_id);
    if is_twice || expected.is_some_and(|letter| !word.starts_with(letter)) {
        return punish(played, &before, expected, is_twice, starts_over).await;
    }

    let row = laid::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        word: Set(word),
    };
    let laid_now = laid::Entity::insert_many([row])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    // Nobody remembers them all: the chain holds.
    if !matches!(laid_now, TryInsertResult::Inserted(1)) {
        let values = [("user", played.user.as_str()), ("word", text)];
        let why = said_with(played.lang().await, "fun_chain_repeated", &values);
        played.refuse(why).await;
        return Ok(());
    }
    let length = before.word_chain_length + 1;
    Entity::update_many()
        .set(ActiveModel {
            word_chain_last_word: Set(Some(text.to_string())),
            word_chain_last_user_id: Set(Some(played.user_id.clone())),
            word_chain_length: Set(length),
            word_chain_record: Set(before.word_chain_record.max(length)),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .exec(db)
        .await?;
    count_point(db, guild_id, &played.user_id, Game::WordChain).await?;
    played.react("✅").await;
    Ok(())
}

/// Starts the chain over, or only takes the message away, as the server chose.
async fn punish(
    played: &Played<'_>,
    before: &Model,
    expected: Option<char>,
    is_twice: bool,
    starts_over: bool,
) -> Result<(), Failed> {
    let lang = played.lang().await;
    let user = ("user", played.user.as_str());
    let reason = match (is_twice, starts_over) {
        (true, true) => said(lang, "y1_fun_chain_twice_formal"),
        (true, false) => said(lang, "y1_fun_chain_twice_casual"),
        (false, _) => {
            let letter: String = expected.into_iter().flat_map(char::to_uppercase).collect();
            said_with(lang, "y1_fun_chain_letter", &[("letter", &letter)])
        }
    };
    if !starts_over {
        let values = [user, ("reason", &reason)];
        played
            .refuse(said_with(lang, "y1_fun_chain_wrong", &values))
            .await;
        return Ok(());
    }

    let transaction = played.db().begin().await?;
    laid::Entity::delete_many()
        .filter(laid::Column::GuildId.eq(played.guild_id))
        .exec(&transaction)
        .await?;
    Entity::update_many()
        .set(ActiveModel {
            word_chain_last_word: Set(None),
            word_chain_last_user_id: Set(None),
            word_chain_length: Set(0),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(played.guild_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    played.react("❌").await;
    let count = before.word_chain_length.to_string();
    let record = before.word_chain_record.to_string();
    let values = [
        user,
        ("reason", &reason),
        ("count", &count),
        ("record", &record),
    ];
    let text = said_with(lang, "y1_fun_chain_broken", &values);
    played.reply(Message::text(text)).await;
    Ok(())
}
