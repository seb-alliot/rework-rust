//! `GET /api/admin/wrapped/status`: the lock, and how the last Wrapped were made.
use runique::prelude::{serde_json::Value, *};
use sea_query::{Expr, extension::postgres::PgExpr};

use base_database::{data_server::data_server, db::read_column};
use base_web::{request::valid_discord_id, response::Failure};
use base_writing::format::iso_date;
use bot_administrators::Admin;
use entities_wrapped_recaps::{wrapped_guild_setting as setting, wrapped_snapshot as snapshot};
use guild_core::user::wrapped::{PUBLIC_FROM, YEAR, date_set, is_published};

const MOST_SHOWN: u64 = 50;

/// 2026-12-31T23:00:00Z, the end of the year in Paris.
const DEFAULT_FREEZE_AFTER: i64 = 1_798_758_000;

/// Past it, the bot makes no Wrapped again by itself (`WRAPPED_FREEZE_AFTER`).
static FREEZE_AFTER: LazyLock<DateTime<Utc>> =
    LazyLock::new(|| date_set("WRAPPED_FREEZE_AFTER", DEFAULT_FREEZE_AFTER));

/// How a Wrapped was made. `since` tells since when each count was kept,
/// nothing when it doesn't say.
#[derive(Clone, Copy)]
pub(super) struct Made<'a> {
    pub(super) kind: &'a str,
    pub(super) guild_id: &'a str,
    pub(super) user_id: &'a str,
    pub(super) route: &'a str,
    pub(super) computed_at: &'a NaiveDateTime,
    pub(super) frozen_at: Option<&'a NaiveDateTime>,
    pub(super) duration_ms: Option<i32>,
    pub(super) size_bytes: i32,
    pub(super) schema_version: i32,
    pub(super) since: Option<&'a Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownMade<'a> {
    kind: &'a str,
    guild_id: Option<&'a str>,
    user_id: Option<&'a str>,
    route: &'static str,
    computed_at: String,
    frozen_at: Option<String>,
    duration_ms: Option<i32>,
    size_bytes: i32,
    schema_version: i32,
    since: Since<'a>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Since<'a> {
    Told(&'a Value),
    Untold {},
}

impl<'a> Made<'a> {
    pub(super) fn shown(self) -> ShownMade<'a> {
        let since = self.since.filter(|since| !since.is_null());
        ShownMade {
            kind: self.kind,
            guild_id: Some(self.guild_id).filter(|id| !id.is_empty()),
            user_id: Some(self.user_id).filter(|id| !id.is_empty()),
            route: if self.route == "small" {
                "small"
            } else {
                "full"
            },
            computed_at: iso_date(self.computed_at),
            frozen_at: self.frozen_at.map(iso_date),
            duration_ms: self.duration_ms,
            size_bytes: self.size_bytes,
            schema_version: self.schema_version,
            since: since.map_or(Since::Untold {}, Since::Told),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusAnswer<'a> {
    public_from: String,
    public_open: bool,
    freeze_after: String,
    guild_override: Option<bool>,
    generations: Vec<ShownMade<'a>>,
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
    let data_id = match &asked.guild_id {
        Some(guild_id) => Some(data_server(db, guild_id).await),
        None => None,
    };
    let data_id = data_id.as_deref();
    let lock_override: Option<bool> = match data_id {
        Some(data_id) => {
            let owner = (setting::Column::GuildId, data_id);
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
    let mut made = search!(snapshot::Entity => Year eq YEAR, desc ComputedAt)
        .into_select()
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
        .expr_as(since, "since");
    if let Some(data_id) = data_id {
        made = made.filter(snapshot::Column::GuildId.eq(data_id));
    }
    let made: Vec<Row> = made.limit(MOST_SHOWN).into_tuple().all(db).await?;

    let made: Vec<ShownMade> = made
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
    Ok(Json(StatusAnswer {
        public_from: iso_date(&PUBLIC_FROM.naive_utc()),
        public_open: is_published(false, lock_override),
        freeze_after: iso_date(&FREEZE_AFTER.naive_utc()),
        guild_override: lock_override,
        generations: made,
    })
    .into_response())
}
