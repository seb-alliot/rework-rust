//! `/api/admin/instances`: the bots others host themselves, which report to
//! Kotbo. One can be banned, or allowed to run.
mod answers;

pub use answers::{InstancesAnswer, ListedOrphan, ShownBan, ShownInstance};
use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::OnConflict;

use base_database::{db::now, whole_row::whole_row};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use bot_administrators::{Admin, Decision};
use entities_kotbo_admin::{
    authorized_instance as allowed, banned_instance as ban, bot_instance_stats as instance,
};

const TARGET: &str = "botInstance";
/// An instance reports every 15 minutes.
const ONLINE_MINUTES: i64 = 20;

#[derive(Deserialize)]
pub struct InstanceInPath {
    client_id: String,
}

async fn known(db: &ADb, client_id: &str) -> Result<Option<instance::Model>, DbErr> {
    instance::Entity::find()
        .filter(instance::Column::BotClientId.eq(client_id))
        .one(db)
        .await
}

/// What an instance told about itself; an empty text says nothing.
fn told_text(told: &Option<String>) -> Option<&str> {
    told.as_deref().filter(|told| !told.is_empty())
}

fn not_found(why: &str) -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t(why))
}

/// `GET /api/admin/instances`: the latest to report first. A banned one stops
/// reporting and is forgotten after a while: its ban is listed apart, so that
/// it can still be lifted.
pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let db = &engine.db;
    let instances = instance::Entity::find()
        .order_by_desc(instance::Column::LastPingAt)
        .all(db);
    let bans = ban::Entity::find()
        .filter(ban::Column::UnbannedAt.is_null())
        .order_by_asc(ban::Column::CreatedAt)
        .all(db);
    let allowed = allowed::Entity::find()
        .select_only()
        .column(allowed::Column::BotClientId)
        .filter(allowed::Column::RevokedAt.is_null())
        .into_tuple::<String>()
        .all(db);
    let (instances, bans, allowed) = tokio::try_join!(instances, bans, allowed)?;
    let allowed: HashSet<String> = allowed.into_iter().collect();

    // Banned twice, the latest ban counts.
    let mut by_client: HashMap<&str, &ban::Model> = HashMap::new();
    let mut by_machine: HashMap<&str, &ban::Model> = HashMap::new();
    for ban in &bans {
        if let Some(id) = told_text(&ban.bot_client_id) {
            by_client.insert(id, ban);
        }
        if let Some(machine) = told_text(&ban.machine_fingerprint) {
            by_machine.insert(machine, ban);
        }
    }

    let online_since = now() - TimeDelta::minutes(ONLINE_MINUTES);
    let mut met: HashSet<&str> = HashSet::new();
    let shown: Vec<ShownInstance> = instances
        .iter()
        .map(|instance| {
            let client = by_client.get(instance.bot_client_id.as_str()).copied();
            let machine = told_text(&instance.machine_fingerprint)
                .and_then(|machine| by_machine.get(machine).copied());
            met.extend(
                [client, machine]
                    .into_iter()
                    .flatten()
                    .map(|ban| ban.id.as_str()),
            );
            let ban = client.or(machine);
            let is_online = instance.last_ping_at > online_since;
            ShownInstance {
                instance: whole_row(instance),
                status: if is_online { "online" } else { "stale" },
                banned: ban.is_some(),
                ban: ban.map(|ban| ShownBan {
                    reason: ban.reason.as_deref(),
                    mode: &ban.mode,
                    banned_by: &ban.banned_by,
                    created_at: iso_date(&ban.created_at),
                }),
                authorized: allowed.contains(&instance.bot_client_id),
            }
        })
        .collect();
    let orphans: Vec<_> = bans
        .iter()
        .filter(|ban| !met.contains(ban.id.as_str()))
        .map(|ban| ListedOrphan {
            id: &ban.id,
            bot_client_id: ban.bot_client_id.as_deref(),
            machine_fingerprint: ban.machine_fingerprint.as_deref(),
            reason: ban.reason.as_deref(),
            mode: &ban.mode,
            banned_by: &ban.banned_by,
            created_at: iso_date(&ban.created_at),
        })
        .collect();
    Ok(Json(InstancesAnswer {
        instances: shown,
        orphan_bans: orphans,
    })
    .into_response())
}

