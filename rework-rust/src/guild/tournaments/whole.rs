//! A tournament with all that its sheet and its public page show of it: its
//! board with the times of its matches, its teams and its players' pictures.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    board::{Board, Schedule},
    loading::{Loaded, load},
};
use base_discord_people::present_members::{Known, known_members, usual_picture};
use base_writing::{format::iso_date, name_order::place_of};
use entities_community_life::{
    tournament, tournament_match_slot as slot, tournament_team as team,
    tournament_team_member as player,
};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 64;

/// The team that holds a place.
pub(super) struct Team {
    pub code: String,
    /// The captain first.
    pub players: Vec<Player>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub user_id: String,
    pub name: String,
}

/// The teams that hold a place, by entrant.
pub(super) async fn teams(db: &ADb, tournament_id: &str) -> Result<HashMap<String, Team>, DbErr> {
    let teams = search!(team::Entity => TournamentId eq tournament_id, EntrantId not_null)
        .into_select()
        .select_only()
        .columns([
            team::Column::Id,
            team::Column::EntrantId,
            team::Column::Code,
        ])
        .into_tuple::<(String, Option<String>, String)>()
        .all(db);
    let players = search!(player::Entity => TournamentId eq tournament_id, asc CreatedAt, asc Id)
        .into_select()
        .select_only()
        .columns([
            player::Column::TeamId,
            player::Column::UserId,
            player::Column::Name,
        ])
        .into_tuple::<(String, String, String)>()
        .all(db);
    let (teams, players) = tokio::try_join!(teams, players)?;
    let mut players_of: HashMap<String, Vec<Player>> = HashMap::new();
    for (team_id, user_id, name) in players {
        let player = Player { user_id, name };
        players_of.entry(team_id).or_default().push(player);
    }
    Ok(teams
        .into_iter()
        .filter_map(|(id, entrant_id, code)| {
            let players = players_of.remove(&id).unwrap_or_default();
            Some((entrant_id?, Team { code, players }))
        })
        .collect())
}

/// The picture of a member, `None` once they left.
pub(super) fn picture(user_id: &str, known: &HashMap<String, Known>) -> Option<String> {
    let who = known.get(user_id)?;
    who.shown_here().or(who.account_here())?;
    let own = who.picture_here().filter(|picture| !picture.is_empty());
    Some(own.map_or_else(|| usual_picture(user_id), str::to_string))
}

/// When and where a match is played: its place on the board, the time and the place.
type Slot = (i32, String, i32, i32, Option<NaiveDateTime>, String);

async fn slots(db: &ADb, tournament_id: &str) -> Result<Vec<Slot>, DbErr> {
    search!(slot::Entity => TournamentId eq tournament_id)
        .into_select()
        .select_only()
        .columns([
            slot::Column::Phase,
            slot::Column::Stage,
            slot::Column::Round,
            slot::Column::Position,
            slot::Column::StartsAt,
            slot::Column::Place,
        ])
        .into_tuple()
        .all(db)
        .await
}

fn add_schedule(board: &mut Board, slots: Vec<Slot>) {
    for (phase, stage, round, position, starts_at, place) in slots {
        if let Some(found) = board.match_at(phase, &stage, round, position) {
            found.schedule = Some(Schedule {
                starts_at: starts_at.as_ref().map(iso_date),
                place,
            });
        }
    }
}

pub(super) struct Whole {
    pub loaded: Loaded,
    /// By entrant.
    pub teams: HashMap<String, Team>,
    pub known: HashMap<String, Known>,
}

pub(super) async fn whole(
    db: &ADb,
    guild_id: &str,
    tournament: &tournament::Model,
) -> Result<Whole, DbErr> {
    let id = tournament.id.as_str();
    let asked = [tournament];
    let (mut loaded, teams, slots) =
        tokio::try_join!(load(db, &asked), teams(db, id), slots(db, id))?;
    // `load` answers for each tournament it is given.
    let mut loaded = loaded
        .remove(id)
        .ok_or_else(|| DbErr::RecordNotFound(format!("tournament {id}")))?;
    add_schedule(&mut loaded.board, slots);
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
    Ok(Whole {
        loaded,
        teams,
        known,
    })
}
