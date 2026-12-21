//! `/api/dashboard/guilds/{guild_id}/ghost-members`: how much of the community
//! still shows up. Each member is active, a spectator who only joins voice
//! channels or reacts, inactive, or too recently arrived to tell.
//!
//! Listing the members and kicking the inactive ones stay with the bot: both
//! need the members Discord gives it.
use chrono::TimeDelta;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use serde_json::{Value, json};

use crate::guild::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::data_server,
};
use crate::{
    common::{
        db::now,
        format::iso_date,
        request::JsonBody,
        response::Failure,
        sent_values::{cut, text},
    },
    entities::{
        ghost_analyzer_config as settings, ghost_prune_run as run, member_profile as profile,
    },
};

/// The module the page belongs to, and the section whose rights open it.
const ANALYTICS: &str = "analytics";
const MEMBERS: &str = "members";

const JOURNAL: &str = "Ghost Members";

/// The statuses, in the order the bot counts them.
const STATUSES: [Status; 4] = [
    Status::Active,
    Status::Spectator,
    Status::Inactive,
    Status::New,
];

/// Profiles updated by one query: a larger list of identifiers slows it down.
const MOST_UPDATED_AT_ONCE: usize = 1_000;
const MOST_PROTECTED_ROLES: usize = 50;
const LONGEST_REASON: usize = 400;
const USUAL_RUNS: f64 = 20.0;
const MOST_RUNS: f64 = 100.0;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Active,
    Spectator,
    Inactive,
    New,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Spectator => "SPECTATOR",
            Self::Inactive => "INACTIVE",
            Self::New => "NEW",
        }
    }
}

/// How the members are told apart, and what protects them from being kicked.
/// A server that never saved any uses [`Settings::USUAL`].
struct Settings {
    enabled: bool,
    inactive_days: i32,
    spectator_window_days: i32,
    grace_period_days: i32,
    protect_staff: bool,
    protect_boosters: bool,
    protected_role_ids: Vec<String>,
    max_prune_batch: i32,
    prune_reason: String,
    last_computed_at: Option<NaiveDateTime>,
    /// When they were first and last saved.
    saved_at: Option<(NaiveDateTime, NaiveDateTime)>,
}

impl Settings {
    fn usual() -> Self {
        Self {
            enabled: false,
            inactive_days: 60,
            spectator_window_days: 30,
            grace_period_days: 30,
            protect_staff: true,
            protect_boosters: true,
            protected_role_ids: Vec::new(),
            max_prune_batch: 50,
            prune_reason: "Nettoyage des membres inactifs".to_string(),
            last_computed_at: None,
            saved_at: None,
        }
    }

    async fn of(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let saved = settings::Entity::find_by_id(data_id).one(db).await?;
        Ok(saved.map_or_else(Self::usual, Self::from))
    }

    fn shown(&self, guild_id: &str) -> Value {
        let mut shown = json!({
            "guildId": guild_id,
            "enabled": self.enabled,
            "inactiveDays": self.inactive_days,
            "spectatorWindowDays": self.spectator_window_days,
            "gracePeriodDays": self.grace_period_days,
            "protectStaff": self.protect_staff,
            "protectBoosters": self.protect_boosters,
            "protectedRoleIds": self.protected_role_ids,
            "maxPruneBatch": self.max_prune_batch,
            "pruneReason": self.prune_reason,
            "lastComputedAt": self.last_computed_at.as_ref().map(iso_date),
        });
        if let Some((created_at, updated_at)) = &self.saved_at {
            shown["createdAt"] = json!(iso_date(created_at));
            shown["updatedAt"] = json!(iso_date(updated_at));
        }
        shown
    }
}

impl From<settings::Model> for Settings {
    fn from(saved: settings::Model) -> Self {
        Self {
            enabled: saved.enabled,
            inactive_days: saved.inactive_days,
            spectator_window_days: saved.spectator_window_days,
            grace_period_days: saved.grace_period_days,
            protect_staff: saved.protect_staff,
            protect_boosters: saved.protect_boosters,
            protected_role_ids: saved.protected_role_ids.unwrap_or_default(),
            max_prune_batch: saved.max_prune_batch,
            prune_reason: saved.prune_reason,
            last_computed_at: saved.last_computed_at,
            saved_at: Some((saved.created_at, saved.updated_at)),
        }
    }
}

