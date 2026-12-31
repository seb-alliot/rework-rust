//! Makes tickets of the channels chosen. They are inspected again: the page only names
//! channels.
use runique::{prelude::*, translation::Lang};

use super::{
    candidates::{Candidates, candidates, category_of, made_at},
    inspection::{inspect, parent_of},
};
use crate::{
    cycle::{
        NotDone, embed,
        ending::transcript_writing,
        limits::panel_types::{Mode, PanelType},
        replaced,
        staff_work::{
            buttons::{closed_buttons, staff_buttons},
            roles::TicketRoles,
        },
    },
    records::journal,
    setup::settings::TicketSettings,
};
use base_database::{
    db::{now, short_id},
    server_part::ServerPart,
};
use base_discord::{
    requests::messages::{self, Message},
    server_content::{
        channels,
        server::{Channel, Server, User, ask_user},
    },
};
use base_writing::sent_values::{Filled, cut_text};
use entities_support::ticket::{ActiveModel, Model, TicketStatus};

/// The channels taken over at once.
const BATCH: usize = 5;
const LONGEST_LABEL: usize = 80;
const LONGEST_REASON: usize = 200;

pub(super) struct Wanted {
    pub channel_ids: Vec<String>,
    /// Those of the search that found the channels.
    pub category_ids: Vec<String>,
    /// Posts the buttons of the staff in the channels.
    pub posts_panel: bool,
    /// Keeps a transcript of the tickets already closed.
    pub keeps_transcripts: bool,
}

/// Gives how many went through, and the channels that didn't.
pub(super) async fn take(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    wanted: &Wanted,
) -> Result<(usize, Vec<String>), NotDone> {
    let db = &engine.db;
    let settings = TicketSettings::of_server(db, guild_id).await?;
    let missing = || NotDone::Failed("serveur sans réglages".to_string());
    let taking = Taking {
        engine,
        guild_id,
        data_id,
        settings: &settings.ok_or_else(missing)?,
        lang: &journal::spoken(engine, guild_id).await,
        // The same as the search gave: a channel from elsewhere, or already taken over,
        // isn't there.
        all: &candidates(db, guild_id, data_id, &wanted.category_ids).await?,
        wanted,
    };
    let mut imported = 0;
    let mut failed = Vec::new();
    for channel_id in wanted.channel_ids.iter().take(BATCH) {
        match taking.take_one(channel_id).await {
            Ok(true) => imported += 1,
            Ok(false) => failed.push(channel_id.clone()),
            Err(why) => {
                tracing::error!(%why, channel_id, "salon non repris");
                failed.push(channel_id.clone());
            }
        }
    }
    Ok((imported, failed))
}

struct Taking<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    data_id: &'a str,
    settings: &'a TicketSettings,
    lang: &'a Lang,
    all: &'a Candidates,
    wanted: &'a Wanted,
}

async fn account(id: Option<&String>) -> Result<Option<User>, NotDone> {
    Ok(match id {
        Some(id) => ask_user(id).await?,
        None => None,
    })
}

