//! The case of a member, which many messages lead to.
use std::fmt::Display;

use runique::translation::Lang;

use base_discord::{
    requests::messages::components::{Button, Style},
    server_content::emojis::Emojis,
};

use crate::language::said;

/// Opens the case of the member: the module of the cases answers it.
// Bot: memberCaseService.ts, `buildMemberCaseActionRow`.
pub async fn case_button(user: impl Display, lang: Lang) -> Button {
    let id = format!("case:open:{user}");
    let label = said(lang, "y4_memberCase_view_case");
    let emoji = Emojis::of_discord().await.draw(":moderation:");
    Button::new(Style::Primary, id, label).with_emoji(&emoji)
}
