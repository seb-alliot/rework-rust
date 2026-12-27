//! What refuses by itself an application received through Google Forms. The bot
//! applies it, by the same rules (`packages/shared/src/recruitmentAutoReject.ts`).
use runique::prelude::{serde_json::Value, *};
use runique::utils::aliases::ADb;

use base_database::db::read_column;
use entities_servers::guild;

/// What is left out, or isn't of its kind, is as in the usual rules.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoRefusal {
    pub enabled: bool,
    /// 0: none.
    pub min_age: i32,
    pub require_mic: bool,
    /// Of the open answers. 0: none.
    pub min_length: i32,
}

impl AutoRefusal {
    pub const OLDEST: i32 = 99;
    pub const LONGEST: i32 = 4000;
    const USUAL: Self = Self {
        enabled: true,
        min_age: 16,
        require_mic: true,
        min_length: 200,
    };

    pub fn read(sent: &Value) -> Self {
        let usual = Self::USUAL;
        let switch = |name: &str, usual| sent[name].as_bool().unwrap_or(usual);
        let number = |name: &str, most: i32, usual| {
            let sent = sent[name].as_f64();
            sent.map_or(usual, |sent| {
                sent.round().clamp(0.0, f64::from(most)) as i32
            })
        };
        Self {
            enabled: switch("enabled", usual.enabled),
            min_age: number("minAge", Self::OLDEST, usual.min_age),
            require_mic: switch("requireMic", usual.require_mic),
            min_length: number("minLength", Self::LONGEST, usual.min_length),
        }
    }

    pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let owner = (guild::Column::Id, guild_id);
        let saved = read_column::<guild::Entity, Option<Value>>(
            db,
            guild::Column::RecruitmentAutoReject,
            owner,
        );
        Ok(Self::read(&saved.await?.flatten().unwrap_or_default()))
    }
}
