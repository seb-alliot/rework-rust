//! Taking care of a ticket.
use runique::{prelude::*, sea_orm::Condition, translation::Lang};

use crate::{
    cycle::{
        Actor, NotDone,
        channel::{notices, ticket_channel, welcome},
        finding::home_of,
        said, said_with, settings_of,
        single_change::change_while,
        success,
    },
    handling::agents,
    records::journal::{self, Event},
    setup::settings::TicketSettings,
};
use base_database::data_server::data_server_of;
use base_discord::requests::messages::{Embed, Mentions, Message};
use entities_support::ticket::{ActiveModel, Column, Entity, Model, TicketStatus};
use entities_team::{staff_member as staff, staff_role as grade};

/// What keeps a member from taking a ticket.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    NotOpen,
    /// Someone has it, on a server where nobody takes it from them.
    Held,
    AlreadyMine,
    /// Their grade is under the one of who has it.
    LowerGrade,
}

/// Takes the ticket, by the rules of the server for one already taken. `is_admin`
/// goes over the comparison of grades.
// Bot: ticketActionsService.ts, `claimTicket`.
pub async fn claim(
    engine: &AEngine,
    ticket: Model,
    actor: &Actor<'_>,
    is_admin: bool,
) -> Result<Model, NotDone> {
    let db = &engine.db;
    let lang = journal::spoken(engine, home_of(&ticket)).await;
    let refused = |why: String| Err(NotDone::Refused(why));
    let settings = settings_of(engine, home_of(&ticket), &lang, "tkr_err_not_open").await?;
    match obstacle(db, &settings, &ticket, actor.id, is_admin).await? {
        Some(Obstacle::NotOpen) => return refused(said(&lang, "tkr_err_not_open")),
        Some(Obstacle::Held) => return refused(held(&ticket, &lang)),
        Some(Obstacle::AlreadyMine) => return refused(said(&lang, "tka_err_already_mine")),
        Some(Obstacle::LowerGrade) => return refused(said(&lang, "tka_err_grade")),
        None => {}
    }
    let Some(ticket) = take(engine, &ticket, &settings, &lang, actor).await? else {
        return refused(taken_first(db, &ticket.id, &lang).await?);
    };
    // From the dashboard, a thread isn't told.
    if ticket.channel_id.is_some() {
        let title = said(&lang, "tka_claim_title");
        let notice = said_with(&lang, "tka_claim_notice", &[("name", actor.username)]);
        let notice = success(title, notice).await;
        tell_in_channel(&ticket, &settings, &lang, actor, notice, None).await;
    }
    let log_channel = settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &lang, &ticket, actor, Event::Claimed).await;
    Ok(ticket)
}

/// Why [`take`] gave nothing: who was faster, or that the ticket is no longer open.
pub async fn taken_first(db: &ADb, ticket_id: &str, lang: &Lang) -> Result<String, DbErr> {
    let now = search!(Entity => Id eq ticket_id).first(db).await?;
    let taken = now.filter(|ticket| ticket.status == TicketStatus::Claimed);
    Ok(match taken {
        Some(taken) => held(&taken, lang),
        None => said(lang, "tkr_err_not_open"),
    })
}

/// Says who has the ticket.
fn held(ticket: &Model, lang: &Lang) -> String {
    let names = [&ticket.claimed_by_name, &ticket.claimed_by_id];
    let mut names = names.into_iter().flatten();
    let name = names.find(|name| !name.is_empty());
    let name = name.map_or("?", String::as_str);
    said_with(lang, "tka_err_claimed", &[("name", name)])
}

/// What keeps `user_id` from taking the ticket as it was read, `None` when nothing does.
/// `settings` are those of its server.
pub async fn obstacle(
    db: &ADb,
    settings: &TicketSettings,
    ticket: &Model,
    user_id: &str,
    is_admin: bool,
) -> Result<Option<Obstacle>, DbErr> {
    match ticket.status {
        TicketStatus::Open => return Ok(None),
        TicketStatus::Claimed => {}
        _ => return Ok(Some(Obstacle::NotOpen)),
    }
    if !can_be_taken_over(settings) {
        return Ok(Some(Obstacle::Held));
    }
    if ticket.claimed_by_id.as_deref() == Some(user_id) {
        return Ok(Some(Obstacle::AlreadyMine));
    }
    let is_by_grade = settings.ticket_overclaim_permission == "SUPERIOR_OR_EQUAL";
    let is_under = is_by_grade && !is_admin && is_under_holder(db, ticket, user_id).await?;
    Ok(is_under.then_some(Obstacle::LowerGrade))
}

