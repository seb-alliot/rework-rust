//! The settings of the whole server.
use runique::prelude::Serialize;
use runique::sea_orm::DerivePartialModel;
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
};

use super::kinds::{
    JACKPOT_CHANCES, JACKPOT_MULTIPLIERS, USUAL_JACKPOT_CHANCE, USUAL_JACKPOT_MULTIPLIER,
};
use base_writing::sent_values::{clamped, number};
use entities_servers::guild;

/// What the drops of the whole server follow, as its row has it.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub(crate) struct ServerSettings {
    pub(crate) id: String,
    drops_enabled: bool,
    drop_channel_id: Option<String>,
    drop_mention_role_id: Option<String>,
    drop_mention_jackpot_only: bool,
    drop_lifetime_minutes: i32,
    drop_delete_after_minutes: i32,
    drop_jackpot_enabled: bool,
    drop_jackpot_chance: i32,
    drop_jackpot_multiplier: i32,
    drop_claim_rules: Value,
}

/// The settings of the drops of the whole server; `None` for a server the
/// database doesn't know.
pub(crate) async fn of_server(db: &ADb, guild_id: &str) -> Result<Option<ServerSettings>, DbErr> {
    search!(guild::Entity => Id eq guild_id)
        .into_select()
        .into_partial_model()
        .one(db)
        .await
}

/// The settings of every server whose drops are on.
pub(crate) async fn with_drops_on(db: &ADb) -> Result<Vec<ServerSettings>, DbErr> {
    search!(guild::Entity => DropsEnabled eq true)
        .into_select()
        .into_partial_model()
        .all(db)
        .await
}

/// The same settings as the page reads them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownServerSettings<'a> {
    pub drops_enabled: bool,
    pub drop_channel_id: Option<&'a str>,
    pub drop_mention_role_id: Option<&'a str>,
    pub drop_mention_jackpot_only: bool,
    pub drop_lifetime_minutes: i32,
    pub drop_delete_after_minutes: i32,
    pub drop_jackpot_enabled: bool,
    pub drop_jackpot_chance: i32,
    pub drop_jackpot_multiplier: i32,
    pub drop_claim_rules: ClaimRules<'a>,
}

/// The rules to pick up a drop; 0 is "no limit".
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimRules<'a> {
    pub daily_limit: i64,
    pub min_member_days: i64,
    pub required_role_id: Option<&'a str>,
}

/// One of the `choices`, `usual` for anything else.
fn chosen(sent: f64, choices: [i32; 3], usual: i32) -> i32 {
    let mut choices = choices.into_iter();
    let known = choices.find(|choice| sent == f64::from(*choice));
    known.unwrap_or(usual)
}

/// A limit brought back to `highest`: 0, "no limit", under 1.
fn limit(sent: Option<&Value>, highest: f64) -> i64 {
    number(sent)
        .filter(|limit| *limit >= 1.0)
        .map_or(0, |limit| limit.trunc().min(highest) as i64)
}

fn named(id: Option<&Value>) -> Option<&str> {
    id?.as_str().filter(|id| !id.is_empty())
}

impl ServerSettings {
    /// The settings brought back within their limits, as
    /// `normalizeDropGlobalSettings` does.
    pub(crate) fn shown(&self) -> ShownServerSettings<'_> {
        let rule = |name: &str| self.drop_claim_rules.get(name);
        ShownServerSettings {
            drops_enabled: self.drops_enabled,
            drop_channel_id: self.drop_channel_id.as_deref(),
            drop_mention_role_id: self.drop_mention_role_id.as_deref(),
            drop_mention_jackpot_only: self.drop_mention_jackpot_only,
            drop_lifetime_minutes: Ord::clamp(self.drop_lifetime_minutes, 5, 1440),
            drop_delete_after_minutes: Ord::clamp(self.drop_delete_after_minutes, 0, 1440),
            drop_jackpot_enabled: self.drop_jackpot_enabled,
            drop_jackpot_chance: chosen(
                self.drop_jackpot_chance.into(),
                JACKPOT_CHANCES,
                USUAL_JACKPOT_CHANCE,
            ),
            drop_jackpot_multiplier: chosen(
                self.drop_jackpot_multiplier.into(),
                JACKPOT_MULTIPLIERS,
                USUAL_JACKPOT_MULTIPLIER,
            ),
            drop_claim_rules: ClaimRules {
                daily_limit: limit(rule("dailyLimit"), 100.0),
                min_member_days: limit(rule("minMemberDays"), 365.0),
                required_role_id: named(rule("requiredRoleId")),
            },
        }
    }
}

impl<'a> ShownServerSettings<'a> {
    /// These settings with what the page sends; the rules to pick up a drop one
    /// by one, as it may send only one of them.
    pub(crate) fn with_sent(mut self, sent: &'a Value) -> Self {
        let switches = [
            ("dropsEnabled", &mut self.drops_enabled),
            (
                "dropMentionJackpotOnly",
                &mut self.drop_mention_jackpot_only,
            ),
            ("dropJackpotEnabled", &mut self.drop_jackpot_enabled),
        ];
        for (name, switch) in switches {
            if let Some(on) = sent.get(name).and_then(Value::as_bool) {
                *switch = on;
            }
        }
        if let Some(id) = sent.get("dropChannelId") {
            self.drop_channel_id = named(Some(id));
        }
        if let Some(id) = sent.get("dropMentionRoleId") {
            self.drop_mention_role_id = named(Some(id));
        }
        let of = |name: &str| sent.get(name).filter(|sent| !Value::is_null(sent));
        if let Some(lifetime) = of("dropLifetimeMinutes") {
            self.drop_lifetime_minutes = clamped(Some(lifetime), 5..=1440, 60);
        }
        if let Some(minutes) = of("dropDeleteAfterMinutes") {
            self.drop_delete_after_minutes = limit(Some(minutes), 1440.0) as i32;
        }
        if let Some(chance) = of("dropJackpotChance") {
            let chance = number(Some(chance)).unwrap_or_default();
            self.drop_jackpot_chance = chosen(chance, JACKPOT_CHANCES, USUAL_JACKPOT_CHANCE);
        }
        if let Some(by) = of("dropJackpotMultiplier") {
            let by = number(Some(by)).unwrap_or_default();
            self.drop_jackpot_multiplier =
                chosen(by, JACKPOT_MULTIPLIERS, USUAL_JACKPOT_MULTIPLIER);
        }
        let rules = sent.get("dropClaimRules");
        let rule = |name: &str| rules.and_then(|rules| rules.get(name));
        if let Some(most) = rule("dailyLimit") {
            self.drop_claim_rules.daily_limit = limit(Some(most), 100.0);
        }
        if let Some(days) = rule("minMemberDays") {
            self.drop_claim_rules.min_member_days = limit(Some(days), 365.0);
        }
        if let Some(role_id) = rule("requiredRoleId") {
            self.drop_claim_rules.required_role_id = named(Some(role_id));
        }
        self
    }
}
