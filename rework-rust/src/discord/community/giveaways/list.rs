//! The button that lists those who entered a draw, page by page, for who asks alone.
use super::{
    LIST,
    buttons::{draw_in, refuse_outside},
};
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use guild_giveaways::{draws, settings::language};

const BY_PAGE: usize = 50;
/// What Discord takes.
const LONGEST_MESSAGE: usize = 2000;

pub async fn list(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return refuse_outside(call).await;
    };
    let id = draw_in(call, LIST);
    let turned_to = call.custom_id.split(':').nth(2);
    let lang = language(&call.engine, guild_id).await;
    let entered = draws::shown_to_members(&call.engine, guild_id, id).await?;
    let Some((prize, user_ids)) = entered else {
        let refusal = Message::text(said(lang, "gvw_list_disabled"));
        return call.answer_privately(&refusal).await;
    };

    let pages = Ord::max(1, user_ids.len().div_ceil(BY_PAGE));
    let page = turned_to.and_then(|page| page.parse().ok()).unwrap_or(0);
    // Some left since the page was drawn: the last one may be gone.
    let page = Ord::min(page, pages - 1);
    let shown = user_ids.iter().skip(page * BY_PAGE).take(BY_PAGE);
    let mentions: Vec<String> = shown.map(|id| format!("<@{id}>")).collect();
    let mentions = if mentions.is_empty() {
        said(lang, "gvw_list_empty")
    } else {
        mentions.join(", ")
    };
    let values = [
        ("prize", prize.as_str()),
        ("count", &user_ids.len().to_string()),
        ("page", &(page + 1).to_string()),
        ("pages", &pages.to_string()),
    ];
    let header = said_with(lang, "gvw_list_header", &values);
    let text = format!("{header}\n{mentions}");
    let mut message = Message::text(cut_text(&text, LONGEST_MESSAGE));
    if pages > 1 {
        let turn = |label: &str, to: Option<usize>| {
            // The one that leads nowhere still needs a name of its own.
            let to_page = to.map_or_else(|| "-".to_string(), |to| to.to_string());
            let button = Button::new(Style::Secondary, format!("{LIST}{id}:{to_page}"), label);
            button.disabled(to.is_none())
        };
        let next = Some(page + 1).filter(|next| *next < pages);
        let buttons = vec![turn("◀", page.checked_sub(1)), turn("▶", next)];
        message = message.with_components(vec![Component::buttons(buttons)]);
    } else {
        message = message.with_components(Vec::new());
    }
    if turned_to.is_some() {
        call.update(message).await
    } else {
        call.answer_privately(&message).await
    }
}
