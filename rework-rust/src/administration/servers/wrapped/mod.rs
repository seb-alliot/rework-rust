//! `/api/admin/wrapped`: how the Wrapped of the year stands, its lock on a
//! server, and what was made for it. Making one asks Discord: the bot's.
pub mod announcement;
pub mod erasure;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::TransactionTrait;
use sea_query::{Expr, extension::postgres::PgExpr};

use crate::{Admin, Decision};
use base::common::{
    database::db::{create_or_change, read_column},
    web::{
        request::{GuildInPath, JsonBody, non_empty, valid_discord_id},
        response::Failure,
    },
    writing::format::iso_date,
};
use entities_wrapped_recaps::{
    wrapped_guild_setting as setting, wrapped_slide_reaction as reaction,
    wrapped_snapshot as snapshot,
};
use guild_core::user::wrapped::{PUBLIC_FROM, YEAR, date_set, is_published};

const TARGET: &str = "guild";
const MOST_SHOWN: u64 = 50;

/// 2026-12-31T23:00:00Z, the end of the year in Paris.
const DEFAULT_FREEZE_AFTER: i64 = 1_798_758_000;

/// Past it, the bot makes no Wrapped again by itself (`WRAPPED_FREEZE_AFTER`).
static FREEZE_AFTER: LazyLock<DateTime<Utc>> =
    LazyLock::new(|| date_set("WRAPPED_FREEZE_AFTER", DEFAULT_FREEZE_AFTER));

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// The server the path names.
fn server_in(path: GuildInPath) -> Result<String, Failure> {
    path.guild_id
        .ok_or_else(|| refused("api.server_id_invalid"))
}

/// How a Wrapped was made. `since` tells since when each count was kept,
/// nothing when it doesn't say.
#[derive(Clone, Copy)]
struct Made<'a> {
    kind: &'a str,
    guild_id: &'a str,
    user_id: &'a str,
    route: &'a str,
    computed_at: &'a NaiveDateTime,
    frozen_at: Option<&'a NaiveDateTime>,
    duration_ms: Option<i32>,
    size_bytes: i32,
    schema_version: i32,
    since: Option<&'a Value>,
}

impl Made<'_> {
    fn shown(self) -> Value {
        let named = |id: &str| (!id.is_empty()).then(|| id.to_string());
        let since = self.since.filter(|since| !since.is_null());
        json!({
            "kind": self.kind,
            "guildId": named(self.guild_id),
            "userId": named(self.user_id),
            "route": if self.route == "small" { "small" } else { "full" },
            "computedAt": iso_date(self.computed_at),
            "frozenAt": self.frozen_at.map(iso_date),
            "durationMs": self.duration_ms,
            "sizeBytes": self.size_bytes,
            "schemaVersion": self.schema_version,
            "since": since.cloned().unwrap_or_else(|| json!({})),
        })
    }
}

#[derive(Deserialize)]
pub struct StatusAsked {
    #[serde(default, rename = "guildId", deserialize_with = "valid_discord_id")]
    guild_id: Option<String>,
}

/// `GET /api/admin/wrapped/status?guildId=`: the lock, and the last Wrapped
/// made, of the server when one is asked.
pub async fn read_status(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<StatusAsked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = asked.guild_id.as_deref();
    let lock_override: Option<bool> = match guild_id {
        Some(guild_id) => {
            let owner = (setting::Column::GuildId, guild_id);
            read_column::<setting::Entity, Option<bool>>(db, setting::Column::LockOverride, owner)
                .await?
                .flatten()
        }
        None => None,
    };
    type Row = (
        String,
        String,
        String,
        String,
        NaiveDateTime,
        Option<NaiveDateTime>,
        Option<i32>,
        i32,
        i32,
        Option<Value>,
    );
    // A Wrapped weighs a lot: only the part shown leaves the database.
    let since = Expr::col(snapshot::Column::Data)
        .get_json_field("meta")
        .get_json_field("since");
    let mut made = snapshot::Entity::find()
        .select_only()
        .columns([
            snapshot::Column::Kind,
            snapshot::Column::GuildId,
            snapshot::Column::UserId,
            snapshot::Column::Route,
            snapshot::Column::ComputedAt,
            snapshot::Column::FrozenAt,
            snapshot::Column::DurationMs,
            snapshot::Column::SizeBytes,
            snapshot::Column::SchemaVersion,
        ])
        .expr_as(since, "since")
        .filter(snapshot::Column::Year.eq(YEAR));
    if let Some(guild_id) = guild_id {
        made = made.filter(snapshot::Column::GuildId.eq(guild_id));
    }
    let made: Vec<Row> = made
        .order_by_desc(snapshot::Column::ComputedAt)
        .limit(MOST_SHOWN)
        .into_tuple()
        .all(db)
        .await?;

    let made: Vec<Value> = made
        .iter()
        .map(|row| {
            let made = Made {
                kind: &row.0,
                guild_id: &row.1,
                user_id: &row.2,
                route: &row.3,
                computed_at: &row.4,
                frozen_at: row.5.as_ref(),
                duration_ms: row.6,
                size_bytes: row.7,
                schema_version: row.8,
                since: row.9.as_ref(),
            };
            made.shown()
        })
        .collect();
    Ok(Json(json!({
        "publicFrom": iso_date(&PUBLIC_FROM.naive_utc()),
        "publicOpen": is_published(false, lock_override),
        "freezeAfter": iso_date(&FREEZE_AFTER.naive_utc()),
        "guildOverride": lock_override,
        "generations": made,
    }))
    .into_response())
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

    let row = snapshot::Entity::find_by_id((guild_id, user_id, YEAR, kind))
        .one(&engine.db)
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
    Ok(Json(json!({ "state": made.shown(), "snapshot": row.data })).into_response())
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
        guild_id: Set(guild_id.clone()),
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

    let transaction = db.begin().await?;
    let removed = snapshot::Entity::delete_many()
        .filter(snapshot::Column::GuildId.eq(&guild_id))
        .filter(snapshot::Column::Year.eq(YEAR))
        .exec(&transaction)
        .await?
        .rows_affected;
    reaction::Entity::delete_many()
        .filter(reaction::Column::GuildId.eq(&guild_id))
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