/// What a write changes in the settings: only what was sent, and well formed.
#[derive(Default)]
struct Changes {
    enabled: Option<bool>,
    inactive_days: Option<i32>,
    spectator_window_days: Option<i32>,
    grace_period_days: Option<i32>,
    protect_staff: Option<bool>,
    protect_boosters: Option<bool>,
    protected_role_ids: Option<Vec<String>>,
    max_prune_batch: Option<i32>,
    prune_reason: Option<String>,
    last_computed_at: Option<NaiveDateTime>,
}

impl Changes {
    /// Anything of another type than expected is left out, and each number is
    /// brought back within its limits.
    fn sent(body: &Value) -> Self {
        let switch = |name: &str| body.get(name).and_then(Value::as_bool);
        let whole = |name: &str, least: f64, most: f64| {
            let sent = body.get(name).filter(|sent| sent.is_number())?.as_f64()?;
            sent.is_finite()
                .then(|| sent.trunc().clamp(least, most) as i32)
        };
        let roles = body.get("protectedRoleIds").and_then(Value::as_array);
        let reason = body.get("pruneReason").filter(|sent| sent.is_string());
        Self {
            enabled: switch("enabled"),
            protect_staff: switch("protectStaff"),
            protect_boosters: switch("protectBoosters"),
            inactive_days: whole("inactiveDays", 7.0, 730.0),
            spectator_window_days: whole("spectatorWindowDays", 1.0, 365.0),
            grace_period_days: whole("gracePeriodDays", 0.0, 365.0),
            max_prune_batch: whole("maxPruneBatch", 1.0, 500.0),
            protected_role_ids: roles.map(|roles| {
                roles
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|id| is_role_id(id))
                    .take(MOST_PROTECTED_ROLES)
                    .map(str::to_string)
                    .collect()
            }),
            prune_reason: reason
                .map(|sent| cut(text(Some(sent)), LONGEST_REASON))
                .filter(|reason| !reason.is_empty())
                .map(str::to_string),
            last_computed_at: None,
        }
    }

    fn is_empty(&self) -> bool {
        self.enabled.is_none()
            && self.inactive_days.is_none()
            && self.spectator_window_days.is_none()
            && self.grace_period_days.is_none()
            && self.protect_staff.is_none()
            && self.protect_boosters.is_none()
            && self.protected_role_ids.is_none()
            && self.max_prune_batch.is_none()
            && self.prune_reason.is_none()
            && self.last_computed_at.is_none()
    }

    /// Saves the changes over the server's settings, over the usual ones when
    /// it had none.
    async fn save(self, db: &ADb, data_id: &str) -> Result<Settings, DbErr> {
        let saved = settings::Entity::find_by_id(data_id).one(db).await?;
        let is_new = saved.is_none();
        let usual = Settings::usual();
        let mut row: settings::ActiveModel = match saved {
            Some(saved) => saved.into(),
            None => settings::ActiveModel {
                guild_id: Set(data_id.to_string()),
                enabled: Set(usual.enabled),
                inactive_days: Set(usual.inactive_days),
                spectator_window_days: Set(usual.spectator_window_days),
                grace_period_days: Set(usual.grace_period_days),
                protect_staff: Set(usual.protect_staff),
                protect_boosters: Set(usual.protect_boosters),
                protected_role_ids: Set(Some(usual.protected_role_ids)),
                max_prune_batch: Set(usual.max_prune_batch),
                prune_reason: Set(usual.prune_reason),
                ..Default::default()
            },
        };
        if let Some(enabled) = self.enabled {
            row.enabled = Set(enabled);
        }
        if let Some(days) = self.inactive_days {
            row.inactive_days = Set(days);
        }
        if let Some(days) = self.spectator_window_days {
            row.spectator_window_days = Set(days);
        }
        if let Some(days) = self.grace_period_days {
            row.grace_period_days = Set(days);
        }
        if let Some(protect) = self.protect_staff {
            row.protect_staff = Set(protect);
        }
        if let Some(protect) = self.protect_boosters {
            row.protect_boosters = Set(protect);
        }
        if let Some(roles) = self.protected_role_ids {
            row.protected_role_ids = Set(Some(roles));
        }
        if let Some(most) = self.max_prune_batch {
            row.max_prune_batch = Set(most);
        }
        if let Some(reason) = self.prune_reason {
            row.prune_reason = Set(reason);
        }
        if let Some(at) = self.last_computed_at {
            row.last_computed_at = Set(Some(at));
        }
        let saved = if is_new {
            row.insert(db).await?
        } else {
            row.update(db).await?
        };
        Ok(saved.into())
    }
}

