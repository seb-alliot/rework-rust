//! `GET /tournaments/{tournament_id}`: one tournament, its entrants, its
//! waiting list and its board.
use crate::{
    board::{Board, draw::Draw},
    whole::{Player, Whole, picture, whole},
};
use runique::{
    prelude::{
        Serialize,
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{TOURNAMENTS, TournamentInPath, shown_tournament};
use base_web::response::Failure;
use entities_community_life::{tournament::Entity, tournament_waiter as waiter};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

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
    pub members: Vec<Player>,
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
    let tournament = search!(Entity =>
        Id eq tournament_id.as_str(), GuildId eq data_server(db, guild_id).await)
    .first(db)
    .await?;
    let Some(tournament) = tournament else {
        let why = json!({ "error": t("api.tournament_not_found"), "code": "tournament_not_found" });
        return Err(Failure::Refused(StatusCode::NOT_FOUND, why));
    };

    let waiters = search!(waiter::Entity =>
        TournamentId eq tournament_id.as_str(), asc CreatedAt, asc Id)
    .into_select()
    .select_only()
    .columns([waiter::Column::UserId, waiter::Column::Name])
    .into_tuple::<(String, String)>()
    .all(db);
    let (whole, waiters) = tokio::try_join!(whole(db, guild_id, &tournament), waiters)?;
    let Whole {
        loaded,
        mut teams,
        known,
    } = whole;
    let sees_codes = member.access.can_manage_settings();
    let seeds = loaded.board.seeds();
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
                seed: seeds.get(id).copied().unwrap_or(0),
                avatar_url: user_id.and_then(|user_id| picture(user_id, &known)),
                withdrawn: entrant.withdrawn_at.is_some(),
                members: players,
                team_code: code.filter(|_| sees_codes),
            }
        })
        .collect();
    let waiters: Vec<_> = waiters
        .iter()
        .map(|(user_id, name)| ListedWaiter { user_id, name })
        .collect();
    Ok(Json(SheetAnswer {
        tournament: shown_tournament(&tournament),
        entrants,
        waiters,
        board: &loaded.board,
        draw: loaded.draw.as_ref(),
    })
    .into_response())
}
