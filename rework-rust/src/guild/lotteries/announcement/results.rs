//! What is said under the announcement of a lottery once it is drawn: its winners, or
//! the new one of a prize drawn again.
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use super::{Words, channel_of};
use crate::stored;
use base_bot::told::{
    after_write::{LOTTERY_WHEEL, tell_bot_about},
    business_events::{BusinessEvent, announce},
};
use base_discord::requests::messages::{self, Mentions, Message, Reply};
use entities_games::{lottery::Model, lottery_winner as winner};
use guild_core::language;

/// The words that name what `winners` won.
async fn words_for(db: &ADb, lottery: &Model, winners: &[winner::Model]) -> Result<Words, DbErr> {
    let lang = language::spoken_on(db, &lottery.guild_id).await;
    let prizes: Vec<_> = winners
        .iter()
        .filter_map(|winner| stored::prize(&winner.prize))
        .collect();
    Words::read(db, &lottery.guild_id, lang, &[], &prizes).await
}

/// Answers `content` under the announcement; only `winners` are notified. Gives the
/// channel and the message.
async fn answer_under(
    lottery: &Model,
    winners: &[winner::Model],
    content: String,
) -> Option<(String, String)> {
    let channel = channel_of(lottery).await?;
    let mut message = Message::text(content).notifying(Mentions::Only {
        users: winners.iter().map(|won| won.user_id.clone()).collect(),
        roles: Vec::new(),
    });
    message.reply_to = lottery.message_id.clone().map(|message_id| Reply {
        message_id,
        must_exist: false,
    });
    match messages::post(&channel.id, &message).await {
        Ok(message_id) => Some((channel.id, message_id)),
        Err(error) => {
            tracing::warn!(%error, lottery = %lottery.id, "résultat de la loterie non annoncé");
            None
        }
    }
}

/// Tells the automations of the server who won, and what.
fn tell_winners(lottery: &Model, winners: &[winner::Model], words: &Words) {
    for won in winners {
        let event = BusinessEvent::LotteryWinner {
            lottery_id: lottery.id.clone(),
            title: lottery.title.clone(),
            user_id: won.user_id.clone(),
            rank: won.rank.into(),
            prize: words.won_by(won).unwrap_or_default(),
        };
        announce(&lottery.guild_id, &event);
    }
}

/// The results of a lottery just drawn. Its wheel comes after: the bot draws it.
pub(crate) async fn announce_all(
    db: &ADb,
    lottery: &Model,
    winners: &[winner::Model],
) -> Result<(), DbErr> {
    let words = words_for(db, lottery, winners).await?;
    let title = [("title", lottery.title.as_str())];
    let content = if winners.is_empty() {
        words.say("lottery_results_none", &title)
    } else {
        let mut lines = vec![words.say("lottery_results_announce", &title)];
        lines.extend(winners.iter().map(|winner| words.result(winner)));
        lines.join("\n")
    };
    let posted = answer_under(lottery, winners, content).await;
    if let Some((channel_id, message_id)) = posted
        && lottery.wheel_animation
        && !winners.is_empty()
    {
        let told = json!({
            "lotteryId": lottery.id,
            "channelId": channel_id,
            "messageId": message_id,
        });
        tell_bot_about(&lottery.guild_id, LOTTERY_WHEEL, told);
    }
    tell_winners(lottery, winners, &words);
    Ok(())
}

/// The new winner of a prize drawn again.
pub(crate) async fn announce_replacement(
    db: &ADb,
    lottery: &Model,
    winner: &winner::Model,
) -> Result<(), DbErr> {
    let winners = std::slice::from_ref(winner);
    let words = words_for(db, lottery, winners).await?;
    let title = [("title", lottery.title.as_str())];
    let content = format!(
        "{}\n{}",
        words.say("lottery_reroll_announce", &title),
        words.result(winner)
    );
    answer_under(lottery, winners, content).await;
    tell_winners(lottery, winners, &words);
    Ok(())
}
