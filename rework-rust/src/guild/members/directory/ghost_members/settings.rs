//! The settings of the count.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::{Doing, JOURNAL, enter};
use crate::formulaires::GhostMembersSettings;
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::create_or_change,
        web::{request::JsonBody, response::Failure},
        writing::format::iso_date,
    },
};
use entities_measures::ghost_analyzer_config as settings;
use guild_core::{access::Own, journal, network::data_server};

/// How the members are told apart, and what protects them from being kicked.
/// A server that never saved any uses [`Settings::USUAL`].
pub(super) struct Settings {
    enabled: bool,
    pub(super) inactive_days: i32,
    pub(super) spectator_window_days: i32,
    pub(super) grace_period_days: i32,
    protect_staff: bool,
    protect_boosters: bool,
    protected_role_ids: Vec<String>,
    max_prune_batch: i32,
    prune_reason: String,
    pub(super) last_computed_at: Option<NaiveDateTime>,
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

    pub(super) async fn of(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let saved = settings::Entity::find_by_id(data_id).one(db).await?;
        Ok(saved.map_or_else(Self::usual, Self::from))
    }

    pub(super) fn shown(&self, guild_id: &str) -> Value {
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

/// Writes `changes` over the server's settings, over the usual ones when it had
/// none: the defaults of the database are the same.
pub(super) async fn save(
    db: &ADb,
    data_id: &str,
    mut changes: settings::ActiveModel,
) -> Result<Settings, DbErr> {
    changes.guild_id = Set(data_id.to_string());
    let saved = create_or_change(db, changes, &[settings::Column::GuildId]).await?;
    Ok(saved.into())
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

    let changes = GhostMembersSettings::read(&body);
    if !changes.is_changed() {
        let why = t("api.ghost_settings_empty");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let settings = save(db, &data_id, changes).await?;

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
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "config": settings.shown(&member.guild_id) })).into_response())
}
