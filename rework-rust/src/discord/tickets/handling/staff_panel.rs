//! The panel only one of the staff sees in a ticket: their macros, a free answer, their
//! signature.
// Bot: ticketService.ts, `buildStaffPanel`.
use runique::prelude::DbErr;

use base_discord::{
    requests::messages::{
        Message,
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
    server_content::emojis::PartialEmoji,
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    calls::Call,
    language::{said, said_with},
};
use entities_support::{ticket::Model, ticket_macro};
use guild_tickets::{
    cycle::macro_actions::{Usable, usable},
    setup::signature,
};

/// What a menu of Discord holds.
const MOST_CHOICES: usize = 25;
const LONGEST_LABEL: usize = 100;

pub async fn drawn(call: &Call, ticket: &Model) -> Result<Message, DbErr> {
    let db = &call.engine.db;
    let ready = usable(db, ticket, &call.role_ids).await?;
    let (signed, is_sent_as_me) = signature::of_member(db, &ticket.guild_id, &call.user_id).await?;

    let told = |name: &str| said(call.lang, &format!("y3_ticket_{name}"));
    let lines = [
        told("panel_title"),
        about_macros(call, &ready),
        told(if signed.is_empty() {
            "panel_no_signature"
        } else {
            "panel_signature"
        }),
        told(if is_sent_as_me {
            "panel_as_me"
        } else {
            "panel_as_bot"
        }),
    ];
    let button = |action: &str, label: &str, style: Style, emoji: &str| {
        let name = format!("ticket:{action}:{}", ticket.id);
        Button::new(style, name, told(label)).with_emoji(emoji)
    };
    let send_as = if is_sent_as_me {
        button("sendas", "btn_send_bot", Style::Secondary, "🤖")
    } else {
        button("sendas", "btn_send_me", Style::Secondary, "👤")
    };
    let buttons = Component::buttons(vec![
        button("reply", "btn_reply", Style::Primary, "✍️"),
        button("signature", "btn_signature", Style::Secondary, "🖋️"),
        send_as,
    ]);
    let menu = (!ready.macros.is_empty()).then(|| {
        let suggested = told("panel_suggested");
        let choices = ready.macros.iter().enumerate().take(MOST_CHOICES);
        let choices = choices.map(|(rank, answer)| {
            let mark = (rank < ready.suggested).then_some(suggested.as_str());
            choice(answer, mark)
        });
        let name = format!("ticket:macro_send:{}", ticket.id);
        let asked = Asked::one(name, told("panel_select"));
        Component::menu(Menu::of_choices(asked, choices.collect()))
    });
    let parts = menu.into_iter().chain([buttons]).collect();
    Ok(Message::text(lines.join("\n")).with_components(parts))
}

fn about_macros(call: &Call, ready: &Usable) -> String {
    let (count, suggested) = (ready.macros.len().to_string(), ready.suggested.to_string());
    let values = [("count", count.as_str()), ("suggested", &suggested)];
    let name = match (ready.macros.len(), ready.suggested) {
        (0, _) => "y3_ticket_panel_no_macro",
        (_, 0) => "y3_ticket_panel_macros",
        _ => "y3_ticket_panel_macros_suggested",
    };
    said_with(call.lang, name, &values)
}

/// A macro in the menu, with the `mark` of those the request calls for.
fn choice(ready: &ticket_macro::Model, mark: Option<&str>) -> Choice {
    let category = ready.category.as_deref().filter(|name| !name.is_empty());
    let about: Vec<&str> = mark.into_iter().chain(category).collect();
    let about = about.join(" · ");
    Choice {
        label: cut_text(&ready.name, LONGEST_LABEL).to_string(),
        value: ready.id.clone(),
        description: (!about.is_empty()).then(|| cut_text(&about, LONGEST_LABEL).to_string()),
        emoji: ready.emoji.as_deref().and_then(PartialEmoji::written),
        is_chosen: false,
    }
}
