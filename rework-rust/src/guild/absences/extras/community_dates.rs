//! What the members take part in: events, giveaways, tournaments, lotteries,
//! XP boosts.
use runique::prelude::{serde_json::json, *};
use sea_orm::Condition;

use super::{Items, Period, non_empty_text, shown_elsewhere, staff_dates::CANCELLED};
use base_cache::scheduled_events;
use base_writing::{format::iso_date, sent_values::date_in};
use entities_community_life::{
    event::{self, EventStatus, EventType},
    giveaway, tournament, tournament_entrant as entrant,
};
use entities_games::lottery;
use entities_progression::xp_boost as boost;
use sea_query::Func;

const MOST_BOOSTS: u64 = 100;

/// Discord's own numbers.
const EVENT_ACTIVE: i64 = 2;

const EVENT_COMPLETED: i64 = 3;

const EVENT_CANCELED: i64 = 4;

/// The events of Discord, then those of Kotbo that have a date and no event
/// on Discord.
pub(super) async fn events(
    engine: &AEngine,
    period: Period<'_>,
    sees_tournaments: bool,
    sees_lotteries: bool,
) -> Items {
    let ours = event::Entity::find()
        .filter(event::Column::GuildId.eq(period.data_id))
        .filter(event::Column::Kind.is_in([EventType::Custom, EventType::Tournament]))
        .filter(event::Column::Status.ne(EventStatus::Cancelled))
        .all(period.db);
    let read = async {
        tokio::try_join!(
            ours,
            shown_elsewhere(period, sees_tournaments, sees_lotteries)
        )
    };
    let (read, on_discord) =
        tokio::join!(read, scheduled_events::of_server(engine, period.guild_id));
    let (ours, elsewhere) = read?;

    let mut items = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for planned in &on_discord {
        let id = planned["id"].as_str().unwrap_or_default();
        let status = planned["status"].as_i64();
        let Some(start) = planned["start"].as_str().and_then(date_in) else {
            continue;
        };
        if elsewhere.contains(id) || status == Some(EVENT_CANCELED) {
            continue;
        }
        seen.insert(id);
        if !period.holds(start, planned["end"].as_str().and_then(date_in)) {
            continue;
        }
        // The last one written wins, as in the bot.
        let ours = ours
            .iter()
            .rfind(|event| event.discord_event_id.as_deref() == Some(id));
        let href = ours.map_or_else(
            || "/events".to_string(),
            |event| format!("/events/edit/{}", event.id),
        );
        let status = match status {
            Some(EVENT_ACTIVE) => "ACTIVE",
            Some(EVENT_COMPLETED) => "COMPLETED",
            _ => "SCHEDULED",
        };
        items.push(json!({
            "kind": "server_event",
            "id": id,
            "title": planned["name"],
            "start": planned["start"],
            "end": planned["end"],
            "description": planned["description"],
            "href": href,
            "externalUrl": planned["url"],
            "meta": {
                "status": status,
                "location": planned["location"],
                "channelId": planned["channelId"],
                "interested": planned["userCount"],
                "managedByKotbo": ours.is_some(),
            },
        }));
    }
    for event in &ours {
        let is_seen = event
            .discord_event_id
            .as_deref()
            .is_some_and(|id| seen.contains(id));
        if is_seen || event.trigger_type.as_deref() != Some("SCHEDULED") {
            continue;
        }
        let start = event.trigger_value.as_deref().and_then(date_in);
        let Some(start) = start.filter(|start| period.holds(*start, None)) else {
            continue;
        };
        items.push(json!({
            "kind": "server_event",
            "id": format!("kotbo:{}", event.id),
            "title": event.title,
            "start": iso_date(&start),
            "description": event.description,
            "href": format!("/events/edit/{}", event.id),
            "meta": {
                "status": event.status.db_value(),
                "location": null,
                "channelId": null,
                "interested": null,
                "managedByKotbo": true,
            },
        }));
    }
    Ok(items)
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
        |(id, prize, description, ends_at, ended, winners, channel_id, joined)| {
            json!({
                "kind": "giveaway",
                "id": id,
                "title": prize,
                "start": iso_date(&ends_at),
                "description": description,
                "href": "/giveaways",
                "meta": {
                    "ended": ended,
                    "participants": joined.unwrap_or(0),
                    "winnerCount": winners,
                    "channelId": channel_id,
                },
            })
        },
    );
    Ok(shown.collect())
}

