//! The questions a form can't hold, asked in the ticket one after the other: a menu, buttons,
//! or a file to send.
// Bot: ticketService.ts, `setupInteractiveTicketQuestions`.
mod waiting;

use runique::{prelude::*, tokio::sync::oneshot, translation::Lang};

use super::fields::{Question, Style, TypeForm};
use base_database::server_part::ServerPart;
use base_discord::{
    Refusal,
    requests::messages::{
        self, Mentions, Message,
        components::{Button, Component, Style as Look},
        menus::{Asked, Choice, Menu},
    },
    server_content::server,
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
};
use entities_support::ticket::Model;
use guild_tickets::{
    cycle::{
        channel::ticket_channel::place_of,
        limits::panel_types::{Mode, PanelType},
    },
    records::journal,
    setup::settings::TicketSettings,
};
use waiting::{Awaited, File, Waiting, answer_to};

pub use waiting::{chosen, take_answer};

const MOST_IN_MENU: usize = 25;
const MOST_BUTTONS: usize = 5;
const LONGEST_CHOICE: usize = 100;
const LONGEST_BUTTON: usize = 80;
const LONGEST_HINT: usize = 150;

/// Where the member writes in their ticket.
enum Place<'a> {
    Private { sent_from: String },
    Channel(&'a str),
}

struct Asking<'a> {
    user_id: &'a str,
    lang: Lang,
    place: Place<'a>,
}

/// Asks what the type of the ticket asks there, on the server `guild_id`.
pub async fn ask_all(engine: &AEngine, guild_id: &str, ticket: &Model) -> Result<(), Failed> {
    let Some(settings) = TicketSettings::of_server(&engine.db, guild_id).await? else {
        return Ok(());
    };
    let lang = journal::spoken(engine, guild_id).await;
    let type_id = ticket.ticket_type_id.as_deref();
    let Some(kind) = PanelType::chosen(&settings, type_id, &lang) else {
        return Ok(());
    };
    let form = TypeForm::of(&settings, &kind);
    if !form.is_on || form.in_ticket.is_empty() {
        return Ok(());
    }
    let place = if ticket.mode == Mode::Private.name() {
        let known = server::server(guild_id).await.map_err(Refusal::from)?;
        let name = (*known).as_ref().map(|server| server.name.clone());
        let name = name.unwrap_or_else(|| said(lang, "y3_patch_server_fallback"));
        let sent_from = said_with(lang, "y3_patch_sent_from", &[("server", &name)]);
        Place::Private { sent_from }
    } else {
        let Some(channel_id) = place_of(ticket) else {
            return Ok(());
        };
        Place::Channel(channel_id)
    };
    let asking = Asking {
        user_id: &ticket.user_id,
        lang,
        place,
    };
    let mut answers = HashMap::new();
    for (rank, question) in form.in_ticket.iter().enumerate() {
        if !question.is_asked_after(&answers) {
            continue;
        }
        // One that fails doesn't keep the next ones from being asked.
        match asking.ask(rank, question).await {
            Ok(Some(answer)) => {
                answers.insert(question.id.clone(), answer);
            }
            Ok(None) => {}
            Err(why) => tracing::error!(%why, guild_id, "question d'un ticket non posée"),
        }
    }
    Ok(())
}

impl Asking<'_> {
    /// What the member chose, `None` without an answer. A file isn't one the next questions can
    /// depend on.
    async fn ask(&self, rank: usize, question: &Question) -> Result<Option<String>, Failed> {
        let label = &question.label;
        if question.style == Style::File {
            self.ask_file(label).await?;
            return Ok(None);
        }
        let Some((row, choices)) = self.choices(rank, question) else {
            return Ok(None);
        };
        let asked = Message::text(format!("<@{}> ❓ **{label}**", self.user_id));
        let at = self.post(asked.with_components(vec![row])).await?;
        let (chosen, answer) = oneshot::channel();
        let awaited = Awaited::Choice {
            label: label.clone(),
            choices,
            chosen,
        };
        let answer = answer_to(self.waiting(&at, awaited), answer).await;
        if answer.is_none() {
            let told = said_with(self.lang, "y3_ticket_q_no_answer", &[("label", label)]);
            write_over(&at, told).await;
        }
        Ok(answer)
    }

    async fn ask_file(&self, label: &str) -> Result<(), Failed> {
        let about = [("id", self.user_id), ("label", label)];
        let asked = Message::text(said_with(self.lang, "y3_ticket_q_file", &about));
        let at = self.post(asked).await?;
        let (sent, file) = oneshot::channel();
        let waiting = self.waiting(&at, Awaited::File(sent));
        let told = match answer_to(waiting, file).await {
            Some(File { name, url }) => {
                let about = [("label", label), ("url", &*url), ("name", &*name)];
                said_with(self.lang, "y3_ticket_q_file_received", &about)
            }
            None => said_with(self.lang, "y3_ticket_q_no_file", &[("label", label)]),
        };
        write_over(&at, told).await;
        Ok(())
    }

    /// The menu or the buttons of the question, and what may be answered; `None` without any
    /// choice. Each goes by its rank: two may be alike, and Discord refuses the longest.
    fn choices(&self, rank: usize, question: &Question) -> Option<(Component, Vec<String>)> {
        let is_menu = question.style == Style::Menu;
        let most = if is_menu { MOST_IN_MENU } else { MOST_BUTTONS };
        let choices: Vec<String> = question.choices.iter().take(most).cloned().collect();
        if choices.is_empty() {
            return None;
        }
        let row = if is_menu {
            let hint = question.hint.clone();
            let hint = hint.unwrap_or_else(|| said(self.lang, "y3_ticket_q_select"));
            let hint = cut_text(&hint, LONGEST_HINT);
            let shown = choices.iter().enumerate().map(|(place, choice)| Choice {
                label: cut_text(choice, LONGEST_CHOICE).to_string(),
                value: place.to_string(),
                ..Choice::default()
            });
            let asked = Asked::one(format!("ticket:question:select:{rank}"), hint);
            Component::menu(Menu::of_choices(asked, shown.collect()))
        } else {
            let shown = choices.iter().enumerate().map(|(place, choice)| {
                let label = cut_text(choice, LONGEST_BUTTON);
                let custom_id = format!("ticket:question:radio:{rank}:{place}");
                Button::new(Look::Secondary, custom_id, label)
            });
            Component::buttons(shown.collect())
        };
        Some((row, choices))
    }

    /// Posts the question; gives its channel and its message.
    async fn post(&self, asked: Message) -> Result<(String, String), Failed> {
        let asked = asked.notifying(Mentions::of_member(self.user_id));
        Ok(match &self.place {
            Place::Private { sent_from } => {
                let sent = messages::tell_and_locate(self.user_id, asked, sent_from).await?;
                (sent.channel_id, sent.message_id)
            }
            Place::Channel(channel_id) => {
                let message_id = messages::post_or_why(channel_id, &asked).await?;
                ((*channel_id).to_string(), message_id)
            }
        })
    }

    fn waiting(&self, (channel_id, message_id): &(String, String), awaited: Awaited) -> Waiting {
        Waiting {
            message_id: message_id.clone(),
            channel_id: channel_id.clone(),
            user_id: self.user_id.to_string(),
            awaited,
        }
    }
}

/// Puts what became of the question in its place.
async fn write_over((channel_id, message_id): &(String, String), told: String) {
    let told = Message::text(told).with_components(Vec::new());
    if let Err(error) = messages::edit(channel_id, message_id, &told).await {
        tracing::warn!(%error, "question d'un ticket non mise à jour");
    }
}
