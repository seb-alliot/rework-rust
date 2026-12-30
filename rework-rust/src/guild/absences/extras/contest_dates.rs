//! What the members play: tournaments, lotteries, XP boosts.
use runique::prelude::*;
use runique::sea_orm::{Condition, DerivePartialModel};

use super::{Item, Items, Meta, Period, said, staff_dates::CANCELLED};
use base_writing::format::IsoDate;
use entities_community_life::{tournament, tournament_entrant as entrant};
use entities_games::lottery;
use entities_progression::xp_boost as boost;
use guild_core::network::data_server_of;

const MOST_BOOSTS: u64 = 100;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "tournament::Entity")]
struct DatedTournament {
    id: String,
    title: String,
    description: String,
    status: String,
    scheduled_at: Option<NaiveDateTime>,
    started_at: Option<NaiveDateTime>,
    finished_at: Option<NaiveDateTime>,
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
        .into_partial_model::<DatedTournament>()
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
    let shown = tournaments.into_iter().filter_map(|tournament| {
        // When it is planned until it starts, then when it was really played.
        let from = tournament.started_at.or(tournament.scheduled_at)?;
        let to = tournament.started_at.and(tournament.finished_at);
        Some(Item {
            kind: "tournament",
            meta: Meta::Tournament {
                status: tournament.status,
                entrants: entrants.get(&tournament.id).copied().unwrap_or(0),
            },
            id: tournament.id,
            title: tournament.title,
            start: Some(IsoDate(from)),
            end: to.map(IsoDate),
            description: said(tournament.description),
            external_url: None,
            href: "/tournaments".into(),
        })
    });
    Ok(shown.collect())
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "lottery::Entity")]
struct DatedLottery {
    id: String,
    title: String,
    description: String,
    status: String,
    ticket_count: i32,
    ends_at: NaiveDateTime,
    drawn_at: Option<NaiveDateTime>,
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
        .into_partial_model::<DatedLottery>()
        .all(period.db)
        .await?;
    let shown = lotteries.into_iter().map(|lottery| Item {
        kind: "lottery",
        id: lottery.id,
        title: lottery.title,
        start: Some(IsoDate(lottery.drawn_at.unwrap_or(lottery.ends_at))),
        end: None,
        description: said(lottery.description),
        external_url: None,
        href: "/lotteries".into(),
        meta: Meta::Lottery {
            status: lottery.status,
            tickets: lottery.ticket_count,
        },
    });
    Ok(shown.collect())
}

/// The boosts of the whole server: the one of a birthday is its member's own.
/// Without a name, the title is left empty: the page makes one of its
/// multiplier, in its language.
pub(super) async fn xp_boosts(period: Period<'_>) -> Items {
    let data_id = data_server_of(period.db, period.guild_id, boost::Entity).await;
    let boosts = search!(
        boost::Entity =>
        GuildId eq data_id,
        UserId isnull,
        StartsAt lte period.end,
        EndsAt gte period.start
    )
    .limit(MOST_BOOSTS)
    .all(period.db)
    .await?;
    let shown = boosts.into_iter().map(|boost| Item {
        kind: "xp_boost",
        id: boost.id,
        title: boost.label.unwrap_or_default(),
        start: Some(IsoDate(boost.starts_at)),
        end: Some(IsoDate(boost.ends_at)),
        description: None,
        external_url: None,
        href: "/leveling/gains".into(),
        meta: Meta::XpBoost {
            multiplier: boost.multiplier,
            channel_id: boost.announce_channel_id,
        },
    });
    Ok(shown.collect())
}
