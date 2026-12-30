//! The private thread, or the ticket, a member closed to private messages gets their
//! link in.
use runique::{prelude::*, translation::Lang};

use super::{Fallback, FallbackKind, Parcel};
use crate::bot_texts::said;
use base_database::db::{now, short_id};
use base_discord::{
    requests::{
        changes::Target,
        messages::{Mentions, Message, post},
    },
    rights::permissions::{EMBED_LINKS, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        channels,
        server::{Member, kind},
        threads::{self, NewThread, ThreadState},
    },
};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_servers::guild;
use entities_support::ticket::{self, TicketStatus};
use guild_core::network::data_server_of;

const LONGEST_NAME: usize = 100;
const A_WEEK: u32 = 10_080;

/// Where the server opens what the member can't get in private.
type Places = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// `None` when neither the thread nor the ticket could be opened.
pub(super) async fn open(
    db: &ADb,
    parcel: &Parcel<'_>,
    member: &Member,
    message: Message,
) -> Option<Fallback> {
    match open_somewhere(db, parcel, member, message).await {
        Ok(fallback) => Some(fallback),
        Err(error) => {
            let guild_id = parcel.server.id();
            tracing::error!(
                ?error,
                guild_id,
                "lien de vérification impossible à déposer"
            );
            None
        }
    }
}

async fn open_somewhere(
    db: &ADb,
    parcel: &Parcel<'_>,
    member: &Member,
    message: Message,
) -> Result<Fallback, Failure> {
    let places: Option<Places> = guild::Entity::find_by_id(parcel.server.id())
        .select_only()
        .columns([
            guild::Column::VerificationFallbackChannelId,
            guild::Column::VerificationChannelId,
            guild::Column::TicketCategoryId,
            guild::Column::TicketStaffRoleId,
            guild::Column::ModeratorRoleId,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let (own, usual, category, staff_role, moderator_role) = places.unwrap_or_default();
    let is_set = |id: &String| !id.is_empty();
    let message = addressed(parcel, message);

    if let Some(parent) = own.filter(is_set).or(usual.filter(is_set)) {
        match open_thread(parcel, member, &parent, &message).await {
            Ok(Some(thread)) => return Ok(thread),
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(
                    ?error,
                    parent,
                    "fil de vérification impossible, ticket à la place"
                );
            }
        }
    }
    let ticket = TicketPlace {
        category_id: category.filter(is_set),
        staff_role_id: staff_role.filter(is_set),
        moderator_role_id: moderator_role.filter(is_set),
    };
    open_ticket(db, parcel, member, ticket, &message).await
}

/// The same message, which calls the member: they alone are notified.
fn addressed(parcel: &Parcel<'_>, message: Message) -> Message {
    let user_id = parcel.user.id.as_str();
    let content = said(
        parcel.lang,
        "x8_verifdelivery_fallback_content",
        &[("userId", user_id), ("reason", parcel.reason)],
    );
    Message {
        content: Some(content),
        mentions: Mentions::of_member(user_id),
        ..message
    }
}

/// `None` when the channel is gone or can't hold a private thread.
async fn open_thread(
    parcel: &Parcel<'_>,
    member: &Member,
    parent_id: &str,
    message: &Message,
) -> Result<Option<Fallback>, Failure> {
    let parent = parcel.server.channel(parent_id);
    if !parent.is_some_and(|parent| parent.kind == kind::TEXT) {
        return Ok(None);
    }
    let lang = parcel.lang;
    let name = said(
        lang,
        "x8_verifdelivery_thread_name",
        &[("username", &member.user.username)],
    );
    let reason = said(
        lang,
        "x8_verifdelivery_thread_reason",
        &[("tag", &parcel.user.tag)],
    );
    let thread = NewThread {
        name: cut_text(&name, LONGEST_NAME),
        is_private: true,
        is_open_to_invites: false,
        minutes_before_archive: Some(A_WEEK),
    };
    let thread_id = threads::open(parent_id, kind::TEXT, &thread, &reason).await?;
    if let Err(error) = threads::add_member(&thread_id, member.id()).await {
        tracing::warn!(%error, thread_id, "membre non ajouté au fil de vérification");
    }
    post(&thread_id, message).await?;
    Ok(Some(Fallback {
        kind: FallbackKind::Thread,
        channel_id: thread_id,
    }))
}

struct TicketPlace {
    category_id: Option<String>,
    staff_role_id: Option<String>,
    moderator_role_id: Option<String>,
}

async fn open_ticket(
    db: &ADb,
    parcel: &Parcel<'_>,
    member: &Member,
    place: TicketPlace,
    message: &Message,
) -> Result<Fallback, Failure> {
    const SEES: u128 = VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY | EMBED_LINKS;

    let (server, lang) = (parcel.server, parcel.lang);
    let category_id = place.category_id.filter(|id| {
        let category = server.channel(id);
        category.is_some_and(|category| category.kind == kind::CATEGORY)
    });
    let mut rules = vec![
        NewRule::new(Target::Role(server.id()), 0, VIEW_CHANNEL),
        NewRule::new(Target::Member(member.id()), SEES, 0),
    ];
    let mut staff: Vec<&str> = [&place.staff_role_id, &place.moderator_role_id]
        .into_iter()
        .filter_map(|id| id.as_deref())
        .filter(|id| server.roles.iter().any(|role| role.id == *id))
        .collect();
    staff.dedup();
    rules.extend(
        staff
            .into_iter()
            .map(|id| NewRule::new(Target::Role(id), SEES, 0)),
    );

    let username = member.user.username.as_str();
    let letters: String = username
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_lowercase())
        .collect();
    let letters = if letters.is_empty() {
        said(lang, "x8_verifdelivery_default_username", &[])
    } else {
        letters
    };
    let name = format!("verif-{letters}");
    let settings = ChannelSettings {
        name: Some(cut_text(&name, LONGEST_NAME).to_string()),
        kind: Some(kind::TEXT),
        topic: Some(said(
            lang,
            "x8_verifdelivery_ticket_topic",
            &[("username", username)],
        )),
        parent_id: category_id.clone(),
        rules: Some(rules),
        ..ChannelSettings::default()
    };
    let channel = channel_changes::create(server.id(), &settings, "").await?;

    let label = said(lang, "x8_verifdelivery_ticket_type", &[]);
    ticket::ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_server_of(db, server.id(), ticket::Entity).await),
        origin_guild_id: Set(Some(server.id().to_string())),
        channel_id: Set(Some(channel.id.clone())),
        mode: Set("CHANNEL".to_string()),
        ticket_type_label: Set(Some(label.clone())),
        staff_role_id: Set(place.staff_role_id),
        category_id: Set(category_id),
        user_id: Set(member.id().to_string()),
        username: Set(username.to_string()),
        reason: Set(label),
        description: Set(parcel.reason.to_string()),
        status: Set(TicketStatus::Open),
        ..Default::default()
    }
    .insert(db)
    .await?;
    post(&channel.id, message).await?;
    Ok(Fallback {
        kind: FallbackKind::Ticket,
        channel_id: channel.id,
    })
}

