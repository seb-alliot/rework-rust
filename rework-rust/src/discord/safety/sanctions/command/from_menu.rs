//! « Sanction » in the menu of a member: which one, before its form.
use base_discord::{
    requests::messages::{
        Message,
        components::Component,
        menus::{Asked, Choice, Menu},
    },
    server_content::emojis::PartialEmoji,
};
use discord_shared::{checks::failures::Failed, sending::calls::CommandCall};
use guild_moderation::bot_texts::said;

use super::refuse_outside_servers;
use crate::form::CHOSEN;

const CHOICES: [(&str, &str, &str); 4] = [
    ("warn", "b1_menu_warn", "⚠️"),
    ("timeout", "b1_menu_timeout", "⏳"),
    ("kick", "b1_menu_kick", "👢"),
    ("ban", "b1_menu_ban", "🔨"),
];

pub async fn pick(call: &CommandCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    if call.guild_id.is_none() {
        return refuse_outside_servers(call).await;
    }
    let Some(target) = call.target_member() else {
        return Ok(());
    };
    let (lang, user_id) = (call.lang, target.user.id);
    let choices = CHOICES.map(|(value, label, emoji)| Choice {
        label: said(lang, label, &[]),
        value: value.to_string(),
        emoji: PartialEmoji::written(emoji),
        ..Choice::default()
    });
    let hint = said(lang, "b1_sanction_menu_placeholder", &[]);
    let asked = Asked::one(format!("{CHOSEN}{user_id}"), hint);
    let menu = Component::menu(Menu::of_choices(asked, choices.into()));
    let user = format!("<@{user_id}>");
    let question = said(lang, "b1_choose_sanction", &[("user", &user)]);
    let message = Message::text(question).with_components(vec![menu]);
    call.edit_answer(&message).await
}