/// A role's identifier, as the bot accepts one here.
fn is_role_id(id: &str) -> bool {
    (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

enum Doing {
    Reading,
    Writing,
}

/// Refuses a server where analytics is off, and a member the members section
/// doesn't let do it.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, ANALYTICS).await?.rights(MEMBERS);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let (is_allowed, refusal) = match doing {
        Doing::Reading => (rights.can_view, sections::closed(MEMBERS)),
        Doing::Writing => (rights.can_configure, sections::admins_only()),
    };
    if is_allowed { Ok(()) } else { Err(refusal) }
}

/// The profiles of those still on the server, bots left out.
fn present(data_id: &str) -> Select<profile::Entity> {
    profile::Entity::find()
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::IsBot.eq(false))
        .filter(profile::Column::GuildLeftAt.is_null())
}

/// `GET /ghost-members`: how many members have each status, as last computed,
/// and the settings.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let by_status = present(&data_id)
        .select_only()
        .column(profile::Column::GhostStatus)
        .column_as(profile::Column::Id.count(), "members")
        .group_by(profile::Column::GhostStatus)
        .into_tuple::<(Option<String>, i64)>()
        .all(db);
    let (by_status, settings) = tokio::try_join!(by_status, Settings::of(db, &data_id))?;

    // Those never classified count in the total only.
    let total: i64 = by_status.iter().map(|(_, members)| members).sum();
    let having = |status: Status| -> i64 {
        let named = by_status
            .iter()
            .filter(|(name, _)| name.as_deref() == Some(status.name()));
        named.map(|(_, members)| members).sum()
    };
    let counts = counted(STATUSES.map(having));
    Ok(Json(json!({
        "distribution": {
            "counts": counts,
            "total": total,
            "lastComputedAt": settings.last_computed_at.as_ref().map(iso_date),
        },
        "config": settings.shown(&member.guild_id),
    }))
    .into_response())
}

/// `PATCH /ghost-members/config`: the thresholds and what protects a member.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let changes = Changes::sent(&body);
    if changes.is_empty() {
        let why = t("api.ghost_settings_empty");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let settings = changes.save(db, &data_id).await?;

    let entry = journal::Entry {
        module: JOURNAL,
        action: "Mise à jour Ghost Members",
        details: &format!(
            "Seuils: inactif {}j, spectateur {}j, grâce {}j.",
            settings.inactive_days, settings.spectator_window_days, settings.grace_period_days
        ),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "config": settings.shown(&member.guild_id) })).into_response())
}

/// What tells when a member last showed up.
type Activity = (
    String,
    Option<NaiveDateTime>,
    NaiveDateTime,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
);

