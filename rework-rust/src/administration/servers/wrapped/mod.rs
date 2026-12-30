//! `/api/admin/wrapped`: how the Wrapped of the year stands, its lock on a
//! server, and what was made for it. Making one asks Discord: the bot's.
pub mod announcement;
pub mod erasure;
mod status;

use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t};

use base_database::{data_server::data_server, db::create_or_change};
use base_web::{
    request::{GuildInPath, JsonBody, non_empty, valid_discord_id},
    response::Failure,
};
use bot_administrators::{Admin, Decision};
use entities_wrapped_recaps::{
    wrapped_guild_setting as setting, wrapped_slide_reaction as reaction,
    wrapped_snapshot as snapshot,
};
use guild_core::user::wrapped::YEAR;
use status::{Made, ShownMade};

pub use status::read_status;

const TARGET: &str = "guild";

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// The server the path names.
fn server_in(path: GuildInPath) -> Result<String, Failure> {
    path.guild_id
        .ok_or_else(|| refused("api.server_id_invalid"))
}

/// A Wrapped as it was made: it weighs a lot, and isn't copied.
#[derive(Serialize)]
struct SnapshotAnswer<'a> {
    state: ShownMade<'a>,
    snapshot: &'a Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotAsked {
    #[serde(default, deserialize_with = "non_empty")]
    kind: Option<String>,
    #[serde(default, deserialize_with = "valid_discord_id")]
    guild_id: Option<String>,
    #[serde(default, deserialize_with = "valid_discord_id")]
    user_id: Option<String>,
}

/// `GET /api/admin/wrapped/snapshot?kind=&guildId=&userId=`: a Wrapped as it
/// was made, without making it again.
pub async fn read_snapshot(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<SnapshotAsked>,
) -> Result<Response, Failure> {
    let kind = asked.kind.unwrap_or_default();
    // A Wrapped of a server has no member, one of a member's year no server.
    let (needs_server, needs_member) = match kind.as_str() {
        "member" => (true, true),
        "server" | "staff" => (true, false),
        "global" => (false, true),
        _ => return Err(refused("api.wrapped_kind_invalid")),
    };
    let of = |is_needed: bool, id: Option<String>, why: &str| match id {
        _ if !is_needed => Ok(String::new()),
        Some(id) => Ok(id),
        None => Err(refused(why)),
    };
    let guild_id = of(needs_server, asked.guild_id, "api.server_id_invalid")?;
    let user_id = of(needs_member, asked.user_id, "api.member_id_invalid")?;

    let data_id = data_server(&engine.db, &guild_id).await;
    let row = search!(snapshot::Entity =>
        GuildId eq data_id, UserId eq user_id, Year eq YEAR, Kind eq kind)
    .first(&engine.db)
    .await?
    .ok_or_else(|| {
        let why = t("api.wrapped_never_made");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })?;
    let made = Made {
        kind: &row.kind,
        guild_id: &row.guild_id,
        user_id: &row.user_id,
        route: &row.route,
        computed_at: &row.computed_at,
        frozen_at: row.frozen_at.as_ref(),
        duration_ms: row.duration_ms,
        size_bytes: row.size_bytes,
        schema_version: row.schema_version,
        since: row.data.pointer("/meta/since"),
    };
    Ok(Json(SnapshotAnswer {
        state: made.shown(),
        snapshot: &row.data,
    })
    .into_response())
}

/// `PUT /api/admin/wrapped/lock/{guild_id}`: `{ open }`, `null` to go back to
/// the common date.
pub async fn lock(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = server_in(path)?;
    let (open, state) = match body.get("open") {
        Some(Value::Null) => (None, "retiré"),
        Some(Value::Bool(true)) => (Some(true), "ouvert"),
        Some(Value::Bool(false)) => (Some(false), "fermé"),
        _ => return Err(refused("api.value_invalid")),
    };

    let row = setting::ActiveModel {
        guild_id: Set(data_server(db, &guild_id).await),
        lock_override: Set(open),
        ..Default::default()
    };
    create_or_change(db, row, &[setting::Column::GuildId]).await?;

    let decision = Decision {
        action: "wrapped.lock",
        target_type: Some(TARGET),
        target_id: Some(&guild_id),
        summary: format!("Verrou du Wrapped : {state}"),
        metadata: None,
    };
    admin.log_named(db, decision).await;
    Ok(Json(json!({ "guildOverride": open })).into_response())
}

/// `DELETE /api/admin/wrapped/guilds/{guild_id}`: the server's Wrapped of the
/// year, and the reactions left on them. Those of its members' whole year stay.
pub async fn purge(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = server_in(path)?;
    let data_id = data_server(db, &guild_id).await;

    let transaction = db.begin().await?;
    let removed = snapshot::Entity::delete_many()
        .filter(snapshot::Column::GuildId.eq(&data_id))
        .filter(snapshot::Column::Year.eq(YEAR))
        .exec(&transaction)
        .await?
        .rows_affected;
    reaction::Entity::delete_many()
        .filter(reaction::Column::GuildId.eq(&data_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let decision = Decision {
        action: "wrapped.purge",
        target_type: Some(TARGET),
        target_id: Some(&guild_id),
        summary: format!("{removed} snapshots du Wrapped supprimés"),
        metadata: Some(json!({ "deleted": removed })),
    };
    admin.log_named(db, decision).await;
    Ok(Json(json!({ "deleted": removed })).into_response())
}
