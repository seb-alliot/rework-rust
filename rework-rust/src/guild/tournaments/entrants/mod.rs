//! Who plays a tournament, as the staff changes it: places given, renamed, handed to
//! someone else, taken back.
mod additions;
mod changes;
mod teams;

pub use additions::{add, add_several};
pub use changes::{change, order, remove, withdraw};
pub use teams::{add_player, remove_player};

use runique::sea_orm::{DatabaseTransaction, SqlErr};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{drafts::note, held, loading, on_discord, refused};
use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::{
    format::is_discord_id,
    sent_values::{cut_text, text},
};
use entities_community_life::{tournament::Model, tournament_entrant as entrant};
use guild_core::access::InGuild;

const LONGEST_NAME: usize = 64;

#[derive(Deserialize)]
pub struct EntrantInPath {
    tournament_id: String,
    entrant_id: String,
}

fn conflict(code: &str) -> Failure {
    refused(StatusCode::CONFLICT, code)
}

fn bad_request(code: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, code)
}

fn locked() -> Failure {
    conflict("tournament_entrant_locked")
}

/// Said under the code of a place that can't move any more.
fn seeds_locked() -> Failure {
    let why = json!({
        "error": t("api.tournament_seeds_locked"),
        "code": "tournament_entrant_locked",
    });
    Failure::Refused(StatusCode::CONFLICT, why)
}

fn not_an_entrant() -> Failure {
    refused(StatusCode::NOT_FOUND, "tournament_entrant_not_found")
}

/// A member holds one place at most: the database refuses the second one.
fn already_in(error: DbErr) -> Failure {
    match error.sql_err() {
        Some(SqlErr::UniqueConstraintViolation(_)) => conflict("tournament_entrant_already"),
        _ => Failure::Db(error),
    }
}

/// A name within what is kept; `None` for an empty one.
fn name_in(sent: Option<&Value>) -> Option<String> {
    let name = cut_text(text(sent), LONGEST_NAME);
    Some(name.to_string()).filter(|name| !name.is_empty())
}

/// The member aimed at.
fn member_in(sent: &Value) -> Option<&str> {
    let id = sent.get("userId").and_then(Value::as_str);
    id.filter(|id| is_discord_id(id))
}

/// The name of a member as the server shows it. Refuses who isn't there.
async fn shown_name(guild_id: &str, user_id: &str) -> Result<String, Failure> {
    let member = server::member(guild_id, user_id).await?;
    let member = member.as_ref().as_ref();
    member
        .map(|member| member.shown_name().to_string())
        .ok_or_else(|| bad_request("tournament_entrant_not_member"))
}

/// The number after the last seed.
async fn next_seed(transaction: &DatabaseTransaction, tournament: &Model) -> Result<i32, DbErr> {
    let last: Option<Option<i32>> = entrant::Entity::find()
        .select_only()
        .column_as(entrant::Column::Seed.max(), "last")
        .filter(entrant::Column::TournamentId.eq(&tournament.id))
        .into_tuple()
        .one(transaction)
        .await?;
    Ok(last.flatten().unwrap_or(0) + 1)
}

/// What follows a change of the entrants: the journal, the pages and the message.
async fn followed(
    engine: &AEngine,
    member: &InGuild,
    tournament: &Model,
    action: &str,
    details: &str,
) {
    note(engine, member, action, details).await;
    on_discord::changed(engine, &member.guild_id, tournament).await;
}

fn done() -> Response {
    Json(json!({ "ok": true })).into_response()
}
