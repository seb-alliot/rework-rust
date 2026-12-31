//! The list of the old tickets, and the menu that shows one of them.
use runique::{chrono::Local, prelude::*, translation::Lang};

use super::{CLOSED, heading};
use crate::answers::tell_text;
use base_database::{data_server::data_server_of, server_part::ServerPart};
use base_discord::requests::messages::{
    Embed, Message,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_support::ticket::{Entity, Model};
use guild_tickets::{records::journal::PRIMARY, setup::settings::TicketSettings};

/// What a menu of Discord holds.
const MOST_LISTED: u64 = 25;
/// Those the message shows itself, the others being in the menu only.
const SHOWN: usize = 10;
const LONGEST_CHOICE: usize = 100;

/// The button under a panel.
pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    match drawn(call).await? {
        Some(list) => call.answer_privately(&list).await,
        None => Ok(()),
    }
}

/// « Back », under a ticket of the list.
pub async fn back(call: &ComponentCall) -> Result<(), Failed> {
    match drawn(call).await? {
        Some(list) => call.update(list).await,
        None => Ok(()),
    }
}

/// `None` once told that the server doesn't show them.
async fn drawn(call: &ComponentCall) -> Result<Option<Message>, Failed> {
    let db = &call.engine.db;
    let settings = match call.guild_id.as_deref() {
        Some(guild_id) => TicketSettings::of_server(db, guild_id).await?,
        None => None,
    };
    let (Some(settings), Some(guild_id)) = (settings, call.guild_id.as_deref()) else {
        tell_text(call, "y3_ticket_no_config").await?;
        return Ok(None);
    };
    if !settings.ticket_history_panel_enabled {
        tell_text(call, "y3_ticket_history_off").await?;
        return Ok(None);
    }
    let tickets = closed_tickets(db, guild_id, &call.user_id).await?;
    Ok(Some(list_of(&tickets, call.lang)))
}

async fn closed_tickets(db: &ADb, guild_id: &str, user_id: &str) -> Result<Vec<Model>, DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    search!(Entity => GuildId eq data_id, UserId eq user_id, Status in (CLOSED), desc ClosedAt)
        .limit(MOST_LISTED)
        .all(db)
        .await
}

fn list_of(tickets: &[Model], lang: Lang) -> Message {
    let text = |name: &str| said(lang, &format!("panel_tickets_history_{name}"));
    let embed = Embed {
        title: text("title"),
        color: PRIMARY,
        ..Embed::default()
    };
    if tickets.is_empty() {
        return Message::embed(Embed {
            description: Some(text("empty")),
            ..embed
        });
    }
    let without_reason = text("no_reason");
    let reason_of = |ticket: &Model, longest: usize| {
        let reason = match ticket.reason.as_str() {
            "" => without_reason.as_str(),
            reason => reason,
        };
        cut_text(reason, longest).to_string()
    };
    let fields = tickets.iter().take(SHOWN).map(|ticket| {
        let (badge, label) = heading(ticket, lang);
        let name = format!("{badge} · {}", cut_text(label, 40));
        let ended = ended_at(ticket).and_utc().timestamp();
        let told = format!("{}\n<t:{ended}:D>", reason_of(ticket, 120));
        (name, told, true)
    });
    let count = tickets.len().to_string();
    let footer = [("n", count.as_str())];
    let footer = said_with(lang, "panel_tickets_history_footer", &footer);
    let embed = Embed {
        description: Some(text("desc")),
        fields: fields.collect(),
        footer: (tickets.len() > SHOWN).then_some(footer),
        ..embed
    };
    let choices = tickets.iter().map(|ticket| {
        let (badge, label) = heading(ticket, lang);
        let name = format!(
            "{} · {}",
            day(ended_at(ticket), lang),
            reason_of(ticket, 60)
        );
        let about = format!("{badge} · {label}");
        Choice {
            label: cut_text(&name, LONGEST_CHOICE).to_string(),
            value: ticket.id.to_string(),
            description: Some(cut_text(&about, LONGEST_CHOICE).to_string()),
            ..Choice::default()
        }
    });
    let asked = Asked::one("ticket:history_select", text("select"));
    let menu = Menu::of_choices(asked, choices.collect());
    Message::embed(embed).with_components(vec![Component::menu(menu)])
}

fn ended_at(ticket: &Model) -> NaiveDateTime {
    ticket.closed_at.unwrap_or(ticket.created_at)
}

/// The day as it is written in this language: a menu doesn't draw the dates of Discord.
fn day(date: NaiveDateTime, lang: Lang) -> String {
    let format = if lang == Lang::Fr {
        "%d/%m/%Y"
    } else {
        "%-m/%-d/%Y"
    };
    let date = date.and_utc().with_timezone(&Local);
    date.format(format).to_string()
}
