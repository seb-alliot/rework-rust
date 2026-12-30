//! What Discord's own AutoMod stops: it is written for the dashboard, and a message blocked
//! by a rule set to censor is posted again without what is refused.
// Bot: autoModService.ts, `handleAutoModExecution`.
mod censored;
mod journal;
mod keywords;
pub mod marks;
pub mod masks;
pub mod reposts;
mod rules;

use twilight_model::{gateway::event::Event, guild::auto_moderation::AutoModerationActionType};

use self::reposts::Repost;
use crate::{
    message_filters::{posted::announce, settings::filters_of},
    refused,
};
use discord_shared::{failures::Failed, module::Heard};
use guild_core::language;
use guild_moderation::bot_texts::said;

pub async fn on_execution(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::AutoModerationActionExecution(execution)) =
        (&heard.guild_id, &heard.event)
    else {
        return Ok(());
    };
    let engine = &heard.engine;
    let rule = rules::read(guild_id, &execution.rule_id.to_string()).await;
    let rule = rule.map_err(refused)?;
    let Some(rule) = (*rule).as_ref() else {
        return Ok(());
    };
    let filters = filters_of(&engine.db, guild_id).await?;
    journal::record(engine, guild_id, execution, rule, &filters).await;

    let content = execution.content.as_str();
    let is_blocked = execution.action.kind == AutoModerationActionType::BlockMessage;
    let Some(channel_id) = execution.channel_id.filter(|_| is_blocked) else {
        return Ok(());
    };
    let Some(censored) = censored::by_rule(&rule.name, &filters, content) else {
        return Ok(());
    };
    let mut spans = censored.spans;
    let matched = execution.matched_content.as_deref().unwrap_or_default();
    spans.extend(keywords::spans_of(
        matched,
        content,
        (censored.kind_of)(matched),
    ));
    // With nothing to hide, it would be posted as it was written.
    if spans.is_empty() {
        return Ok(());
    }

    let (channel_id, user_id) = (channel_id.to_string(), execution.user_id.to_string());
    let lang = language::spoken_on(&engine.db, guild_id).await;
    let rule = said(lang, censored.rule, &[]);
    announce((guild_id, &channel_id, &user_id), &rule, matched, "CENSOR");
    let repost = Repost {
        guild_id: guild_id.clone(),
        channel_id,
        user_id,
        content: content.to_string(),
        spans,
        files: Vec::new(),
    };
    reposts::post_soon(engine, repost);
    Ok(())
}
