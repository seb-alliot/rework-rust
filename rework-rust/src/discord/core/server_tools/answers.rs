//! The private answers of these commands.
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed, language::said, screens::embeds, sending::calls::Call,
};

/// What was done, or why nothing was.
pub type Told = Result<String, String>;

/// Shows `told`, a refusal under the text `title`: over the answer promised when there is one.
pub async fn show(call: &Call, title: &str, told: Told) -> Result<(), Failed> {
    let embed = match told {
        Ok(done) => embeds::success(call.lang, &done, String::new()).await,
        Err(why) => embeds::failure(call.lang, &said(call.lang, title), why).await,
    };
    show_embed(call, Message::embed(embed)).await
}

pub async fn show_embed(call: &Call, message: Message) -> Result<(), Failed> {
    if call.has_begun() {
        call.edit_answer(&message).await
    } else {
        call.answer_privately(&message).await
    }
}

/// Refuses under the text `title`, for the reason the text `why` gives.
pub async fn refuse(call: &Call, title: &str, why: &str) -> Result<(), Failed> {
    show(call, title, Err(said(call.lang, why))).await
}
