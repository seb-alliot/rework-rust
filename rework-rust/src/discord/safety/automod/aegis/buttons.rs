//! The buttons of the cards: confirm, false positive, lift the slow mode. The same as on
//! the page of AegisAI, for the same members.
// Bot: aegisButtons.ts; interactionHandler.ts, `canModerate`.
use runique::{prelude::tracing, translation::with_lang};

use base_discord::requests::messages::Message;
use base_web::response::Failure;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    language::said,
    sending::calls::ComponentCall,
};
use guild_automod::aegis::detections::Verdict;
use guild_moderation::applied_sanctions::Person;

/// `confirm`, `dismiss` or `unslow`, then the detection, follow.
pub const PREFIX: &str = "aegis:";

fn asked(custom_id: &str) -> Option<(Verdict, &str)> {
    let (verdict, detection_id) = custom_id.strip_prefix(PREFIX)?.split_once(':')?;
    let verdict = Verdict::named(verdict)?;
    (!detection_id.is_empty()).then_some((verdict, detection_id))
}

pub async fn decide(call: &ComponentCall) -> Result<(), Failed> {
    let Some((verdict, detection_id)) = asked(&call.custom_id) else {
        return Ok(());
    };
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    if !may_moderate(call, guild_id).await? {
        let answer = Message::text(said(call.lang, "x2_ih_no_permission"));
        return call.answer_privately(&answer).await;
    }
    // A sanction and a removal may take longer than Discord waits.
    call.answer_later_privately().await?;
    let actor = Person::new(call.user_id.as_str(), call.user_tag());
    let taken = verdict.take(&call.engine.db, guild_id, actor, detection_id);
    let told = match with_lang(call.lang, taken).await {
        Ok(_) => said(
            call.lang,
            match verdict {
                Verdict::Confirm => "y3_aegisbtn_confirm",
                Verdict::Dismiss => "y3_aegisbtn_dismiss",
                Verdict::Unslow => "y3_aegisbtn_unslow",
            },
        ),
        Err(failure) => format!("❌ {}", why(failure)?),
    };
    call.edit_answer(&Message::text(told)).await
}

/// What a refusal says; what broke is told as for any other button.
fn why(failure: Failure) -> Result<String, Failed> {
    if let Failure::Refused(_, said) = &failure
        && let Some(said) = said["error"].as_str()
    {
        return Ok(said.to_string());
    }
    tracing::warn!(?failure, "décision AegisAI non prise");
    Err(failure.into())
}
