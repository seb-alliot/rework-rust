//! Those who wait for a place: the first get the ones that come free. A team waits and
//! enters as a whole.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    held::{REGISTRATION, hold},
    on_discord::public_page,
};
use base_database::db::{now, short_id};
use base_discord::{
    requests::messages::{self, Message},
    server_content::server,
};
use base_security::crypto::random_bytes;
use entities_community_life::{
    tournament::Model, tournament_entrant as entrant, tournament_team as team,
    tournament_team_member as player, tournament_waiter as waiter,
};
use guild_core::language::spoken_on;
use sea_query::OnConflict;

/// Without O, 0, I, 1 nor L, easily taken for one another.
const CODE_LETTERS: &[u8; 31] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const CODE_LENGTH: usize = 6;

/// What the captain gives their players to join.
fn drawn_code() -> Result<String, DbErr> {
    let no_chance = || DbErr::Custom("aucun aléa pour le code d'une équipe".to_string());
    let mut code = String::with_capacity(CODE_LENGTH);
    while code.len() < CODE_LENGTH {
        let [drawn] = random_bytes::<1>().ok_or_else(no_chance)?;
        // The last values would favour the first letters.
        if drawn < 248 {
            let letter = CODE_LETTERS[usize::from(drawn) % CODE_LETTERS.len()];
            code.push(char::from(letter));
        }
    }
    Ok(code)
}

/// The team, still empty, that holds the place `entrant_id`.
pub fn new_team(tournament: &Model, entrant_id: &str) -> Result<team::ActiveModel, DbErr> {
    Ok(team::ActiveModel {
        id: Set(short_id()),
        tournament_id: Set(tournament.id.clone()),
        guild_id: Set(tournament.guild_id.clone()),
        entrant_id: Set(Some(entrant_id.to_string())),
        code: Set(drawn_code()?),
        created_at: Set(now()),
        ..Default::default()
    })
}

/// A new place of the tournament, last by its date.
pub fn new_place(
    tournament: &Model,
    user_id: Option<&str>,
    name: &str,
    seed: i32,
) -> entrant::ActiveModel {
    entrant::ActiveModel {
        id: Set(short_id()),
        tournament_id: Set(tournament.id.clone()),
        guild_id: Set(tournament.guild_id.clone()),
        user_id: Set(user_id.map(str::to_string)),
        name: Set(name.to_string()),
        seed: Set(seed),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
}

/// Gives a place to the team that waited. It leaves the list last: its rank would take
/// the team away with it.
pub async fn seat_team(
    transaction: &DatabaseTransaction,
    tournament: &Model,
    waiting: &waiter::Model,
    team_id: &str,
    seed: i32,
) -> Result<(), DbErr> {
    let place = new_place(tournament, None, &waiting.name, seed);
    let place = place.insert(transaction).await?;
    team::Entity::update_many()
        .set(team::ActiveModel {
            entrant_id: Set(Some(place.id)),
            waiter_id: Set(None),
            ..Default::default()
        })
        .filter(team::Column::Id.eq(team_id))
        .exec(transaction)
        .await?;
    waiter::Entity::delete_by_id(waiting.id.as_str())
        .exec(transaction)
        .await?;
    Ok(())
}

/// Gives the free places of the tournament, held by `transaction`, to the first who wait.
/// Gives the members who got one, to tell once it is written.
pub async fn fill(
    transaction: &DatabaseTransaction,
    tournament: &Model,
) -> Result<Vec<String>, DbErr> {
    let id = tournament.id.as_str();
    if tournament.status != REGISTRATION {
        return Ok(Vec::new());
    }
    let mut next = waiter::Entity::find()
        .filter(waiter::Column::TournamentId.eq(id))
        .order_by_asc(waiter::Column::CreatedAt)
        .order_by_asc(waiter::Column::Id);
    if tournament.max_entrants > 0 {
        let entered = entrant::Entity::find()
            .filter(entrant::Column::TournamentId.eq(id))
            .count(transaction)
            .await?;
        let places = u64::try_from(tournament.max_entrants).unwrap_or(0);
        let free = places.saturating_sub(entered);
        if free == 0 {
            return Ok(Vec::new());
        }
        next = next.limit(free);
    }
    let next = next.all(transaction).await?;
    if next.is_empty() {
        return Ok(Vec::new());
    }

    let ids: Vec<&str> = next.iter().map(|waiting| waiting.id.as_str()).collect();
    let teams: HashMap<String, String> = team::Entity::find()
        .filter(team::Column::WaiterId.is_in(ids.iter().copied()))
        .all(transaction)
        .await?
        .into_iter()
        .filter_map(|team| Some((team.waiter_id?, team.id)))
        .collect();
    let players = player::Entity::find()
        .filter(player::Column::TeamId.is_in(teams.values().map(String::as_str)))
        .all(transaction)
        .await?;
    let (in_teams, alone): (Vec<_>, Vec<_>) = next
        .iter()
        .partition(|waiting| teams.contains_key(&waiting.id));
    if !alone.is_empty() {
        let places = alone
            .iter()
            .map(|waiting| new_place(tournament, Some(&waiting.user_id), &waiting.name, 0));
        entrant::Entity::insert_many(places)
            .on_conflict(
                OnConflict::columns([entrant::Column::TournamentId, entrant::Column::UserId])
                    .do_nothing()
                    .to_owned(),
            )
            .exec_without_returning(transaction)
            .await?;
        let seated = alone.iter().map(|waiting| waiting.id.as_str());
        waiter::Entity::delete_many()
            .filter(waiter::Column::Id.is_in(seated))
            .exec(transaction)
            .await?;
    }
    for waiting in in_teams {
        if let Some(team_id) = teams.get(&waiting.id) {
            seat_team(transaction, tournament, waiting, team_id, 0).await?;
        }
    }
    let alone = alone.into_iter().map(|waiting| waiting.user_id.clone());
    let players = players.into_iter().map(|player| player.user_id);
    Ok(alone.chain(players).collect())
}

/// Fills the places a change of the settings opened.
pub async fn fill_open_places(db: &ADb, guild_id: &str, tournament: &Model) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let (data_id, id) = (&tournament.guild_id, &tournament.id);
    let Some(held) = hold(&transaction, data_id, id, &[REGISTRATION]).await? else {
        return Ok(());
    };
    let seated = fill(&transaction, &held).await?;
    transaction.commit().await?;
    tell_seated(db, guild_id, &held, seated);
    Ok(())
}

/// Tells those who just got a place, aside. Closed private messages are no failure.
pub fn tell_seated(db: &ADb, guild_id: &str, tournament: &Model, user_ids: Vec<String>) {
    if user_ids.is_empty() {
        return;
    }
    let (db, guild_id) = (db.clone(), guild_id.to_string());
    let (title, page) = (
        tournament.title.clone(),
        public_page(&guild_id, &tournament.id),
    );
    tokio::spawn(async move {
        let lang = spoken_on(&db, &guild_id).await;
        let text = lang
            .get("bot.tourney_waiting_promoted_dm")
            .replace("{title}", &title)
            .replace("{url}", &page);
        let server = server::server(&guild_id).await.ok();
        let server = server.as_deref().and_then(Option::as_ref);
        let name = server.map_or("", |server| server.name.as_str());
        let sent_from = lang.get("bot.y3_patch_sent_from").replace("{server}", name);
        for user_id in user_ids {
            let message = Message::text(text.clone());
            if let Err(refusal) = messages::tell(&user_id, message, &sent_from).await {
                tracing::debug!(?refusal, user_id, "place d'un tournoi non annoncée");
            }
        }
    });
}