/// `POST /ghost-members/recompute`: gives every member of the server their
/// status again.
pub async fn recompute(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let settings = Settings::of(db, &data_id).await?;
    let at = now();
    let members: Vec<Activity> = present(&data_id)
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::GuildJoinedAt,
            profile::Column::FirstSeenAt,
            profile::Column::LastMessageAt,
            profile::Column::VoiceLastJoinedAt,
            profile::Column::VoiceLastLeftAt,
            profile::Column::LastReactionAt,
            profile::Column::LastDashboardLoginAt,
        ])
        .into_tuple()
        .all(db)
        .await?;

    let mut by_status: [Vec<&str>; 4] = Default::default();
    for activity in &members {
        let status = status_of(activity, &settings, at);
        let place = STATUSES.iter().position(|known| *known == status);
        by_status[place.unwrap_or_default()].push(&activity.0);
    }
    for (status, having) in STATUSES.iter().zip(&by_status) {
        for some in having.chunks(MOST_UPDATED_AT_ONCE) {
            profile::Entity::update_many()
                .col_expr(profile::Column::GhostStatus, Expr::value(status.name()))
                .col_expr(profile::Column::GhostComputedAt, Expr::value(at))
                .col_expr(profile::Column::UpdatedAt, Expr::value(at))
                .filter(profile::Column::GuildId.eq(data_id.as_str()))
                .filter(profile::Column::UserId.is_in(some.iter().copied()))
                .exec(db)
                .await?;
        }
    }
    let computed = Changes {
        last_computed_at: Some(at),
        ..Default::default()
    };
    computed.save(db, &data_id).await?;

    let [active, spectators, inactive, new] = by_status.map(|having| having.len() as i64);
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Recalcul Ghost Members",
        details: &format!(
            "Actifs: {active}, spectateurs: {spectators}, inactifs: {inactive}, récents: {new}."
        ),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    let counts = counted([active, spectators, inactive, new]);
    Ok(Json(json!({ "counts": counts })).into_response())
}

/// How many members have each of [`STATUSES`], under its name.
fn counted(members: [i64; 4]) -> Value {
    let named = STATUSES.iter().zip(members);
    Value::Object(
        named
            .map(|(status, members)| (status.name().to_string(), json!(members)))
            .collect(),
    )
}

/// The days, and parts of a day, from `since` to `at`.
fn days_between(since: NaiveDateTime, at: NaiveDateTime) -> f64 {
    (at - since).num_milliseconds() as f64 / TimeDelta::days(1).num_milliseconds() as f64
}

/// In this order: arrived within the days of grace, wrote lately, was lately in
/// a voice channel, reacted or opened the dashboard, and else shows no sign.
fn status_of(activity: &Activity, settings: &Settings, at: NaiveDateTime) -> Status {
    let (_, joined_at, first_seen_at, last_message_at, voice_joined, voice_left, reacted, logged) =
        activity;
    let arrived_at = joined_at.unwrap_or(*first_seen_at);
    if days_between(arrived_at, at) < f64::from(settings.grace_period_days) {
        return Status::New;
    }
    let wrote_lately = last_message_at
        .is_some_and(|wrote| days_between(wrote, at) <= f64::from(settings.inactive_days));
    if wrote_lately {
        return Status::Active;
    }
    let last_silent_sign = [voice_joined, voice_left, reacted, logged]
        .into_iter()
        .flatten()
        .max();
    let showed_up_lately = last_silent_sign
        .is_some_and(|sign| days_between(*sign, at) <= f64::from(settings.spectator_window_days));
    if showed_up_lately {
        Status::Spectator
    } else {
        Status::Inactive
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    take: String,
}

/// `GET /ghost-members/runs?take=`: the latest times inactive members were
/// kicked, and what came of it.
pub async fn read_runs(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let sent = asked.take.trim().parse::<f64>().ok();
    let most = sent
        .filter(|most| most.is_finite() && *most != 0.0)
        .unwrap_or(USUAL_RUNS)
        .clamp(1.0, MOST_RUNS) as u64;
    // Each server of a network keeps its own.
    let runs = run::Entity::find()
        .filter(run::Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(run::Column::StartedAt)
        .limit(most)
        .all(db)
        .await?;
    let runs: Vec<Value> = runs
        .iter()
        .map(|run| {
            json!({
                "id": run.id,
                "guildId": run.guild_id,
                "executedById": run.executed_by_id,
                "executedByName": run.executed_by_name,
                "status": run.status,
                "targetStatuses": run.target_statuses.as_deref().unwrap_or_default(),
                "totalTargeted": run.total_targeted,
                "successCount": run.success_count,
                "failureCount": run.failure_count,
                "kickedUserIds": run.kicked_user_ids.as_deref().unwrap_or_default(),
                "failures": run.failures,
                "reason": run.reason,
                "criteria": run.criteria,
                "startedAt": iso_date(&run.started_at),
                "completedAt": run.completed_at.as_ref().map(iso_date),
            })
        })
        .collect();
    Ok(Json(json!({ "runs": runs })).into_response())
}
