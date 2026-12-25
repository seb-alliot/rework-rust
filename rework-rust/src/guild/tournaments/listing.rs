//! `GET /tournaments`: the latest tournaments of the server, how far those
//! under way are, and who won the others.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    TOURNAMENTS,
    board::phases,
    loading::{FINISHED, RUNNING, load},
};
use base::{
    common::{database::whole_row::whole_row, web::response::Failure},
    discord::{rights::bot_rights, server_content::scheduled_events},
};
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
    pub tournaments: Vec<Value>,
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
    let champions: HashMap<String, String> = champions.into_iter().collect();

    let tournaments: Vec<Value> = tournaments
        .iter()
        .map(|tournament| {
            let id = tournament.id.as_str();
            let board = boards.get(id).map(|loaded| &loaded.board);
            let progress = board
                .filter(|_| tournament.status == RUNNING)
                .map(|board| board.progress())
                .map(|(played, total)| json!({ "played": played, "total": total }));
            let worked_out = || board?.champion.as_ref().map(|champion| &champion.name);
            let champion = champions
                .get(id)
                .or_else(worked_out)
                .filter(|_| tournament.status == FINISHED);
            let event = tournament.discord_event_id.as_deref().unwrap_or_default();
            let mut line = whole_row(tournament);
            line["phases"] = json!(phases::read(&tournament.phases));
            line["entrantCount"] = json!(entrant_counts.get(id).unwrap_or(&0));
            line["progress"] = json!(progress);
            line["champion"] = json!(champion);
            line["interested"] = json!(interested.get(event));
            line
        })
        .collect();
    Ok(Json(TournamentsAnswer {
        can_create_events: bot.and_then(|bot| bot.can_create_events),
        tournaments,
    })
    .into_response())
}
