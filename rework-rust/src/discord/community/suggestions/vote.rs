//! The two buttons under a suggestion.
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use guild_suggestions::{
    PublicMessage,
    votes::{self, Side, Vote, Voted},
};

pub async fn vote(call: &ComponentCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let mut parts = call.custom_id.split(':').skip(1);
    let suggestion_id = parts.next().unwrap_or_default();
    let side = match parts.next() {
        Some("up") => Side::For,
        _ => Side::Against,
    };
    let voted = match &call.guild_id {
        Some(guild_id) => {
            let vote = Vote {
                guild_id,
                suggestion_id,
                user_id: &call.user_id,
                side,
            };
            // The buttons name their suggestion: the message is always its own.
            let message = call.message.as_ref().map(|message| PublicMessage {
                channel_id: message.channel_id.to_string(),
                message_id: message.id.to_string(),
                is_pinned: message.pinned,
            });
            votes::vote(&call.engine, &vote, call.lang, message).await?
        }
        None => Voted::NotFound,
    };
    let told = match voted {
        Voted::NotFound => "b5_suggestion_vote_not_found",
        Voted::Closed => "b5_suggestion_vote_closed",
        Voted::Shown => "b5_suggestion_vote_ok",
        Voted::NotShown => "b5_suggestion_vote_ok_not_refreshed",
        Voted::WithoutMessage => "b5_suggestion_vote_ok_no_message",
    };
    call.edit_answer(&Message::text(said(call.lang, told)))
        .await
}
