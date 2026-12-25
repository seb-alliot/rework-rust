//! `GET /tournaments/{tournament_id}`: one tournament, its entrants, its
//! waiting list and its board.
use crate::board::Board;
use crate::board::draw::Draw;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{
    TOURNAMENTS, TournamentInPath,
    board::{Schedule, phases},
    loading::load,
};
use base::{
    common::{
        database::whole_row::whole_row,
        web::response::Failure,
        writing::{format::iso_date, name_order::place_of},
    },
    discord::people::present_members::{Known, known_members, usual_picture},
};
use entities_community_life::{
    tournament::{Column, Entity},
    tournament_match_slot as slot, tournament_team as team, tournament_team_member as player,
    tournament_waiter as waiter,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 64;

struct Team {
    code: String,
    /// The captain first.
    players: Vec<Value>,
}

/// The teams that hold a place, by entrant.
async fn teams(db: &ADb, tournament_id: &str) -> Result<HashMap<String, Team>, DbErr> {
    let teams = team::Entity::find()
        .filter(team::Column::TournamentId.eq(tournament_id))
        .filter(team::Column::EntrantId.is_not_null())
        .all(db);
    let players = player::Entity::find()
        .filter(player::Column::TournamentId.eq(tournament_id))
        .order_by_asc(player::Column::CreatedAt)
        .order_by_asc(player::Column::Id)
        .all(db);
    let (teams, players) = tokio::try_join!(teams, players)?;
    let mut players_of: HashMap<String, Vec<Value>> = HashMap::new();
    for player in players {
        let line = json!({ "userId": player.user_id, "name": player.name });
        let team_id = player.team_id.clone();
        players_of.entry(team_id).or_default().push(line);
    }
    Ok(teams
        .into_iter()
        .filter_map(|team| {
            let players = players_of.remove(team.id.as_str()).unwrap_or_default();
            let code = team.code;
            Some((team.entrant_id?, Team { code, players }))
        })
        .collect())
}

/// The picture of a member, `None` once they left.
fn picture(user_id: &str, known: &HashMap<String, Known>) -> Option<String> {
    let who = known.get(user_id)?;
    who.shown_here().or(who.account_here())?;
    let own = who.picture_here().filter(|picture| !picture.is_empty());
    Some(own.map_or_else(|| usual_picture(user_id), str::to_string))
}

#[derive(Serialize)]
pub struct SheetAnswer<'a> {
    pub tournament: Value,
    pub entrants: Vec<ShownParticipant<'a>>,
    pub waiters: Vec<ListedWaiter<'a>>,
    pub board: &'a Board,
    pub draw: Option<&'a Draw>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedWaiter<'a> {
    pub user_id: &'a str,
    pub name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownParticipant<'a> {
    pub id: &'a str,
    pub user_id: Option<&'a str>,
    pub name: &'a str,
    pub seed: i64,
    pub avatar_url: Option<String>,
    pub withdrawn: bool,
    pub members: Vec<Value>,
    pub team_code: Option<String>,
}

/// `GET /tournaments/{tournament_id}`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, TOURNAMENTS).await?;
    let guild_id = member.guild_id.as_str();
    let tournament = Entity::find_by_id(tournament_id.as_str())
        .filter(Column::GuildId.eq(data_server(db, guild_id).await))
        .one(db)
        .await?;
    let Some(tournament) = tournament else {
        let why = json!({ "error": t("api.tournament_not_found"), "code": "tournament_not_found" });
        return Err(Failure::Refused(StatusCode::NOT_FOUND, why));
    };

    let asked = [&tournament];
    let slots = slot::Entity::find()
        .filter(slot::Column::TournamentId.eq(tournament_id.as_str()))
        .all(db);
    let waiters = waiter::Entity::find()
        .filter(waiter::Column::TournamentId.eq(tournament_id.as_str()))
        .order_by_asc(waiter::Column::CreatedAt)
        .order_by_asc(waiter::Column::Id)
        .all(db);
    let (mut loaded, mut teams, slots, waiters) =
        tokio::try_join!(load(db, &asked), teams(db, &tournament_id), slots, waiters)?;
    // `load` answers for each tournament it is given.
    let Some(mut loaded) = loaded.remove(tournament_id.as_str()) else {
        return Err(Failure::refused(
            StatusCode::NOT_FOUND,
            &t("api.tournament_not_found"),
        ));
    };
    for slot in slots {
        let found = loaded
            .board
            .match_at(slot.phase, &slot.stage, slot.round, slot.position);
        if let Some(found) = found {
            found.schedule = Some(Schedule {
                starts_at: slot.starts_at.as_ref().map(iso_date),
                place: slot.place,
            });
        }
    }
    // By name while they are drawn: the order would give away the next ones.
    if loaded.draw.is_some() {
        loaded
            .entrants
            .sort_by_cached_key(|entrant| place_of(&entrant.name));
    }

    let user_ids: Vec<&str> = loaded
        .entrants
        .iter()
        .filter_map(|entrant| entrant.user_id.as_deref())
        .collect();
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;
    let sees_codes = member.access.can_manage_settings();
    let entrants: Vec<_> = loaded
        .entrants
        .iter()
        .map(|entrant| {
            let id = entrant.id.as_str();
            let user_id = entrant.user_id.as_deref();
            let (code, players) = teams
                .remove(id)
                .map_or((None, Vec::new()), |team| (Some(team.code), team.players));
            ShownParticipant {
                id,
                user_id,
                name: &entrant.name,
                seed: loaded.board.seed_of(id).unwrap_or(0),
                avatar_url: user_id.and_then(|user_id| picture(user_id, &known)),
                withdrawn: entrant.withdrawn_at.is_some(),
                members: players,
                team_code: code.filter(|_| sees_codes),
            }
        })
        .collect();
    let waiters: Vec<_> = waiters
        .iter()
        .map(|waiter| ListedWaiter {
            user_id: &waiter.user_id,
            name: &waiter.name,
        })
        .collect();
    let mut shown = whole_row(&tournament);
    shown["phases"] = json!(phases::read(&tournament.phases));
    Ok(Json(SheetAnswer {
        tournament: shown,
        entrants,
        waiters,
        board: &loaded.board,
        draw: loaded.draw.as_ref(),
    })
    .into_response())
}
