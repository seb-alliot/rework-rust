//! What the server does with the linked accounts of a sanctioned member, kept with the
//! module of the double accounts.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use entities_sanctions::sanction::SanctionType;
use entities_settings::dashboard_feature_config as feature;

const MODULE: &str = "double_accounts";

/// Unsaid, a sanction is copied and follows a linked account that arrives later.
pub struct Settings {
    copied: Value,
    /// A linked account that joins or writes gets the sanction still running.
    pub traps: bool,
    pub on_arrival: bool,
    /// The accounts but the main one go to the quarantine.
    pub one_account_each: bool,
    /// Two accounts of the same address and the same device are linked without asking.
    pub links_strong_signals: bool,
}

pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Settings, DbErr> {
    let kept: Option<Option<Value>> =
        search!(feature::Entity => GuildId eq guild_id, FeatureKey eq MODULE)
            .into_select()
            .select_only()
            .column(feature::Column::Metadata)
            .into_tuple()
            .one(db)
            .await?;
    let kept = kept.flatten().unwrap_or_default();
    let chosen = &kept["linkedSanctions"];
    let says = |name: &str, usual: bool| chosen[name].as_bool().unwrap_or(usual);
    Ok(Settings {
        traps: says("trapMode", false),
        on_arrival: says("sanctionOnJoin", true),
        one_account_each: says("oneAccountPerPerson", false),
        links_strong_signals: says("autoLinkStrongSignals", true),
        copied: chosen["propagate"].clone(),
    })
}

impl Settings {
    /// Whether this kind of sanction is copied; a temporary ban goes with the others.
    pub fn copies(&self, kind: &SanctionType) -> bool {
        let name = match kind {
            SanctionType::TempBan => SanctionType::Ban.db_value(),
            kind => kind.db_value(),
        };
        self.copied[name].as_bool().unwrap_or(true)
    }
}
