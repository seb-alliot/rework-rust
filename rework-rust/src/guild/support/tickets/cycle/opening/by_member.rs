//! A member opens a ticket, from Discord or from the website: what may keep them from it, then
//! the ticket, its request when the staff has to accept it first.
use runique::{prelude::*, translation::Lang};

use super::{Order, Workspace, kept_out};
use crate::{
    cycle::{
        Actor, NotDone,
        limits::{
            panel_types::PanelType,
            quotas::{self, OverQuota, over_quota},
            support_hours,
        },
        reviews::review,
        said, settings_of,
        staff_work::roles::TicketRoles,
    },
    records::journal,
    setup::settings::TicketSettings,
};
use base_database::server_part::ServerPart;
use base_discord::{DiscordError, server_content::server};
use entities_support::{ticket::TicketStatus, ticket_blacklist};
use guild_core::{network::data_server_of, provisioning::UnderWay};

/// Why no ticket was opened for the member, as the website tells it.
#[derive(Debug)]
pub enum NotOpened {
    /// The staff keeps them out, with its reason when it wrote one.
    KeptOut(Option<String>),
    /// All their places are taken, or they opened one too recently.
    Quota,
    /// A request of theirs still waits for the staff.
    Pending,
    /// Another one is being opened for them right now.
    Busy,
    /// With a text written for them, when there is one.
    Failed(Option<String>),
}

/// The same with all that Discord tells of it.
pub enum NotLetIn {
    KeptOut(Box<ticket_blacklist::Model>),
    OverQuota(OverQuota),
    /// Another one is being opened for them right now.
    Busy,
    /// The text is written for them.
    Told(String),
    /// The text is for the logs.
    Failed(String),
}

impl From<NotDone> for NotLetIn {
    fn from(why: NotDone) -> Self {
        match why {
            NotDone::Refused(why) => Self::Told(why),
            NotDone::Failed(why) => Self::Failed(why),
        }
    }
}

impl From<DbErr> for NotLetIn {
    fn from(error: DbErr) -> Self {
        Self::Failed(error.to_string())
    }
}

impl From<DiscordError> for NotLetIn {
    fn from(error: DiscordError) -> Self {
        Self::Failed(error.to_string())
    }
}

/// What the member asks.
pub struct Wanted<'a> {
    /// The first type of the server when there is no such one.
    pub type_id: Option<&'a str>,
    pub subject: &'a str,
    pub description: &'a str,
}

/// Opens a ticket for the member, by the same rules as the button of Discord; gives its
/// identifier. It may wait for the staff, or for a place.
pub async fn open_for(
    engine: &AEngine,
    guild_id: &str,
    user: Actor<'_>,
    wanted: Wanted<'_>,
) -> Result<String, NotOpened> {
    opened_for(engine, guild_id, user, wanted)
        .await
        .map_err(|why| match why {
            NotLetIn::KeptOut(entry) => NotOpened::KeptOut(entry.reason),
            NotLetIn::OverQuota(OverQuota::GoingOn {
                told: Some(ticket), ..
            }) if ticket.status == TicketStatus::Pending => NotOpened::Pending,
            NotLetIn::OverQuota(_) => NotOpened::Quota,
            NotLetIn::Busy => NotOpened::Busy,
            NotLetIn::Told(why) => NotOpened::Failed(Some(why)),
            NotLetIn::Failed(why) => {
                tracing::error!(%why, guild_id, "ouverture d'un ticket impossible");
                NotOpened::Failed(None)
            }
        })
}

/// Why the server opens no ticket now, when it refuses them out of hours: to tell before
/// [`open_for`], which doesn't look at the clock.
pub async fn refused_now(engine: &AEngine, guild_id: &str) -> Result<Option<String>, DbErr> {
    let Some(settings) = TicketSettings::of_server(&engine.db, guild_id).await? else {
        return Ok(None);
    };
    let lang = journal::spoken(engine, guild_id).await;
    Ok(support_hours::refusal(&settings, &lang))
}

