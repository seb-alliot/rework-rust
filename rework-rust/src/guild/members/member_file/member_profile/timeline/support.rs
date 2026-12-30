//! The tickets the member opened and how they rated the support.
use runique::sea_orm::DerivePartialModel;
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Actor, Event, Page, SUPPORT, shortened, span};
use base_database::data_server::data_server_of;
use entities_support::{ticket, ticket_satisfaction as rating};

const RATINGS_PAGE: &str = "/tickets/satisfaction";

/// From this rating up the member is pleased, down to that one they aren't.
const GOOD_RATING: i32 = 4;
const BAD_RATING: i32 = 2;

/// What the timeline reads of a ticket.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "ticket::Entity")]
struct Opened {
    id: String,
    ticket_type_label: Option<String>,
    reason: String,
    claimed_by_id: Option<String>,
    claimed_by_name: Option<String>,
    closed_by_id: Option<String>,
    closed_by_name: Option<String>,
    created_at: NaiveDateTime,
    closed_at: Option<NaiveDateTime>,
}

pub async fn tickets(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let data_id = data_server_of(db, page.servers.own, ticket::Entity).await;
    let tickets = search!(ticket::Entity =>
        GuildId eq data_id, UserId eq page.user_id, CreatedAt lt page.before,
        desc CreatedAt)
    .into_select()
    .limit(page.size)
    .into_partial_model::<Opened>()
    .all(db)
    .await?;

    let mut events = Vec::new();
    for ticket in tickets {
        let title = match ticket.ticket_type_label.as_deref() {
            Some(kind) if !kind.is_empty() => tf("api.member_event_ticket_of", &[kind]).into(),
            _ => t("api.member_event_ticket"),
        };
        let link = format!("/tickets?ticket={}", ticket.id);
        events.push(
            Event::new(
                SUPPORT,
                "ticket.created",
                format!("ticket:{}", ticket.id),
                ticket.created_at,
                title,
            )
            .described(shortened(Some(&ticket.reason)))
            .by(Actor::if_any(ticket.claimed_by_id, ticket.claimed_by_name))
            .linked(link.clone())
            .toned("info"),
        );

        if let Some(closed) = ticket.closed_at.filter(|closed| *closed < page.before) {
            let open_for = span((closed - ticket.created_at).num_seconds()).unwrap_or_default();
            let open_for = tf("api.member_event_ticket_open_for", &[open_for]);
            events.push(
                Event::new(
                    SUPPORT,
                    "ticket.closed",
                    format!("ticket-closed:{}", ticket.id),
                    closed,
                    t("api.member_event_ticket_closed"),
                )
                .described(Some(open_for.trim().to_string()))
                .by(Actor::if_any(ticket.closed_by_id, ticket.closed_by_name))
                .linked(link),
            );
        }
    }
    Ok(events)
}

pub async fn ratings(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let data_id = data_server_of(db, page.servers.own, rating::Entity).await;
    let ratings = search!(
        rating::Entity =>
        GuildId eq data_id,
        UserId eq page.user_id,
        CreatedAt lt page.before,
        desc CreatedAt
    )
    .limit(page.size)
    .all(db)
    .await?;
    let events = ratings.into_iter().map(|rating| {
        let tone = match rating.rating {
            stars if stars >= GOOD_RATING => "success",
            stars if stars <= BAD_RATING => "warning",
            _ => "neutral",
        };
        Event::new(
            SUPPORT,
            "ticket.rated",
            format!("rating:{}", rating.id),
            rating.created_at,
            tf("api.member_event_rated", &[rating.rating]),
        )
        .described(shortened(rating.comment.as_deref()))
        .by(Actor::if_any(rating.staff_id, None))
        .linked(RATINGS_PAGE)
        .toned(tone)
    });
    Ok(events.collect())
}
