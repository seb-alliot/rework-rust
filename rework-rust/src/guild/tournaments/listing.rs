//! `GET /tournaments`: the latest tournaments of the server, how far those
//! under way are, and who won the others.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::{
    TOURNAMENTS,
    loading::{FINISHED, RUNNING, load},
    shown_tournament,
};
use base_cache::scheduled_events;
use base_discord::rights::bot_rights;
use base_web::response::Failure;
use entities_community_life::{
    tournament::{Column, Entity, Model},
    tournament_entrant as entrant,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const LISTED: u64 = 50;

/// The one announced as the winner.
fn announced(tournament: &Model) -> Option<&str> {
    let champion = tournament.announced_champion_id.as_deref();
    champion.filter(|id| !id.is_empty() && tournament.status == FINISHED)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentsAnswer {
    pub can_create_events: Option<bool>,
    pub tournaments: Vec<ListedTournament>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedTournament {
    #[serde(flatten)]
    pub tournament: Value,
    pub entrant_count: i64,
    /// While it runs.
    pub progress: Option<Progress>,
    /// Once it is over.
    pub champion: Option<String>,
    /// Those interested in its event on Discord.
    pub interested: Option<i64>,
}

/// How many matches are played.
#[derive(Serialize)]
pub struct Progress {
    pub played: usize,
    pub total: usize,
}

/// `GET /tournaments`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, TOURNAMENTS).await?;
    let guild_id = member.guild_id.as_str();
    let tournaments = Entity::find()
        .filter(Column::GuildId.eq(data_server(db, guild_id).await))
        .order_by_desc(Column::CreatedAt)
        .limit(LISTED)
        .all(db)
        .await?;

    let ids = || tournaments.iter().map(|one| one.id.as_str());
    let entrant_counts = entrant::Entity::find()
        .select_only()
        .column(entrant::Column::TournamentId)
        .column_as(entrant::Column::Id.count(), "entrants")
        .filter(entrant::Column::TournamentId.is_in(ids()))
        .group_by(entrant::Column::TournamentId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let champions = entrant::Entity::find()
        .select_only()
        .column(entrant::Column::TournamentId)
        .column(entrant::Column::Name)
        .filter(entrant::Column::Id.is_in(tournaments.iter().filter_map(announced)))
        .into_tuple::<(String, String)>()
        .all(db);
    // One that ended without a winner announced (a draw, an old one) is worked
    // out again too.
    let to_work_out: Vec<&Model> = tournaments
        .iter()
        .filter(|one| one.status == RUNNING || (one.status == FINISHED && announced(one).is_none()))
        .collect();
    let events: Vec<&str> = tournaments
        .iter()
        .filter_map(|one| one.discord_event_id.as_deref())
        .collect();
    let (read, interested, bot) = tokio::join!(
        async { tokio::try_join!(entrant_counts, champions, load(db, &to_work_out)) },
        scheduled_events::interested(&engine, guild_id, &events),
        bot_rights::on_server(guild_id),
    );
    let (entrant_counts, champions, boards) = read?;
    let entrant_counts: HashMap<String, i64> = entrant_counts.into_iter().collect();
    let mut champions: HashMap<String, String> = champions.into_iter().collect();

    let tournaments = tournaments
        .iter()
        .map(|tournament| {
            let id = tournament.id.as_str();
            let board = boards.get(id).map(|loaded| &loaded.board);
            let progress = board
                .filter(|_| tournament.status == RUNNING)
                .map(|board| board.progress())
                .map(|(played, total)| Progress { played, total });
            let champion = (tournament.status == FINISHED)
                .then(|| {
                    let worked_out = || Some(board?.champion.as_ref()?.name.to_string());
                    champions.remove(id).or_else(worked_out)
                })
                .flatten();
            let event = tournament.discord_event_id.as_deref().unwrap_or_default();
            ListedTournament {
                tournament: shown_tournament(tournament),
                entrant_count: entrant_counts.get(id).copied().unwrap_or(0),
                progress,
                champion,
                interested: interested.get(event).copied(),
            }
        })
        .collect();
    Ok(Json(TournamentsAnswer {
        can_create_events: bot.and_then(|bot| bot.can_create_events),
        tournaments,
    })
    .into_response())
}