async fn opened_for(
    engine: &AEngine,
    guild_id: &str,
    user: Actor<'_>,
    wanted: Wanted<'_>,
) -> Result<String, NotLetIn> {
    let lang = journal::spoken(engine, guild_id).await;
    let settings = settings_of(engine, guild_id, &lang, "y3_ticket_no_config").await?;
    let asking = Asking {
        engine,
        guild_id,
        user,
        settings: &settings,
        lang,
    };
    let (data_id, kind) = asking.may_open(wanted.type_id, false).await?;
    let over = over_quota(&engine.db, &data_id, user.id, &settings, &kind).await?;
    if let Some(over) = over {
        return Err(NotLetIn::OverQuota(over));
    }
    // The rules above only see a ticket once it is written: a second click would open
    // another one meanwhile.
    let _opening = one_at_a_time(guild_id, user.id)?;
    let opened = asking.open(&data_id, &kind, wanted).await?;
    Ok(opened.ticket.id)
}

/// Opens a ticket for the member who asked for it on Discord; gives what they are told. Who
/// `administers` the server is held by neither its roles nor its hours. `notice` is what they
/// read `before` the ticket exists, once nothing keeps them from it any more.
// Bot: ticketService.ts, `executeTicketCreation`. It didn't look at the quotas again: two forms
// opened side by side, or the articles suggested twice, opened as many tickets.
pub async fn open_on_discord(
    engine: &AEngine,
    (guild_id, settings): (&str, &TicketSettings),
    user: Actor<'_>,
    administers: bool,
    wanted: Wanted<'_>,
    notice: impl Future<Output = ()> + Send,
) -> Result<String, NotLetIn> {
    let lang = journal::spoken(engine, guild_id).await;
    let asking = Asking {
        engine,
        guild_id,
        user,
        settings,
        lang,
    };
    let (data_id, kind) = asking.may_open(wanted.type_id, administers).await?;
    let refusal = support_hours::refusal(settings, &asking.lang);
    if let Some(refusal) = refusal.filter(|_| !administers) {
        return Err(NotLetIn::Told(refusal));
    }
    let _opening = one_at_a_time(guild_id, user.id)?;
    let over = quotas::keeps_out(&engine.db, &data_id, user.id, settings, &kind).await?;
    if let Some(over) = over {
        return Err(NotLetIn::OverQuota(over));
    }
    notice.await;
    let opened = asking.open(&data_id, &kind, wanted).await?;
    Ok(opened.told)
}

/// Held while a ticket is opened for the member.
pub(super) fn one_at_a_time(guild_id: &str, user_id: &str) -> Result<UnderWay, NotLetIn> {
    UnderWay::start(&format!("ticket:{guild_id}:{user_id}")).ok_or(NotLetIn::Busy)
}

/// A member who asks for a ticket of the server `guild_id`.
struct Asking<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    user: Actor<'a>,
    settings: &'a TicketSettings,
    lang: Lang,
}

impl Asking<'_> {
    /// The server whose rows are used and the type asked for, once neither the staff nor the
    /// roles of the type keep the member out.
    async fn may_open(
        &self,
        type_id: Option<&str>,
        administers: bool,
    ) -> Result<(String, PanelType), NotLetIn> {
        let db = &self.engine.db;
        let data_id = data_server_of(db, self.guild_id, ticket_blacklist::Entity).await;
        if let Some(entry) = kept_out(db, &data_id, self.user.id).await? {
            return Err(NotLetIn::KeptOut(Box::new(entry)));
        }
        let missing = || NotLetIn::Failed("serveur sans type de ticket".to_string());
        let kind = PanelType::chosen(self.settings, type_id, &self.lang).ok_or_else(missing)?;
        if administers {
            return Ok((data_id, kind));
        }
        let member = server::member(self.guild_id, self.user.id).await?;
        let roles = (*member)
            .as_ref()
            .into_iter()
            .flat_map(|one| one.role_ids());
        if !TicketRoles::of(self.settings, Some(&kind.id), None).may_open(roles) {
            let why = said(&self.lang, "y3_ticket_opener_refusal");
            return Err(NotLetIn::Told(why));
        }
        Ok((data_id, kind))
    }

    /// The ticket, or the request the staff has to accept.
    async fn open(
        &self,
        data_id: &str,
        kind: &PanelType,
        wanted: Wanted<'_>,
    ) -> Result<Workspace, NotDone> {
        let order = Order {
            guild_id: self.guild_id,
            data_id,
            user: self.user,
            kind,
            settings: self.settings,
            lang: &self.lang,
            reason: wanted.subject,
            description: wanted.description,
            existing: None,
            waits_for_room: true,
        };
        if !kind.is_reviewed(self.settings) {
            return order.fulfil(self.engine).await;
        }
        Ok(Workspace {
            ticket: review::ask(self.engine, &order).await?,
            told: said(&self.lang, "y3_ticket_request_sent"),
        })
    }
}