/// `POST /api/admin/instances/{client_id}/ban`: `{ mode, reason? }`
pub async fn ban(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(InstanceInPath { client_id }): Path<InstanceInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let mode = body.get("mode").and_then(Value::as_str);
    let Some(mode) = mode.filter(|mode| ["SHUTDOWN", "DISABLE_FEATURES"].contains(mode)) else {
        let why = t("api.instance_ban_mode_missing");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let reason = body.get("reason").and_then(Value::as_str);
    let instance = known(db, &client_id).await?;
    let instance = instance.ok_or_else(|| not_found("api.instance_not_found"))?;

    ban::ActiveModel {
        bot_client_id: Set(Some(client_id.clone())),
        machine_fingerprint: Set(instance.machine_fingerprint.clone()),
        reason: Set(reason
            .filter(|reason| !reason.is_empty())
            .map(str::to_string)),
        mode: Set(mode.to_string()),
        banned_by: Set(admin.session.user_id.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;

    let mut summary = format!(
        "Instance {} ({client_id}) bannie (mode={mode})",
        instance.bot_name
    );
    if let Some(reason) = reason.filter(|reason| !reason.is_empty()) {
        summary += &format!(" : {reason}");
    }
    let decision = Decision {
        action: "instance.ban",
        target_type: Some(TARGET),
        target_id: Some(&client_id),
        summary,
        metadata: Some(json!({
            "botClientId": client_id,
            "machineFingerprint": instance.machine_fingerprint,
            "mode": mode,
            "reason": reason,
        })),
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /api/admin/instances/{client_id}/unban`: lifts the bans on the bot
/// and those on its machine. One left would keep it banned.
pub async fn unban(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(InstanceInPath { client_id }): Path<InstanceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let instance = known(db, &client_id).await?;
    let mut concerned = Condition::any().add(ban::Column::BotClientId.eq(client_id.as_str()));
    let machine = instance
        .as_ref()
        .and_then(|instance| told_text(&instance.machine_fingerprint));
    if let Some(machine) = machine {
        concerned = concerned.add(ban::Column::MachineFingerprint.eq(machine));
    }
    let lifted = ban::Entity::update_many()
        .set(ban::ActiveModel {
            unbanned_at: Set(Some(now())),
            unbanned_by: Set(Some(admin.session.user_id.clone())),
            ..Default::default()
        })
        .filter(ban::Column::UnbannedAt.is_null())
        .filter(concerned)
        .exec(db)
        .await?;

    let name = instance
        .as_ref()
        .map_or(client_id.as_str(), |instance| instance.bot_name.as_str());
    let decision = Decision {
        action: "instance.unban",
        target_type: Some(TARGET),
        target_id: Some(&client_id),
        summary: format!(
            "Instance {name} débannie ({} entrée(s))",
            lifted.rows_affected
        ),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /api/admin/instances/{client_id}/authorize`: lets it run. It must
/// have reported once.
pub async fn authorize(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(InstanceInPath { client_id }): Path<InstanceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let instance = known(db, &client_id).await?;
    let instance = instance.ok_or_else(|| not_found("api.instance_never_reported"))?;

    let row = allowed::ActiveModel {
        bot_client_id: Set(client_id.clone()),
        label: Set(Some(instance.bot_name.clone())),
        authorized_by: Set(admin.session.user_id.clone()),
        created_at: Set(now()),
        revoked_at: Set(None),
        revoked_by: Set(None),
    };
    // Allowed again, it keeps its label and its first date.
    let again = OnConflict::column(allowed::Column::BotClientId)
        .update_columns([
            allowed::Column::RevokedAt,
            allowed::Column::RevokedBy,
            allowed::Column::AuthorizedBy,
        ])
        .to_owned();
    allowed::Entity::insert(row)
        .on_conflict(again)
        .exec_without_returning(db)
        .await?;

    let decision = Decision {
        action: "instance.authorize",
        target_type: Some(TARGET),
        target_id: Some(&client_id),
        summary: format!("Instance {} ({client_id}) autorisée", instance.bot_name),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /api/admin/instances/{client_id}/revoke`: takes that back.
pub async fn revoke(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(InstanceInPath { client_id }): Path<InstanceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let revoked = allowed::Entity::update_many()
        .set(allowed::ActiveModel {
            revoked_at: Set(Some(now())),
            revoked_by: Set(Some(admin.session.user_id.clone())),
            ..Default::default()
        })
        .filter(allowed::Column::BotClientId.eq(client_id.as_str()))
        .filter(allowed::Column::RevokedAt.is_null())
        .exec(db)
        .await?;

    let decision = Decision {
        action: "instance.revoke",
        target_type: Some(TARGET),
        target_id: Some(&client_id),
        summary: format!(
            "Autorisation de l'instance {client_id} révoquée ({} entrée(s))",
            revoked.rows_affected
        ),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