impl Taking<'_> {
    /// `false` for a channel that holds no ticket.
    async fn take_one(&self, channel_id: &str) -> Result<bool, NotDone> {
        let server = self.all.server()?;
        let Some(channel) = self.all.channel(channel_id) else {
            return Ok(false);
        };
        let is_chosen = !self.wanted.category_ids.is_empty();
        let Some(found) = inspect(server, channel, is_chosen).await? else {
            return Ok(false);
        };
        let opener = ask_user(&found.opener_id).await?;
        let Some(opener) = opener.filter(|opener| !opener.bot) else {
            return Ok(false);
        };
        let (claimer, closer, bot) = tokio::try_join!(
            account(found.claimed_by.as_ref()),
            account(found.closed_by.as_ref()),
            account(found.bot_id.as_ref()),
        )?;
        let is_closed = found.status == TicketStatus::Closed;
        let transcript_id = if is_closed && self.wanted.keeps_transcripts {
            self.transcript_of(channel_id).await
        } else {
            None
        };
        let status = match found.status {
            TicketStatus::Claimed if claimer.is_none() => TicketStatus::Open,
            status => status,
        };
        let from = bot.map_or_else(|| channel.name.clone(), |bot| bot.username);
        let reason = format!("Import {from}");
        let description = match found.description.as_str() {
            "" => channel.name.clone(),
            description => description.to_string(),
        };
        let (first_response_at, first_responder_id) = found.first_response.unzip();
        let ticket = ActiveModel {
            id: Set(short_id()),
            user_id: Set(opener.id),
            username: Set(opener.username),
            reason: Set(cut_text(&reason, LONGEST_REASON).to_string()),
            description: Set(description),
            status: Set(status),
            claimed_by_id: Set(claimer.as_ref().map(|user| user.id.clone())),
            claimed_by_name: Set(claimer.map(|user| user.username)),
            closed_by_id: Set(closer.as_ref().map(|user| user.id.clone())),
            closed_by_name: Set(closer.map(|user| user.username)),
            closed_at: Set(found.closed_at),
            transcript_id: Set(transcript_id),
            created_at: made_at(channel_id).map_or(NotSet, Set),
            first_response_at: Set(first_response_at),
            first_responder_id: Set(first_responder_id),
            last_member_message_at: Set(found.last_of_member),
            last_staff_message_at: Set(found.last_of_staff),
            // Without these two, each old ticket would be reminded of at once.
            inactivity_alert_sent: Set(true),
            staff_reminder_sent_at: Set(Some(now())),
            tags: Set(Some(vec!["import".to_string()])),
            ..self.placed(server, channel)
        };
        let ticket = ticket.insert(&self.engine.db).await?;

        // Writing in an archived thread would open it again.
        let state = channel.thread_metadata.as_ref();
        let is_put_away = state.is_some_and(|state| state.archived || state.locked);
        if self.wanted.posts_panel && !is_put_away {
            self.post_buttons(&ticket, channel_id).await;
        }
        Ok(true)
    }

    /// Where the ticket is, and the kind of the server that shares its category.
    fn placed(&self, server: &Server, channel: &Channel) -> ActiveModel {
        let category_id = category_of(server, channel);
        let types = PanelType::all(self.settings, self.lang);
        let of_category = |kind: &&PanelType| {
            let of_type = kind.category_id.filled();
            of_type.is_some() && of_type == category_id
        };
        let kind = types.iter().find(of_category);
        let around = parent_of(server, channel).map(|parent| parent.name.as_str());
        let around = around.map(|name| cut_text(name, LONGEST_LABEL).to_string());
        let type_id = kind.map(|kind| kind.id.as_str());
        let team = TicketRoles::of(self.settings, type_id, None).staff;
        let id = Some(channel.id.clone());
        let is_thread = channel.is_thread();
        let mode = if is_thread {
            Mode::Thread
        } else {
            Mode::Channel
        };
        let (channel_id, thread_id) = if is_thread { (None, id) } else { (id, None) };
        ActiveModel {
            guild_id: Set(self.data_id.to_string()),
            origin_guild_id: Set(Some(self.guild_id.to_string())),
            mode: Set(mode.name().to_string()),
            channel_id: Set(channel_id),
            thread_id: Set(thread_id),
            ticket_type_id: Set(type_id.map(str::to_string)),
            ticket_type_label: Set(kind.map(|kind| kind.label.clone()).or(around)),
            staff_role_id: Set(team.into_iter().next()),
            category_id: Set(category_id.filter(|_| !is_thread).map(str::to_string)),
            ..<ActiveModel as Default>::default()
        }
    }

    /// One that fails doesn't keep the ticket from being taken over: the channel stays.
    async fn transcript_of(&self, channel_id: &str) -> Option<String> {
        let written = async {
            let found = channels::read(channel_id).await?;
            let gone = || NotDone::Failed("salon introuvable".to_string());
            let found = found.ok_or_else(gone)?;
            let db = &self.engine.db;
            transcript_writing::write_some(db, &found, self.guild_id, |_| true).await
        };
        let written = written.await.inspect_err(|why: &NotDone| {
            tracing::warn!(%why, channel_id, "transcription d'un ticket repris impossible");
        });
        written.ok()
    }

    async fn post_buttons(&self, ticket: &Model, channel_id: &str) {
        let said = |key: &str| {
            let text = self.lang.get(&format!("api.ticket_imported_{key}"));
            replaced(&text, &[("id", &ticket.user_id)])
        };
        let told = embed(said("title"), said("text"), journal::PRIMARY);
        let told = messages::Embed {
            footer: Some(journal::message_footer(&ticket.id)),
            ..told
        };
        let buttons = if ticket.status == TicketStatus::Closed {
            closed_buttons(ticket, self.lang)
        } else {
            staff_buttons(&ticket.id, self.lang, Some("claim"))
        };
        let message = Message::embed(told).with_components(vec![buttons]);
        if let Err(error) = messages::post(channel_id, &message).await {
            tracing::warn!(%error, channel_id, "boutons non posés dans un ticket repris");
        }
    }
}
