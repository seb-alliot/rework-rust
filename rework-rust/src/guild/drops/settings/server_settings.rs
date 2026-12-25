//! The settings of the whole server.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::{
    kinds::{JACKPOT_CHANCES, JACKPOT_MULTIPLIERS, USUAL_JACKPOT_CHANCE, USUAL_JACKPOT_MULTIPLIER},
    limit,
};
use base::common::web::sent_values::{clamped, number};
use entities_servers::guild;

/// The columns of the server's row the drops follow, in the order they are
/// read.
type ServerSettings = (
    bool,
    Option<String>,
    Option<String>,
    bool,
    i32,
    i32,
    bool,
    i32,
    i32,
    Value,
);

/// What the drops of the whole server follow, as its row has it; `None` for a
/// server the database doesn't know.
pub(crate) async fn of_server(db: &ADb, guild_id: &str) -> Result<Option<Value>, DbErr> {
    let row: Option<ServerSettings> = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::DropsEnabled,
            guild::Column::DropChannelId,
            guild::Column::DropMentionRoleId,
            guild::Column::DropMentionJackpotOnly,
            guild::Column::DropLifetimeMinutes,
            guild::Column::DropDeleteAfterMinutes,
            guild::Column::DropJackpotEnabled,
            guild::Column::DropJackpotChance,
            guild::Column::DropJackpotMultiplier,
            guild::Column::DropClaimRules,
        ])
        .filter(guild::Column::Id.eq(guild_id))
        .into_tuple()
        .one(db)
        .await?;
    let settings = row.map(
        |(
            enabled,
            channel,
            mentioned_role,
            mention_jackpot_only,
            lifetime,
            delete_after,
            jackpot_enabled,
            jackpot_chance,
            jackpot_multiplier,
            claim_rules,
        )| {
            json!({
                "dropsEnabled": enabled,
                "dropChannelId": channel,
                "dropMentionRoleId": mentioned_role,
                "dropMentionJackpotOnly": mention_jackpot_only,
                "dropLifetimeMinutes": lifetime,
                "dropDeleteAfterMinutes": delete_after,
                "dropJackpotEnabled": jackpot_enabled,
                "dropJackpotChance": jackpot_chance,
                "dropJackpotMultiplier": jackpot_multiplier,
                "dropClaimRules": claim_rules,
            })
        },
    );
    Ok(settings)
}

/// One of the `choices`, `usual` for anything else.
pub(super) fn chosen(sent: &Value, choices: [i32; 3], usual: i32) -> i32 {
    let sent = number(Some(sent));
    let known = choices
        .into_iter()
        .find(|choice| sent == Some(f64::from(*choice)));
    known.unwrap_or(usual)
}

/// The same settings brought back within their limits, as
/// `normalizeDropGlobalSettings` does.
pub(crate) fn within_limits(settings: &Value) -> Value {
    let rules = &settings["dropClaimRules"];
    let role_needed = rules["requiredRoleId"]
        .as_str()
        .filter(|role| !role.is_empty());
    let deleted_after = number(settings.get("dropDeleteAfterMinutes"))
        .filter(|minutes| *minutes >= 1.0)
        .map_or(0, |minutes| minutes.trunc().min(1440.0) as i32);
    json!({
        "dropsEnabled": settings["dropsEnabled"],
        "dropChannelId": settings["dropChannelId"],
        "dropMentionRoleId": settings["dropMentionRoleId"],
        "dropMentionJackpotOnly": settings["dropMentionJackpotOnly"],
        "dropLifetimeMinutes": clamped(settings.get("dropLifetimeMinutes"), 5..=1440, 60),
        "dropDeleteAfterMinutes": deleted_after,
        "dropJackpotEnabled": settings["dropJackpotEnabled"],
        "dropJackpotChance": chosen(
            &settings["dropJackpotChance"],
            JACKPOT_CHANCES,
            USUAL_JACKPOT_CHANCE,
        ),
        "dropJackpotMultiplier": chosen(
            &settings["dropJackpotMultiplier"],
            JACKPOT_MULTIPLIERS,
            USUAL_JACKPOT_MULTIPLIER,
        ),
        "dropClaimRules": {
            "dailyLimit": limit(rules, "dailyLimit", 100.0),
            "minMemberDays": limit(rules, "minMemberDays", 365.0),
            "requiredRoleId": role_needed,
        },
    })
}