/// Writes who has the ticket, and opens the writing that waited for them. `None` when it
/// changed since it was read: of two people at once, one takes it.
// Bot: every claim wrote by the identifier alone, and both were told they had it.
pub async fn take(
    engine: &AEngine,
    ticket: &Model,
    settings: &TicketSettings,
    lang: &Lang,
    actor: &Actor<'_>,
) -> Result<Option<Model>, DbErr> {
    let claimed = ActiveModel {
        status: Set(TicketStatus::Claimed),
        claimed_by_id: Set(Some(actor.id.to_string())),
        claimed_by_name: Set(Some(actor.username.to_string())),
        lock_until_claim: Set(false),
        ..<ActiveModel as Default>::default()
    };
    let holder = match ticket.claimed_by_id.as_deref() {
        Some(holder) => Column::ClaimedById.eq(holder),
        None => Column::ClaimedById.is_null(),
    };
    let still = Condition::all().add(holder);
    let taken = change_while(&engine.db, ticket, still, claimed).await?;
    if let Some(taken) = taken.as_ref().filter(|_| ticket.lock_until_claim) {
        ticket_channel::set_writing(taken, settings, lang, false).await;
    }
    Ok(taken)
}

fn can_be_taken_over(settings: &TicketSettings) -> bool {
    settings.ticket_allow_overclaim && settings.ticket_overclaim_permission != "NONE"
}

/// Whether the member's grade is under the one of who has the ticket.
async fn is_under_holder(db: &ADb, ticket: &Model, user_id: &str) -> Result<bool, DbErr> {
    let holder = ticket.claimed_by_id.as_deref().unwrap_or_default();
    let levels = levels(db, home_of(ticket), [holder, user_id]).await?;
    let level = |id: &str| levels.get(id).copied().unwrap_or(0);
    Ok(level(user_id) < level(holder))
}

/// The level of the grade of each of these members, for those of the staff.
// Bot: ticketActionsService.ts, `staffLevel`.
async fn levels(
    db: &ADb,
    guild_id: &str,
    user_ids: [&str; 2],
) -> Result<HashMap<String, i32>, DbErr> {
    let data_id = data_server_of(db, guild_id, staff::Entity).await;
    let data_id = data_id.as_str();
    let held: Vec<(String, String)> = staff::Entity::find()
        .select_only()
        .columns([staff::Column::UserId, staff::Column::Grade])
        .filter(staff::Column::GuildId.eq(data_id))
        .filter(staff::Column::UserId.is_in(user_ids))
        .filter(agents::is_staff(data_id))
        .into_tuple()
        .all(db)
        .await?;
    let names = held.iter().map(|(_, grade)| grade.as_str());
    let grades: HashMap<String, i32> = grade::Entity::find()
        .select_only()
        .columns([grade::Column::Name, grade::Column::Level])
        .filter(grade::Column::GuildId.eq(data_id))
        .filter(grade::Column::Enabled.eq(true))
        .filter(grade::Column::Name.is_in(names))
        .into_tuple::<(String, i32)>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    let levels = held.into_iter().filter_map(|(user_id, grade)| {
        let level = grades.get(&grade)?;
        Some((user_id, *level))
    });
    Ok(levels.collect())
}

/// Writes on the first message of the ticket who has it, and posts `told`, which notifies
/// `mentioned` where it names them.
pub async fn tell_in_channel(
    ticket: &Model,
    settings: &TicketSettings,
    lang: &Lang,
    actor: &Actor<'_>,
    told: Embed,
    mentioned: Option<&str>,
) {
    let channel = match ticket_channel::place_of(ticket) {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let Some(channel) = channel.filter(|channel| channel.is_text() || channel.is_thread()) else {
        return;
    };
    let can_be_taken_over = can_be_taken_over(settings);
    welcome::claim_welcome(&channel.id, ticket, lang, actor, can_be_taken_over).await;
    let told =
        Message::embed(told).notifying(mentioned.map_or(Mentions::Closed, Mentions::of_member));
    notices::tell_claim(&channel.id, &told).await;
}