/// Planned in the period, or started before its end and not over before its
/// start.
pub(super) async fn tournaments(period: Period<'_>) -> Items {
    let is_planned = Condition::all()
        .add(tournament::Column::StartedAt.is_null())
        .add(tournament::Column::ScheduledAt.between(period.start, period.end));
    let is_played = Condition::all()
        .add(tournament::Column::StartedAt.lte(period.end))
        .add(
            Condition::any()
                .add(tournament::Column::FinishedAt.is_null())
                .add(tournament::Column::FinishedAt.gte(period.start)),
        );
    let tournaments = tournament::Entity::find()
        .filter(tournament::Column::GuildId.eq(period.data_id))
        .filter(tournament::Column::Status.ne(CANCELLED))
        .filter(Condition::any().add(is_planned).add(is_played))
        .all(period.db)
        .await?;
    if tournaments.is_empty() {
        return Ok(Vec::new());
    }
    let ids = tournaments.iter().map(|tournament| tournament.id.as_str());
    let entrants: HashMap<String, i64> = entrant::Entity::find()
        .select_only()
        .column(entrant::Column::TournamentId)
        .column_as(entrant::Column::Id.count(), "entrants")
        .filter(entrant::Column::TournamentId.is_in(ids))
        .group_by(entrant::Column::TournamentId)
        .into_tuple::<(String, i64)>()
        .all(period.db)
        .await?
        .into_iter()
        .collect();
    let shown = tournaments.iter().filter_map(|tournament| {
        // When it is planned until it starts, then when it was really played.
        let from = tournament.started_at.or(tournament.scheduled_at)?;
        let to = tournament.started_at.and(tournament.finished_at);
        Some(json!({
            "kind": "tournament",
            "id": tournament.id,
            "title": tournament.title,
            "start": iso_date(&from),
            "end": to.as_ref().map(iso_date),
            "description": non_empty_text(&tournament.description),
            "href": "/tournaments",
            "meta": {
                "status": tournament.status,
                "entrants": entrants.get(tournament.id.as_str()).copied().unwrap_or(0),
            },
        }))
    });
    Ok(shown.collect())
}

/// When they were drawn, else when they will be.
pub(super) async fn lotteries(period: Period<'_>) -> Items {
    let will_be = Condition::all()
        .add(lottery::Column::DrawnAt.is_null())
        .add(lottery::Column::EndsAt.between(period.start, period.end));
    let drawn = lottery::Column::DrawnAt.between(period.start, period.end);
    let lotteries = lottery::Entity::find()
        .filter(lottery::Column::GuildId.eq(period.data_id))
        .filter(lottery::Column::Status.ne(CANCELLED))
        .filter(Condition::any().add(will_be).add(drawn))
        .all(period.db)
        .await?;
    let shown = lotteries.iter().map(|lottery| {
        json!({
            "kind": "lottery",
            "id": lottery.id,
            "title": lottery.title,
            "start": iso_date(lottery.drawn_at.as_ref().unwrap_or(&lottery.ends_at)),
            "description": non_empty_text(&lottery.description),
            "href": "/lotteries",
            "meta": { "status": lottery.status, "tickets": lottery.ticket_count },
        })
    });
    Ok(shown.collect())
}

/// The boosts of the whole server: the one of a birthday is its member's own.
/// Without a name, the title is left empty: the page makes one of its
/// multiplier, in its language.
pub(super) async fn xp_boosts(period: Period<'_>) -> Items {
    let boosts = boost::Entity::find()
        .filter(boost::Column::GuildId.eq(period.data_id))
        .filter(boost::Column::UserId.is_null())
        .filter(boost::Column::StartsAt.lte(period.end))
        .filter(boost::Column::EndsAt.gte(period.start))
        .limit(MOST_BOOSTS)
        .all(period.db)
        .await?;
    let shown = boosts.iter().map(|boost| {
        json!({
            "kind": "xp_boost",
            "id": boost.id,
            "title": boost.label.as_deref().unwrap_or_default(),
            "start": iso_date(&boost.starts_at),
            "end": iso_date(&boost.ends_at),
            "href": "/leveling/gains",
            "meta": {
                "multiplier": boost.multiplier,
                "channelId": boost.announce_channel_id,
            },
        })
    });
    Ok(shown.collect())
}
