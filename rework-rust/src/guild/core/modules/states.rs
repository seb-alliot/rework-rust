//! Which modules run on a server.
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use super::{MODULES, Module, find, requirements};
use crate::network::data_server;
use base_database::db::read_column;
use entities_progression::{level_config, ranked_config};
use entities_sanctions::ban_appeal_config;
use entities_servers::guild;

/// Which modules run, by their key.
pub type States = HashMap<&'static str, bool>;

/// What a server's row says of its modules: its plan and the older switches,
/// without the two hundred other columns.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct ServerModules {
    pub id: String,
    pub plan: String,
    pub onboarding_completed_at: Option<NaiveDateTime>,
    pub analytics_enabled: bool,
    pub auto_nickname_moderation_enabled: bool,
    pub auto_thread_enabled: bool,
    pub clans_enabled: bool,
    pub code_police_enabled: bool,
    pub confession_enabled: bool,
    pub digest_enabled: bool,
    pub drops_enabled: bool,
    pub economy_enabled: bool,
    pub fun_enabled: bool,
    pub sanction_report_enabled: bool,
    pub translation_enabled: bool,
    pub verification_enabled: bool,
    pub youtube_enabled: bool,
}

impl ServerModules {
    /// Reads them; `None` for a server the database doesn't know.
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }
}

impl AsRef<Self> for ServerModules {
    fn as_ref(&self) -> &Self {
        self
    }
}

/// What the server chose for each module: its line in `dashboard_features`
/// (`stored`), else the module's own table, else the older column of `guilds`,
/// else the registry's default. A table is read only for a module without a line:
/// once the server has all its lines, none is.
pub async fn declared(
    db: &ADb,
    guild: &ServerModules,
    stored: &[(&str, bool)],
) -> Result<States, DbErr> {
    let id = guild.id.as_str();
    let stored: HashMap<&str, bool> = stored.iter().copied().collect();
    let line = |module: &Module| {
        let of = |key: &String| stored.get(key.as_str()).copied();
        of(&module.key).or_else(|| module.aliases.iter().find_map(of))
    };
    let misses =
        |key: &str| find(key).is_some_and(|module| module.key == key && line(module).is_none());
    let (leveling, prestige, appeals) = tokio::try_join!(
        read_if(misses("leveling"), async {
            let owner = (level_config::Column::GuildId, id);
            read_column::<level_config::Entity, bool>(db, level_config::Column::Enabled, owner)
                .await
        }),
        read_if(misses("prestige"), async {
            let data_id = data_server(db, id).await;
            let owner = (ranked_config::Column::GuildId, data_id.as_str());
            read_column::<ranked_config::Entity, bool>(db, ranked_config::Column::Enabled, owner)
                .await
        }),
        read_if(misses("ban_appeals"), async {
            let owner = (ban_appeal_config::Column::GuildId, id);
            let enabled = ban_appeal_config::Column::Enabled;
            read_column::<ban_appeal_config::Entity, bool>(db, enabled, owner).await
        }),
    )?;
    let own_table = |module: &Module| match module.key.as_str() {
        "leveling" => leveling,
        "prestige" => prestige,
        "ban_appeals" => appeals,
        _ => None,
    };
    Ok(MODULES
        .iter()
        .map(|module| {
            let enabled = module.core
                || line(module)
                    .or_else(|| own_table(module))
                    .or_else(|| legacy(guild, module.legacy_field.as_deref()?))
                    .unwrap_or(module.default_enabled);
            (module.key.as_str(), enabled)
        })
        .collect())
}

/// What `read` finds, asked only when it is `needed`.
async fn read_if(
    needed: bool,
    read: impl Future<Output = Result<Option<bool>, DbErr>>,
) -> Result<Option<bool>, DbErr> {
    if needed { read.await } else { Ok(None) }
}

/// What really runs: the plan closes some of the modules `declared`, and a
/// module stops with those it needs.
pub fn running(declared: &States, plan: &str) -> States {
    let opened = |module: &Module| {
        module.core
            || declared.get(module.key.as_str()) == Some(&true)
                && module.is_in(plan)
                && !module.paused
    };
    MODULES
        .iter()
        .map(|module| {
            let enabled = opened(module) && requirements(module).iter().copied().all(opened);
            (module.key.as_str(), enabled)
        })
        .collect()
}

fn legacy(guild: &ServerModules, field: &str) -> Option<bool> {
    Some(match field {
        "analyticsEnabled" => guild.analytics_enabled,
        "autoNicknameModerationEnabled" => guild.auto_nickname_moderation_enabled,
        "autoThreadEnabled" => guild.auto_thread_enabled,
        "clansEnabled" => guild.clans_enabled,
        "codePoliceEnabled" => guild.code_police_enabled,
        "confessionEnabled" => guild.confession_enabled,
        "digestEnabled" => guild.digest_enabled,
        "dropsEnabled" => guild.drops_enabled,
        "economyEnabled" => guild.economy_enabled,
        "funEnabled" => guild.fun_enabled,
        "sanctionReportEnabled" => guild.sanction_report_enabled,
        "translationEnabled" => guild.translation_enabled,
        "verificationEnabled" => guild.verification_enabled,
        "youtubeEnabled" => guild.youtube_enabled,
        _ => return None,
    })
}
