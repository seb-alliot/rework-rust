//! What can be done of a message posted before the menus, asked by its only button.
use super::{MANAGE, is_admin, is_moderator, target_in, texts::tell};
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use guild_confessions::posts::find;

pub async fn manage(call: &ComponentCall) -> Result<(), Failed> {
    let target = target_in(&call.custom_id, MANAGE);
    let (Some(guild_id), Some(target)) = (&call.guild_id, target) else {
        return Ok(());
    };
    let found = find(&call.engine.db, guild_id, &target).await?;
    let Some(found) = found.filter(|found| !found.is_removed()) else {
        return tell(call, "conf_err_not_found").await;
    };
    let action = |style, action: &str, label: &str| {
        Button::new(style, target.custom_id(action), said(call.lang, label))
    };
    let is_author = found.author_id() == call.user_id;
    let mut buttons = Vec::new();
    if is_author && !found.is_reply() {
        buttons.push(if found.confession.replies_open {
            action(Style::Secondary, "close", "conf_btn_close")
        } else {
            action(Style::Secondary, "open", "conf_btn_open")
        });
    }
    if is_author || is_moderator(call) {
        buttons.push(action(Style::Danger, "delete", "conf_btn_delete"));
    }
    if is_admin(call) {
        buttons.push(action(Style::Secondary, "reveal", "conf_btn_reveal"));
    }
    if buttons.is_empty() {
        return tell(call, "conf_err_not_yours").await;
    }
    let menu = Message::text(said(call.lang, "conf_manage_text"))
        .with_components(vec![Component::buttons(buttons)]);
    call.answer_privately(&menu).await
}
