//! `GET /api/user/me/tournaments`: how the signed-in member did in the tournaments of
//! each server they are in, alone or in a team. A name entered by the staff isn't here:
//! nothing ties it to an account.
use runique::prelude::*;

use super::{TOURNAMENTS, loading::load};
use base_auth::signed_in::SignedIn;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_community_life::{
    tournament::{self, Entity, Model},
    tournament_entrant as entrant, tournament_team as team, tournament_team_member as player,
};
use guild_core::user::member_space::{OfferedServer, offered_among};
use runique::sea_orm::QueryTrait;

/// The entries read, whatever the server.
const MOST_READ: u64 = 200;
/// The tournaments of one server.
const MOST_OF_SERVER: usize = 20;
const NOT_STARTED: &str = "REGISTRATION";
/// A draft isn't public, and one cancelled has nothing to show.
const SHOWN: [&str; 3] = [NOT_STARTED, "RUNNING", "FINISHED"];
const PODIUM: i64 = 3;

#[derive(Serialize)]
struct Answer<'a> {
    guilds: Vec<OfServer<'a>>,
}

#[derive(Serialize)]
struct OfServer<'a> {
    #[serde(flatten)]
    server: OfferedServer,
    totals: Totals,
    tournaments: Vec<Played<'a>>,
}

/// Of the tournaments listed that have started.
#[derive(Default, Serialize)]
struct Totals {
    played: usize,
    titles: usize,
    podiums: usize,
    wins: i64,
    losses: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Played<'a> {
    /// `None` while they still play.
    placement: Option<i64>,
    wins: i64,
    losses: i64,
    tournament_id: &'a str,
    title: &'a str,
    status: &'a str,
    /// When it ended, else started, else is to start.
    date: Option<IsoDate>,
    /// The public page of its board.
    path: String,
}

/// `GET /api/user/me/tournaments`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let user_id = session.user_id.as_str();
    let with_teams = team::Entity::find()
        .select_only()
        .column(team::Column::EntrantId)
        .inner_join(player::Entity)
        .filter(player::Column::UserId.eq(user_id))
        .filter(team::Column::EntrantId.is_not_null())
        .into_query();
    let entries: Vec<(String, String, String)> = entrant::Entity::find()
        .select_only()
        .columns([
            entrant::Column::Id,
            entrant::Column::GuildId,
            entrant::Column::TournamentId,
        ])
        .inner_join(Entity)
        .filter(tournament::Column::Status.is_in(SHOWN))
        .filter(
            runique::sea_orm::Condition::any()
                .add(entrant::Column::UserId.eq(user_id))
                .add(entrant::Column::Id.in_subquery(with_teams)),
        )
        .order_by_desc(tournament::Column::CreatedAt)
        .limit(MOST_READ)
        .into_tuple()
        .all(db)
        .await?;
    // By server: the entry, then the tournament, the latest first.
    let mut entered: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (entrant_id, guild_id, tournament_id) in entries {
        let entries = entered.entry(guild_id).or_default();
        if entries.len() < MOST_OF_SERVER {
            entries.push((entrant_id, tournament_id));
        }
    }
    let guild_ids: Vec<String> = entered.keys().cloned().collect();
    let servers = offered_among(&engine, user_id, guild_ids, TOURNAMENTS).await?;

    let ids: Vec<&str> = servers
        .iter()
        .filter_map(|server| entered.get(&server.guild_id))
        .flatten()
        .map(|(_, tournament_id)| tournament_id.as_str())
        .collect();
    let tournaments = if ids.is_empty() {
        Vec::new()
    } else {
        search!(Entity => Id in (ids)).all(db).await?
    };
    let asked: Vec<&Model> = tournaments.iter().collect();
    let boards = load(db, &asked).await?;
    let known: HashMap<&str, &Model> = tournaments
        .iter()
        .map(|one| (one.id.as_str(), one))
        .collect();

    let played = |(entrant_id, tournament_id): &(String, String)| {
        let tournament = *known.get(tournament_id.as_str())?;
        let standings = &boards.get(tournament_id)?.board.standings;
        let own = standings
            .iter()
            .find(|standing| *standing.entrant.id == **entrant_id)?;
        let date = tournament
            .finished_at
            .or(tournament.started_at)
            .or(tournament.scheduled_at);
        Some(Played {
            placement: own.placement,
            wins: own.wins,
            losses: own.losses,
            tournament_id: &tournament.id,
            title: &tournament.title,
            status: &tournament.status,
            date: date.map(IsoDate),
            path: format!("/{}/brackets/{}", tournament.guild_id, tournament.id),
        })
    };
    let guilds = servers
        .into_iter()
        .filter_map(|server| {
            let entries = entered.get(&server.guild_id)?;
            let tournaments: Vec<Played<'_>> = entries.iter().filter_map(played).collect();
            (!tournaments.is_empty()).then(|| OfServer {
                totals: Totals::of(&tournaments),
                server,
                tournaments,
            })
        })
        .collect();
    Ok(Json(Answer { guilds }).into_response())
}

impl Totals {
    fn of(tournaments: &[Played<'_>]) -> Self {
        let mut totals = Self::default();
        for played in tournaments.iter().filter(|one| one.status != NOT_STARTED) {
            totals.played += 1;
            totals.titles += usize::from(played.placement == Some(1));
            totals.podiums += usize::from(played.placement.is_some_and(|place| place <= PODIUM));
            totals.wins += played.wins;
            totals.losses += played.losses;
        }
        totals
    }
}
