//! `/ticket open`: on a server, a ticket in private messages with its staff; in private, with
//! the staff of the server named or chosen.
// Bot: ticket.ts, `handleOpen`.
use super::{
    direct::{OF_COMMAND, offer},
    servers_shared::{Shared, shared_with},
};
use crate::answers::tell_text;
use base_discord::requests::messages::{
    Message,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};

const MOST_CHOICES: usize = 25;
const LONGEST_CHOICE: usize = 100;

pub async fn open(call: &CommandCall) -> Result<(), Failed> {
    let named = call.guild_id.as_deref().or_else(|| call.text("serveur"));
    if let Some(guild_id) = named {
        return offer(call, guild_id, &OF_COMMAND).await;
    }
    let servers = shared_with(&call.engine, &call.user_id).await?;
    match servers.as_slice() {
        [] => tell_text(call, "c7_ticket_open_err_no_guild_found").await,
        [server] => offer(call, &server.id, &OF_COMMAND).await,
        servers => call.answer_privately(&choice_among(call, servers)).await,
    }
}

fn choice_among(call: &CommandCall, servers: &[Shared]) -> Message {
    let lang = call.lang;
    let choices = servers.iter().take(MOST_CHOICES).map(|server| {
        let members = server.members.to_string();
        let count = [("count", members.as_str())];
        Choice {
            label: cut_text(&server.name, LONGEST_CHOICE).to_string(),
            value: server.id.clone(),
            description: Some(said_with(lang, "c7_ticket_open_select_option_desc", &count)),
            ..Choice::default()
        }
    });
    let hint = said(lang, "c7_ticket_open_select_placeholder");
    let asked = Asked::one("ticket:dm_guild_select", hint);
    let menu = Menu::of_choices(asked, choices.collect());
    Message::text(said(lang, "c7_ticket_open_select_prompt"))
        .with_components(vec![Component::menu(menu)])
}
