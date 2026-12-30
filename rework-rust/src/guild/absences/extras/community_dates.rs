//! What the members take part in: events and giveaways.
use std::borrow::Cow;

use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use super::{Item, Items, Meta, Period, shown_elsewhere};
use base_redis::scheduled_events;
use base_writing::{format::IsoDate, sent_values::date_in};
use entities_community_life::{
    event::{self, EventStatus, EventType},
    giveaway,
};
use guild_core::network::data_server_of;
use sea_query::Func;

/// Discord's own numbers.
const EVENT_ACTIVE: u8 = 2;

const EVENT_COMPLETED: u8 = 3;

const EVENT_CANCELED: u8 = 4;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "event::Entity")]
struct OwnEvent {
    id: String,
    title: String,
    description: Option<String>,
    status: EventStatus,
    discord_event_id: Option<String>,
    trigger_type: Option<String>,
    trigger_value: Option<String>,
}

/// The events of Discord, then those of Kotbo that have a date and no event
/// on Discord.
pub(super) async fn events(
    engine: &AEngine,
    period: Period<'_>,
    sees_tournaments: bool,
    sees_lotteries: bool,
) -> Items {
    let data_id = data_server_of(period.db, period.guild_id, event::Entity).await;
    let ours = search!(event::Entity =>
        GuildId eq data_id, Kind in ([EventType::Custom, EventType::Tournament]),
        Status ne EventStatus::Cancelled)
    .into_select()
    .into_partial_model::<OwnEvent>()
    .all(period.db);
    let read = async {
        tokio::try_join!(
            ours,
            shown_elsewhere(period, sees_tournaments, sees_lotteries)
        )
    };
    let (read, on_discord) = tokio::join!(read, scheduled_events::planned(engine, period.guild_id));
    let (ours, elsewhere) = read?;

    // The last one written wins, as in the bot.
    let ours_on_discord: HashMap<&str, &OwnEvent> = ours
        .iter()
        .filter_map(|event| Some((event.discord_event_id.as_deref()?, event)))
        .collect();
    let mut items = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for planned in on_discord {
        let Some(start) = planned.start.as_deref().and_then(date_in) else {
            continue;
        };
        if elsewhere.contains(&planned.id) || planned.status == EVENT_CANCELED {
            continue;
        }
        let ours = ours_on_discord.get_key_value(planned.id.as_str());
        seen.extend(ours.map(|(id, _)| *id));
        let end = planned.end.as_deref().and_then(date_in);
        if !period.holds(start, end) {
            continue;
        }
        items.push(Item {
            kind: "server_event",
            id: planned.id,
            title: planned.name,
            start: Some(IsoDate(start)),
            end: end.map(IsoDate),
            description: planned.description,
            external_url: Some(planned.url),
            href: ours.map_or("/events".into(), |(_, event)| page_of(event)),
            meta: Meta::ServerEvent {
                status: match planned.status {
                    EVENT_ACTIVE => "ACTIVE",
                    EVENT_COMPLETED => "COMPLETED",
                    _ => "SCHEDULED",
                },
                location: planned.location,
                channel_id: planned.channel_id,
                interested: planned.user_count,
                managed_by_kotbo: ours.is_some(),
            },
        });
    }
    for event in &ours {
        let on_discord = event.discord_event_id.as_deref();
        let is_seen = on_discord.is_some_and(|id| seen.contains(id));
        if is_seen || event.trigger_type.as_deref() != Some("SCHEDULED") {
            continue;
        }
        let start = event.trigger_value.as_deref().and_then(date_in);
        let Some(start) = start.filter(|start| period.holds(*start, None)) else {
            continue;
        };
        items.push(Item {
            kind: "server_event",
            id: format!("kotbo:{}", event.id),
            title: event.title.clone(),
            start: Some(IsoDate(start)),
            end: None,
            description: event.description.clone(),
            external_url: None,
            href: page_of(event),
            meta: Meta::ServerEvent {
                status: event.status.db_value(),
                location: None,
                channel_id: None,
                interested: None,
                managed_by_kotbo: true,
            },
        });
    }
    Ok(items)
}

fn page_of(event: &OwnEvent) -> Cow<'static, str> {
    format!("/events/edit/{}", event.id).into()
}

pub(super) async fn giveaways(period: Period<'_>) -> Items {
    type Row = (
        String,
        String,
        Option<String>,
        NaiveDateTime,
        bool,
        i32,
        String,
        Option<i32>,
    );
    // The participants are counted by the database: a list can be long.
    let joined = Func::cust("cardinality").arg(Expr::col(giveaway::Column::Participants));
    let giveaways: Vec<Row> = giveaway::Entity::find()
        .select_only()
        .columns([
            giveaway::Column::Id,
            giveaway::Column::Prize,
            giveaway::Column::Description,
            giveaway::Column::EndsAt,
            giveaway::Column::Ended,
            giveaway::Column::WinnerCount,
            giveaway::Column::ChannelId,
        ])
        .expr_as(joined, "joined")
        .filter(giveaway::Column::GuildId.eq(period.data_id))
        .filter(giveaway::Column::EndsAt.between(period.start, period.end))
        .into_tuple()
        .all(period.db)
        .await?;
    let shown = giveaways.into_iter().map(
        |(id, prize, description, ends_at, ended, winners, channel_id, joined)| Item {
            kind: "giveaway",
            id,
            title: prize,
            start: Some(IsoDate(ends_at)),
            end: None,
            description,
            external_url: None,
            href: "/giveaways".into(),
            meta: Meta::Giveaway {
                ended,
                participants: joined.unwrap_or(0),
                winner_count: winners,
                channel_id,
            },
        },
    );
    Ok(shown.collect())
}
