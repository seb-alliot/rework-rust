//! The settings of the count.
use runique::sea_orm::ConnectionTrait;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Doing, JOURNAL, enter};
use crate::formulaires::GhostMembersSettings;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::IsoDate;
use entities_measures::ghost_analyzer_config as settings;
use guild_core::{access::Own, journal, network::data_server};

/// How the members are told apart, and what protects them from being kicked.
/// A server that never saved any uses [`Settings::usual`].
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    enabled: bool,
    pub(super) inactive_days: i32,
    pub(super) spectator_window_days: i32,
    pub(super) grace_period_days: i32,
    pub(super) protect_staff: bool,
    pub(super) protect_boosters: bool,
    pub(super) protected_role_ids: Vec<String>,
    pub(super) max_prune_batch: i32,
    pub(super) prune_reason: String,
    pub(super) last_computed_at: Option<IsoDate>,
    /// When they were first and last saved.
    #[serde(flatten)]
    saved_at: Option<SavedAt>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedAt {
    created_at: IsoDate,
    updated_at: IsoDate,
}

/// The settings with the server they are read from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownSettings<'a> {
    guild_id: &'a str,
    #[serde(flatten)]
    settings: &'a Settings,
}

#[derive(Serialize)]
struct Configured<'a> {
    config: ShownSettings<'a>,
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
        let saved = search!(settings::Entity => GuildId eq data_id)
            .first(db)
            .await?;
        Ok(saved.map_or_else(Self::usual, Self::from))
    }

    pub(super) fn shown<'a>(&'a self, guild_id: &'a str) -> ShownSettings<'a> {
        ShownSettings {
            guild_id,
            settings: self,
        }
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
            last_computed_at: saved.last_computed_at.map(IsoDate),
            saved_at: Some(SavedAt {
                created_at: IsoDate(saved.created_at),
                updated_at: IsoDate(saved.updated_at),
            }),
        }
    }
}

/// Writes `changes` over the server's settings, over the usual ones when it had
/// none: the defaults of the database are the same.
pub(super) async fn save<C: ConnectionTrait>(
    db: &C,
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
    Ok(Json(Configured {
        config: settings.shown(&member.guild_id),
    })
    .into_response())
}
