//! `/casier voir`, « View Case File » in the menu of a member, and the button that shows
//! the case to the whole channel.
// Bot: casier.ts.
use runique::prelude::tracing;

use super::panel::Asked;
use crate::{rights::may_silence, stopped::Stopped};
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use discord_shared::{
    checks::failures::Failed,
    screens::embeds,
    sending::calls::{CommandCall, ComponentCall},
};
use guild_moderation::bot_texts::said;

/// Then the member.
pub const PUBLISH: &str = "modtools:casier:public:";

const TITLE: &str = "b5_casier_unavailable_title";
const WHY: &str = "b5_casier_load_error";

pub async fn casier(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    match call.path().last() {
        Some(&"clear") => super::clearing::ask(call, guild_id).await,
        Some(&"sheet") => super::sheet::show(call, guild_id).await,
        _ => {
            let user_id = match call.member("membre") {
                Some(target) => Some(target.user.id.to_string()),
                None => call.text("id").and_then(account_in),
            };
            let Some(user_id) = user_id else {
                let lang = call.lang;
                let why = said(lang, "b5_casier_missing_target_desc", &[]);
                let title = said(lang, "b5_casier_missing_target_title", &[]);
                let refusal = embeds::failure(lang, &title, why).await;
                return call.answer_privately(&Message::embed(refusal)).await;
            };
            let is_public = call.boolean("public").unwrap_or(false);
            show(call, guild_id, &user_id, is_public).await
        }
    }
}

pub async fn from_menu(call: &CommandCall) -> Result<(), Failed> {
    let target = call.target_member();
    let (Some(guild_id), Some(target)) = (call.guild_id.as_deref(), target) else {
        return Ok(());
    };
    show(call, guild_id, &target.user.id.to_string(), false).await
}

async fn show(
    call: &CommandCall,
    guild_id: &str,
    user_id: &str,
    is_public: bool,
) -> Result<(), Failed> {
    if is_public {
        call.answer_later().await?;
    } else {
        call.answer_later_privately().await?;
    }
    let mut panel = match Asked::summary(guild_id, user_id).drawn(call).await {
        Ok(panel) => panel,
        Err(error) => {
            let refusal = Stopped::from(error).shown(call.lang, TITLE, WHY).await;
            return call.edit_answer(&Message::embed(refusal)).await;
        }
    };
    if !is_public {
        let label = said(call.lang, "b1_make_public", &[]);
        let publish = Button::new(Style::Primary, format!("{PUBLISH}{user_id}"), label);
        let parts = panel.components.get_or_insert_default();
        parts.push(Component::buttons(vec![publish]));
    }
    call.edit_answer(&panel).await
}

pub async fn publish(call: &ComponentCall) -> Result<(), Failed> {
    let user_id = call.custom_id.strip_prefix(PUBLISH).unwrap_or_default();
    let Some(guild_id) = call.guild_id.as_deref().filter(|_| is_account(user_id)) else {
        return Ok(());
    };
    if !may_silence(call).await? {
        return Ok(());
    }
    call.answer_later().await?;
    match Asked::summary(guild_id, user_id).drawn(call).await {
        Ok(panel) => call.edit_answer(&panel).await,
        Err(error) => take_back(call, error.into(), WHY).await,
    }
}

/// Says to who asked, and not to the whole channel, why nothing is shown.
pub async fn take_back(
    call: &ComponentCall,
    stopped: Stopped,
    usual_reason: &str,
) -> Result<(), Failed> {
    if let Err(error) = call.address().remove("@original").await {
        tracing::debug!(%error, "réponse vide non retirée");
    }
    let refusal = stopped
        .shown(call.lang, "mt_error_title", usual_reason)
        .await;
    call.follow_up_privately(&Message::embed(refusal)).await?;
    Ok(())
}

/// As long as Discord ever wrote them.
pub fn is_account(id: &str) -> bool {
    (15..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// The account of a mention, or of an identifier typed alone.
fn account_in(text: &str) -> Option<String> {
    let text = text.trim();
    let id = text.strip_prefix("<@").unwrap_or(text);
    let id = id.strip_prefix('!').filter(|_| id != text).unwrap_or(id);
    let id = id.strip_suffix('>').unwrap_or(id);
    is_account(id).then(|| id.to_string())
}