/// Closes what was opened for the member once they proved who they are.
pub async fn close(db: &ADb, guild_id: &str, fallback: &Fallback, lang: Lang) {
    let closed = async {
        let Some(channel) = channels::to_write_in(guild_id, &fallback.channel_id).await? else {
            return Ok(());
        };
        if channel.is_thread() {
            let said = said(lang, "x8_verifdelivery_close_thread", &[]);
            if let Err(error) = post(&channel.id, &Message::text(said)).await {
                tracing::debug!(%error, "fin de vérification non dite dans le fil");
            }
            let state = ThreadState {
                is_locked: Some(true),
                is_archived: Some(true),
            };
            threads::set_state(&channel.id, state, "").await?;
        } else if matches!(fallback.kind, FallbackKind::Ticket) && channel.is_text() {
            let text = said(lang, "x8_verifdelivery_close_ticket", &[]);
            if let Err(error) = post(&channel.id, &Message::text(text)).await {
                tracing::debug!(%error, "fin de vérification non dite dans le ticket");
            }
            close_ticket(db, guild_id, &channel.id, lang).await?;
        }
        Ok::<_, Failure>(())
    };
    if let Err(error) = closed.await {
        tracing::warn!(?error, guild_id, "salon de vérification non fermé");
    }
}

async fn close_ticket(db: &ADb, guild_id: &str, channel_id: &str, lang: Lang) -> Result<(), DbErr> {
    let closed = ticket::ActiveModel {
        status: Set(TicketStatus::Closed),
        closed_at: Set(Some(now())),
        closed_by_name: Set(Some(said(lang, "x8_verifdelivery_closed_by", &[]))),
        updated_at: Set(now()),
        ..Default::default()
    };
    ticket::Entity::update_many()
        .set(closed)
        .filter(ticket::Column::GuildId.eq(data_server_of(db, guild_id, ticket::Entity).await))
        .filter(ticket::Column::ChannelId.eq(channel_id))
        .filter(ticket::Column::Status.eq(TicketStatus::Open))
        .exec(db)
        .await?;
    Ok(())
}
